use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Cursor, Read, Seek, SeekFrom, Write},
    os::windows::{ffi::OsStrExt, fs::MetadataExt},
    path::{Path, PathBuf},
};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};
const MARK: &[u8; 8] = b"RAVZIP1!";
const REGISTRY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\RAStudioVelocity";
const APP: &str = "RA-Studio.exe";
const FILES: &[&str] = &[
    APP,
    "RA-Studio.exe.sha256",
    "vcruntime140.dll",
    "vcruntime140_1.dll",
    "Heebo-LICENSE.txt",
    "Media-LICENSE.txt",
    "Lucide-LICENSE.txt",
    "LICENSE.txt",
];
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
fn bundle(path: &Path) -> Result<(Vec<u8>, u64)> {
    let mut f = File::open(path)?;
    let file_size = f.metadata()?.len();
    let test_footer = |f: &mut File, start: u64| -> Result<Option<[u8; 16]>> {
        f.seek(SeekFrom::Start(start))?;
        let mut footer = [0; 16];
        f.read_exact(&mut footer)?;
        Ok((&footer[8..] == MARK).then_some(footer))
    };
    let mut end = file_size
        .checked_sub(16)
        .context("Installer payload missing")?;
    let mut footer = test_footer(&mut f, end)?;
    // Authenticode appends the certificate after the overlay and can add up to seven padding bytes.
    if footer.is_none() {
        let mut value = [0; 4];
        f.seek(SeekFrom::Start(0x3c))?;
        f.read_exact(&mut value)?;
        let pe = u64::from(u32::from_le_bytes(value));
        f.seek(SeekFrom::Start(pe + 24))?;
        let mut kind = [0; 2];
        f.read_exact(&mut kind)?;
        ensure!(u16::from_le_bytes(kind) == 0x20b, "Invalid PE x64 header");
        f.seek(SeekFrom::Start(pe + 24 + 112 + 4 * 8))?;
        f.read_exact(&mut value)?;
        let certificate = u64::from(u32::from_le_bytes(value));
        ensure!(
            (23..file_size).contains(&certificate),
            "Invalid certificate offset"
        );
        for padding in 0..=7 {
            end = certificate - 16 - padding;
            if let Some(candidate) = test_footer(&mut f, end)? {
                footer = Some(candidate);
                break;
            }
        }
    }
    let footer = footer.context("Installer payload missing")?;
    let size = u64::from_le_bytes(footer[..8].try_into()?);
    ensure!(
        size > 0 && size < CAPACITY && size < end,
        "Invalid payload size"
    );
    f.seek(SeekFrom::Start(end - size))?;
    let mut zip = vec![0; size as usize];
    f.read_exact(&mut zip)?;
    Ok((zip, end - size))
}
fn extract(bytes: Vec<u8>, folder: &Path, mut progress: impl FnMut(u8)) -> Result<()> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
    ensure!(zip.len() == FILES.len(), "Unexpected package entries");
    let size = u64::try_from(zip.decompressed_size().context("Unknown payload size")?)?;
    ensure!(size > 0 && size < CAPACITY, "Payload exceeds limit");
    let mut done = 0;
    for name in FILES {
        let mut source = zip.by_name(name)?;
        ensure!(
            source.is_file() && !source.is_symlink(),
            "Unexpected package entry"
        );
        let mut file = File::options()
            .write(true)
            .create_new(true)
            .open(folder.join(name))?;
        let mut block = [0; 65536];
        loop {
            let n = source.read(&mut block)?;
            if n == 0 {
                break;
            }
            done += n as u64;
            ensure!(done <= size, "Unexpected payload length");
            file.write_all(&block[..n])?;
            progress((done * 94 / size) as u8);
        }
        file.sync_all()?;
    }
    let checksum = fs::read_to_string(folder.join("RA-Studio.exe.sha256"))?;
    let mut digest = Sha256::new();
    std::io::copy(&mut File::open(folder.join(APP))?, &mut digest)?;
    ensure!(
        checksum
            .trim()
            .eq_ignore_ascii_case(&hex::encode(digest.finalize())),
        "Executable checksum mismatch"
    );
    Ok(())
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
pub fn install(options: &Options, mut progress: impl FnMut(u8)) -> Result<PathBuf> {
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
    let exe = std::env::current_exe()?;
    let (payload, stub) = bundle(&exe)?;
    extract(payload, stage.path(), &mut progress)?;
    if options.registration {
        let mut utility = File::create(stage.path().join("Uninstall.exe"))?;
        std::io::copy(&mut File::open(exe)?.take(stub), &mut utility)?;
        utility.sync_all()?;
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
    for (enable, id) in [
        (options.desktop, FOLDERID_Desktop),
        (options.menu, FOLDERID_Programs),
    ] {
        if enable {
            shortcut(&known(&id)?.join("R&A Studio Velocity.lnk"), &app)?;
        }
    }
    if options.registration {
        let (k, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(REGISTRY)?;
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
        .compression_level(Some(19));
    for name in FILES {
        zip.start_file(*name, options)?;
        std::io::copy(&mut File::open(input.join(name))?, &mut zip)?;
    }
    zip.finish()?.sync_all()?;
    Ok(())
}

pub fn verify() -> Result<()> {
    let (data, _) = bundle(&std::env::current_exe()?)?;
    let folder = tempfile::tempdir()?;
    extract(data, folder.path(), |_| {})
}
pub fn uninstall() -> Result<()> {
    let hk = RegKey::predef(HKEY_CURRENT_USER);
    let key = hk.open_subkey(REGISTRY)?;
    let folder: std::ffi::OsString = key.get_value("InstallLocation")?;
    let folder = PathBuf::from(folder);
    let current = std::env::current_exe()?;
    ensure!(
        folder.is_absolute() && current.parent() == Some(&folder) && normal(&folder),
        "Uninstall path mismatch"
    );
    for file in FILES {
        let path = folder.join(file);
        if path.is_file() && normal(&path) {
            fs::remove_file(path)?;
        }
    }
    hk.delete_subkey(REGISTRY)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isolated_extraction_and_digest() -> Result<()> {
        for valid in [true, false] {
            let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
            for name in FILES {
                out.start_file(
                    *name,
                    zip::write::SimpleFileOptions::default()
                        .compression_method(zip::CompressionMethod::Zstd),
                )?;
                if *name == "RA-Studio.exe.sha256" && valid {
                    out.write_all(hex::encode(Sha256::digest(b"fixture")).as_bytes())?;
                } else {
                    out.write_all(b"fixture")?;
                }
            }
            let dir = tempfile::tempdir()?;
            assert_eq!(
                extract(out.finish()?.into_inner(), dir.path(), |_| {}).is_ok(),
                valid
            );
            assert_eq!(fs::read(dir.path().join(APP))?, b"fixture");
        }
        Ok(())
    }
}
