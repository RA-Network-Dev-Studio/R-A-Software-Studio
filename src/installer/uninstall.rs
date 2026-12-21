use sha2::{Digest, Sha256};
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

pub const REGISTRY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\RAStudioVelocity";

pub const FILES: &[&str] = &[
    "RA-Studio.exe",
    "RA-Studio.exe.sha256",
    "vcruntime140.dll",
    "vcruntime140_1.dll",
    "Heebo-LICENSE.txt",
    "Media-LICENSE.txt",
    "Lucide-LICENSE.txt",
    "LICENSE.txt",
];
pub const OPTIONAL_FILES: &[&str] = &["manifest.json", "manifest.sig"];

pub fn digest_file(path: &Path) -> io::Result<String> {
    let mut hash = Sha256::new();
    io::copy(&mut fs::File::open(path)?, &mut hash)?;
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

pub fn remove(registry: &str, expected: &Path) -> io::Result<()> {
    use std::os::windows::fs::MetadataExt;
    let root = RegKey::predef(HKEY_CURRENT_USER);
    let entry = root.open_subkey(registry)?;
    let folder = PathBuf::from(entry.get_value::<std::ffi::OsString, _>("InstallLocation")?);
    if expected != folder
        || !folder.is_absolute()
        || folder.parent().is_none()
        || folder
            .ancestors()
            .any(|p| fs::symlink_metadata(p).map_or(true, |m| m.file_attributes() & 0x400 != 0))
    {
        return Err(io::Error::other(
            "Destination does not match the registered installation",
        ));
    }
    for name in FILES
        .iter()
        .chain(OPTIONAL_FILES)
        .copied()
        .chain(["Uninstall.exe"])
    {
        let path = folder.join(name);
        match fs::symlink_metadata(&path) {
            Ok(m) if m.is_file() && m.file_attributes() & 0x400 == 0 => fs::remove_file(path)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
            _ => return Err(io::Error::other("Unexpected installed file type")),
        }
    }
    for field in ["DesktopLink", "MenuLink"] {
        if let (Ok(path), Ok(expected)) = (
            entry.get_value::<std::ffi::OsString, _>(field),
            entry.get_value::<String, _>(format!("{field}Hash")),
        ) {
            let path = PathBuf::from(path);
            if path
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("lnk"))
                && digest_file(&path).is_ok_and(|actual| actual == expected)
            {
                fs::remove_file(path)?;
            }
        }
    }
    drop(entry);
    root.delete_subkey(registry)?;
    // Settings and anything else owned by the user remain intact.
    let _ = fs::remove_dir(folder);
    Ok(())
}
