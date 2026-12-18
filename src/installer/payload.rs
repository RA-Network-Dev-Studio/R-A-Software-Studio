use super::uninstall::{self, FILES, REGISTRY};
use anyhow::{Context, Result, ensure};
use std::{
    fs::{self, File},
    os::windows::{ffi::OsStrExt, fs::MetadataExt},
    path::{Path, PathBuf},
};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};
const APP: &str = "RA-Studio.exe";
const CAPACITY: u64 = 100 * 1024 * 1024;

#[derive(Clone)]
pub struct Options {
    pub destination: PathBuf,
    pub desktop: bool,
    pub menu: bool,
    pub registration: bool,
}
pub fn wide(path: &std::ffi::OsStr) -> Vec<u16> {
    path.encode_wide().chain([0]).collect()
}
pub fn free(path: &Path) -> Option<u64> {
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let base = path.ancestors().find(|p| p.is_dir())?;
    let mut free = 0;
    (unsafe {
        GetDiskFreeSpaceExW(
            wide(base.as_os_str()).as_ptr(),
            &mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    } != 0)
        .then_some(free)
}
pub fn known(id: &windows::core::GUID) -> Result<PathBuf> {
    use windows::Win32::{
        System::Com::CoTaskMemFree,
        UI::Shell::{KF_FLAG_DEFAULT, SHGetKnownFolderPath},
    };
    unsafe {
        let path = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None)?;
        let value = path.to_string();
        CoTaskMemFree(Some(path.0.cast()));
        Ok(PathBuf::from(value?))
    }
}
fn shortcut(link: &Path, app: &Path) -> Result<()> {
    use windows::{
        Win32::{
            Foundation::PROPERTYKEY,
            System::Com::*,
            UI::Shell::{IShellLinkW, PropertiesSystem::IPropertyStore, ShellLink},
        },
        core::{Interface, PCWSTR},
    };
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let result = (|| -> Result<()> {
            let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            shell.SetPath(PCWSTR(wide(app.as_os_str()).as_ptr()))?;
            shell.SetIconLocation(PCWSTR(wide(app.as_os_str()).as_ptr()), 0)?;
            shell.SetWorkingDirectory(PCWSTR(
                wide(app.parent().context("install path")?.as_os_str()).as_ptr(),
            ))?;
            let properties: IPropertyStore = shell.cast()?;
            let key = PROPERTYKEY {
                fmtid: windows::core::GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
                pid: 5,
            };
            properties.SetValue(
                &key,
                &StructuredStorage::PROPVARIANT::from("RA.NetworkDevStudio.Velocity"),
            )?;
            properties.Commit()?;
            let save: IPersistFile = shell.cast()?;
            save.Save(PCWSTR(wide(link.as_os_str()).as_ptr()), true)?;
            Ok(())
        })();
        CoUninitialize();
        result
    }
}
fn normal(path: &Path) -> bool {
    path.ancestors().all(|p| {
        fs::symlink_metadata(p).map_or_else(
            |e| e.kind() == std::io::ErrorKind::NotFound,
            |m| m.file_attributes() & 0x400 == 0,
        )
    })
}
pub fn install(options: &Options, progress: impl FnMut(u8)) -> Result<PathBuf> {
    install_from(
        options,
        std::env::current_exe()?
            .parent()
            .context("Payload directory")?,
        REGISTRY,
        "R&A Studio Velocity.lnk",
        progress,
    )
}
fn install_from(
    options: &Options,
    source: &Path,
    registry: &str,
    link_name: &str,
    mut progress: impl FnMut(u8),
) -> Result<PathBuf> {
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Programs};
    let dest = &options.destination;
    ensure!(
        dest.is_absolute()
            && dest.parent().is_some()
            && !dest
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
            && normal(dest),
        "Choose a local folder without links"
    );
    ensure!(
        free(dest).is_some_and(|n| n >= CAPACITY),
        "Insufficient disk space"
    );
    let parent = dest.parent().context("install path")?;
    fs::create_dir_all(parent)?;
    let stage = tempfile::Builder::new()
        .prefix(".velocity-")
        .tempdir_in(parent)?;
    ensure!(
        normal(source) && source != dest,
        "Choose a separate destination"
    );
    let total = FILES.iter().try_fold(0u64, |bytes, name| {
        fs::metadata(source.join(name)).map(|m| bytes.saturating_add(m.len()))
    })?;
    ensure!((1..CAPACITY).contains(&total), "Invalid payload size");
    let mut done = 0u64;
    for name in FILES {
        use std::io::{Read, Write};
        let path = source.join(name);
        ensure!(normal(&path), "Invalid payload entry");
        let mut reader = File::open(path)?;
        let mut out = File::create_new(stage.path().join(name))?;
        let mut block = [0; 65536];
        loop {
            let n = reader.read(&mut block)?;
            if n == 0 {
                break;
            }
            done += n as u64;
            ensure!(done <= total, "Unexpected payload length");
            out.write_all(&block[..n])?;
            progress((done * 83 / total) as u8);
        }
        out.sync_all()?;
    }
    progress(85);
    let expected = fs::read_to_string(stage.path().join("RA-Studio.exe.sha256"))?;
    ensure!(
        expected
            .trim()
            .eq_ignore_ascii_case(&uninstall::digest_file(&stage.path().join(APP))?),
        "Executable checksum mismatch"
    );
    if options.registration {
        fs::copy(
            source.join("Uninstall.exe"),
            stage.path().join("Uninstall.exe"),
        )?;
    }
    let backup = tempfile::tempdir_in(parent)?;
    let previous = backup.path().join("previous");
    if dest.exists() {
        let entries = fs::read_dir(dest)?.collect::<std::io::Result<Vec<_>>>()?;
        ensure!(
            entries.is_empty()
                || (dest.join(APP).is_file()
                    && entries.iter().all(|e| {
                        e.file_type().is_ok_and(|ty| ty.is_file())
                            && e.file_name()
                                .to_str()
                                .is_some_and(|n| FILES.contains(&n) || n == "Uninstall.exe")
                    })),
            "The destination contains files outside Velocity"
        );
        fs::rename(dest, &previous)?;
    }
    if let Err(e) = fs::rename(stage.path(), dest) {
        if previous.exists() && fs::rename(&previous, dest).is_err() {
            let retained = backup.keep();
            anyhow::bail!(
                "Could not restore previous installation. Backup: {}",
                retained.display()
            );
        }
        return Err(e.into());
    }
    let app = dest.join(APP);
    progress(94);
    let mut links = Vec::with_capacity(2);
    for (enable, id, field) in [
        (options.desktop, FOLDERID_Desktop, "DesktopLink"),
        (options.menu, FOLDERID_Programs, "MenuLink"),
    ] {
        if enable {
            let link = known(&id)?.join(link_name);
            shortcut(&link, &app)?;
            links.push((field, link));
        }
    }
    if options.registration {
        let (k, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(registry)?;
        for (field, link) in links {
            k.set_value(field, &link.as_os_str())?;
            k.set_value(format!("{field}Hash"), &uninstall::digest_file(&link)?)?;
        }
        k.set_value("DisplayName", &"R&A Studio Velocity")?;
        k.set_value("DisplayVersion", &concat!("v", env!("CARGO_PKG_VERSION")))?;
        k.set_value("Publisher", &"R&A Network Dev Studio")?;
        k.set_value("InstallLocation", &dest.as_os_str())?;
        k.set_value("DisplayIcon", &app.as_os_str())?;
        k.set_value(
            "UninstallString",
            &format!("\"{}\" --uninstall", dest.join("Uninstall.exe").display()),
        )?;
        k.set_value("NoModify", &1u32)?;
        k.set_value("NoRepair", &1u32)?;
    }
    progress(100);
    Ok(app)
}

pub fn pack(input: &Path, output: &Path) -> Result<()> {
    let mut zip = zip::ZipWriter::new(File::create_new(output)?);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Zstd)
        .compression_level(Some(22));
    for name in FILES {
        zip.start_file(*name, options)?;
        std::io::copy(&mut File::open(input.join(name))?, &mut zip)?;
    }
    zip.finish()?.sync_all()?;
    Ok(())
}

pub fn verify() -> Result<()> {
    let stage = tempfile::tempdir()?;
    let folder = stage.path().join("Velocity");
    let id = uuid::Uuid::new_v4();
    let registry = format!("{REGISTRY}-QA-{id}");
    let link = format!("R&A Studio Velocity QA {id}.lnk");
    let exe = std::env::current_exe()?;
    let result = (|| -> Result<()> {
        let app = install_from(
            &Options {
                destination: folder.clone(),
                desktop: true,
                menu: true,
                registration: true,
            },
            exe.parent().context("QA source")?,
            &registry,
            &link,
            |_| {},
        )?;
        ensure!(
            uninstall::digest_file(&app)? == uninstall::digest_file(&exe)?,
            "installed executable differs"
        );
        let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(&registry)?;
        ensure!(
            key.get_value::<std::ffi::OsString, _>("InstallLocation")? == folder.as_os_str(),
            "registry location"
        );
        for field in ["DesktopLink", "MenuLink"] {
            let link = PathBuf::from(key.get_value::<std::ffi::OsString, _>(field)?);
            verify_shortcut(&link)?;
        }
        Ok(())
    })();
    let cleanup = uninstall::remove(&registry, &folder);
    result?;
    cleanup?;
    ensure!(!folder.exists(), "Installation files remain");
    for id in [
        windows::Win32::UI::Shell::FOLDERID_Desktop,
        windows::Win32::UI::Shell::FOLDERID_Programs,
    ] {
        ensure!(!known(&id)?.join(&link).exists(), "Shortcut remains");
    }
    Ok(())
}

fn verify_shortcut(path: &Path) -> Result<()> {
    use windows::{
        Win32::{Foundation::PROPERTYKEY, System::Com::*, UI::Shell::PropertiesSystem::*},
        core::HSTRING,
    };
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let result = (|| -> Result<()> {
            let property: IPropertyStore = SHGetPropertyStoreFromParsingName(
                &HSTRING::from(path.as_os_str()),
                None,
                GPS_DEFAULT,
            )?;
            let key = PROPERTYKEY {
                fmtid: windows::core::GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
                pid: 5,
            };
            let value = property.GetValue(&key)?;
            let text = StructuredStorage::PropVariantToStringAlloc(&value)?;
            let id = text.to_string();
            CoTaskMemFree(Some(text.0.cast()));
            ensure!(
                id? == "RA.NetworkDevStudio.Velocity",
                "shortcut application identity"
            );
            Ok(())
        })();
        CoUninitialize();
        result
    }
}
