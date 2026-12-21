use super::uninstall::{self, FILES, OPTIONAL_FILES, REGISTRY};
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
const NSIS_REGISTRY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\RA-Studio-Velocity";

fn registry_destination(key: &str) -> Option<PathBuf> {
    let registry = RegKey::predef(HKEY_CURRENT_USER).open_subkey(key).ok()?;
    let value: std::ffi::OsString = registry.get_value("InstallLocation").ok()?;
    let path = PathBuf::from(value);
    (path.is_absolute() && normal(&path) && path.join(APP).is_file()).then_some(path)
}

pub(super) fn registered_destination() -> Option<PathBuf> {
    native_destination(registry_destination)
}

fn native_destination(read: impl FnOnce(&str) -> Option<PathBuf>) -> Option<PathBuf> {
    read(REGISTRY)
}

#[cfg(test)]
#[test]
fn native_destination_ignores_nsis_registration() {
    let setup = PathBuf::from(r"C:\Apps\Standard Setup");
    let native = PathBuf::from(r"C:\Apps\Native Installer");
    let read = |key: &str| (key == NSIS_REGISTRY).then(|| setup.clone());
    assert!(native_destination(read).is_none());
    assert_eq!(
        native_destination(|key| match key {
            REGISTRY => Some(native.clone()),
            _ => read(key),
        }),
        Some(native)
    );
}

pub(crate) fn nsis_update_destination() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    matching_destination(exe.parent()?, registry_destination(NSIS_REGISTRY)?)
}

fn matching_destination(running: &Path, registered: PathBuf) -> Option<PathBuf> {
    let running = running.canonicalize().ok()?;
    (registered.canonicalize().ok().as_ref() == Some(&running)).then_some(registered)
}

#[cfg(test)]
#[test]
fn nsis_registry_location_must_match_the_running_installation() -> Result<()> {
    let root = tempfile::tempdir()?;
    let native = root.path().join("native");
    let setup = root.path().join("standard setup");
    fs::create_dir(&native)?;
    fs::create_dir(&setup)?;
    assert_eq!(
        matching_destination(&setup, setup.clone()),
        Some(setup.clone())
    );
    assert!(matching_destination(&native, setup).is_none());
    Ok(())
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
fn source_files(source: &Path) -> Result<Vec<&'static str>> {
    let has_manifest = source.join(OPTIONAL_FILES[0]).is_file();
    let has_signature = source.join(OPTIONAL_FILES[1]).is_file();
    ensure!(
        has_manifest == has_signature,
        "Integrity manifest files are incomplete"
    );
    let verified = crate::integrity::verify(&source.join(APP))?;
    ensure!(
        verified.is_some() == has_manifest,
        "Payload does not match its embedded integrity key"
    );
    let mut files = FILES.to_vec();
    if has_manifest {
        files.extend_from_slice(OPTIONAL_FILES);
    }
    Ok(files)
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
    progress: impl FnMut(u8),
) -> Result<PathBuf> {
    install_with(options, source, registry, link_name, progress, || Ok(()))
}

fn install_with(
    options: &Options,
    source: &Path,
    registry: &str,
    link_name: &str,
    mut progress: impl FnMut(u8),
    finish: impl FnOnce() -> Result<()>,
) -> Result<PathBuf> {
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Programs};
    let mut links = Vec::new();
    for (enabled, id, field) in [
        (options.desktop, FOLDERID_Desktop, "DesktopLink"),
        (options.menu, FOLDERID_Programs, "MenuLink"),
    ] {
        if enabled {
            let link = known(&id)?.join(link_name);
            ensure!(normal(&link), "Invalid shortcut path");
            let previous = match fs::metadata(&link) {
                Ok(m) => {
                    ensure!(
                        m.is_file() && m.len() <= 1 << 20,
                        "Invalid existing shortcut"
                    );
                    Some(fs::read(&link)?)
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                Err(e) => return Err(e.into()),
            };
            links.push((field, link, previous));
        }
    }
    let hive = RegKey::predef(HKEY_CURRENT_USER);
    let old_values = if options.registration {
        match hive.open_subkey(registry) {
            Ok(key) => Some(
                key.enum_values()
                    .collect::<std::io::Result<std::collections::BTreeMap<_, _>>>()?,
            ),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
        }
    } else {
        None
    };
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
    let files = source_files(source)?;
    let total = files.iter().try_fold(0u64, |bytes, name| {
        fs::metadata(source.join(name)).map(|m| bytes.saturating_add(m.len()))
    })?;
    ensure!((1..CAPACITY).contains(&total), "Invalid payload size");
    let mut done = 0u64;
    for name in &files {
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
                            && e.file_name().to_str().is_some_and(|n| {
                                FILES.contains(&n)
                                    || OPTIONAL_FILES.contains(&n)
                                    || n == "Uninstall.exe"
                            })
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
    let mut attempted_links = 0;
    let mut attempted_registry = false;
    let result = (|| -> Result<()> {
        for (_, link, _) in &links {
            attempted_links += 1;
            shortcut(link, &app)?;
        }
        if options.registration {
            attempted_registry = true;
            let (k, _) = hive.create_subkey(registry)?;
            for (field, link, _) in &links {
                k.set_value(field, &link.as_os_str())?;
                k.set_value(format!("{field}Hash"), &uninstall::digest_file(link)?)?;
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
        finish()
    })();
    if let Err(error) = result {
        let mut failures = Vec::new();
        let mut record = |result: std::io::Result<()>| {
            if let Err(e) = result {
                failures.push(e);
            }
        };
        record(fs::rename(dest, stage.path()));
        if previous.exists() {
            record(fs::rename(&previous, dest));
        }
        for (_, link, content) in links.into_iter().take(attempted_links) {
            record(match content {
                Some(content) => fs::write(link, content),
                None => {
                    if link.exists() {
                        fs::remove_file(link)
                    } else {
                        Ok(())
                    }
                }
            });
        }
        if attempted_registry {
            record(restore_registry(&hive, registry, old_values.as_ref()));
        }
        if !failures.is_empty() {
            let retained = backup.keep();
            anyhow::bail!(
                "{error:#}; rollback errors: {failures:?}; backup: {}",
                retained.display()
            );
        }
        return Err(error);
    }
    progress(100);
    Ok(app)
}

fn restore_registry(
    hive: &RegKey,
    path: &str,
    old: Option<&std::collections::BTreeMap<String, winreg::RegValue>>,
) -> std::io::Result<()> {
    let Some(old) = old else {
        return match hive.delete_subkey(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            result => result,
        };
    };
    let (entry, _) = hive.create_subkey(path)?;
    for (name, _) in entry.enum_values().collect::<std::io::Result<Vec<_>>>()? {
        if !old.contains_key(&name) {
            entry.delete_value(name)?;
        }
    }
    for (name, value) in old {
        entry.set_raw_value(name, value)?;
    }
    Ok(())
}

pub fn pack(input: &Path, output: &Path) -> Result<()> {
    let mut zip = zip::ZipWriter::new(File::create_new(output)?);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Zstd)
        .compression_level(Some(22));
    let files = source_files(input)?;
    for name in files {
        zip.start_file(name, options)?;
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

#[cfg(test)]
#[test]
fn post_copy_failure_restores_directory_shortcut_and_registry() -> Result<()> {
    let root = tempfile::tempdir()?;
    let source = root.path().join("source");
    let dest = root.path().join("installed");
    fs::create_dir(&source)?;
    fs::create_dir(&dest)?;
    fs::write(dest.join(APP), b"old executable")?;
    for file in FILES {
        fs::write(source.join(file), b"new executable")?;
    }
    fs::write(
        source.join("RA-Studio.exe.sha256"),
        uninstall::digest_file(&source.join(APP))?,
    )?;
    fs::write(source.join("Uninstall.exe"), b"fixture")?;
    let id = uuid::Uuid::new_v4();
    let registry = format!("{REGISTRY}-QA-{id}");
    let link = format!("Velocity rollback QA {id}.lnk");
    let desktop = known(&windows::Win32::UI::Shell::FOLDERID_Desktop)?.join(&link);
    let hive = RegKey::predef(HKEY_CURRENT_USER);
    let (existing, _) = hive.create_subkey(&registry)?;
    existing.set_value("DisplayName", &"old registration")?;
    fs::write(&desktop, b"old shortcut")?;
    let result = install_with(
        &Options {
            destination: dest.clone(),
            desktop: true,
            menu: false,
            registration: true,
        },
        &source,
        &registry,
        &link,
        |_| {},
        || anyhow::bail!("injected post-copy failure"),
    );
    let restored_link = fs::read(&desktop);
    fs::remove_file(&desktop)?;
    let old_name = existing.get_value::<String, _>("DisplayName");
    let new_entry_missing = existing.get_raw_value("UninstallString").is_err();
    drop(existing);
    hive.delete_subkey(&registry)?;
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("injected post-copy failure")
    );
    assert_eq!(fs::read(dest.join(APP))?, b"old executable");
    assert!(!dest.join("Uninstall.exe").exists());
    assert_eq!(restored_link?, b"old shortcut");
    assert_eq!(old_name?, "old registration");
    assert!(new_entry_missing);
    Ok(())
}
