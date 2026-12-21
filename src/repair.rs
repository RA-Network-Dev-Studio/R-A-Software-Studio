//! Repair only owned, recognizable files. Never trust a digest generated from an
//! unverified executable as a replacement for a missing reference.
use crate::{sealed, storage, vault};
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    io::Write,
    os::windows::{fs::MetadataExt, io::AsRawHandle},
    path::Path,
};

const PROOF: &[u8] = b"RA-Studio/verified-build/v1";

fn ordinary(p: &Path) -> Result<bool> {
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };
    let m = match fs::symlink_metadata(p) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        other => other?,
    };
    ensure!(
        m.is_file() && m.file_attributes() & 0x400 == 0,
        "Unsafe file"
    );
    let f = fs::File::open(p)?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: f owns the live file handle for the duration of this query.
    ensure!(
        unsafe { GetFileInformationByHandle(f.as_raw_handle(), &mut info) } != 0
            && info.nNumberOfLinks == 1,
        "Unexpected link"
    );
    Ok(true)
}
pub fn remember(dir: &Path, digest: &[u8]) -> Result<()> {
    let p = dir.join("security/verified-build.enc");
    if ordinary(&p)?
        && let Ok(old) = vault::bounded(&p, 4096)
        && sealed::open(PROOF, &old).is_some_and(|v| vault::equal(&v, digest))
    {
        return Ok(());
    }
    vault::save(&p, PROOF, digest.to_vec())
}
pub fn restore(dir: &Path, exe: &Path) -> Result<()> {
    restore_with_verification(
        dir,
        exe,
        crate::integrity::verify(exe),
        crate::integrity::authenticode_status(exe),
    )
}
fn restore_with_verification(
    dir: &Path,
    exe: &Path,
    manifest: Result<Option<crate::integrity::VerifiedManifest>>,
    authenticode: crate::integrity::AuthenticodeStatus,
) -> Result<()> {
    use sha2::{Digest, Sha256};
    let manifest = manifest?;
    ensure!(
        authenticode != crate::integrity::AuthenticodeStatus::Invalid,
        "Invalid Authenticode signature"
    );
    let mut name = exe.as_os_str().to_owned();
    name.push(".sha256");
    let path = Path::new(&name);
    if ordinary(path)? {
        return Ok(());
    }
    let expected: Option<zeroize::Zeroizing<Vec<u8>>> = if let Some(manifest) = manifest {
        Some(zeroize::Zeroizing::new(
            hex::decode(manifest.sha256).context("Invalid signed digest")?,
        ))
    } else if authenticode == crate::integrity::AuthenticodeStatus::Valid {
        None
    } else {
        let proof = vault::bounded(&dir.join("security/verified-build.enc"), 4096)?;
        Some(sealed::open(PROOF, &proof).context("No verified reference")?)
    };
    let mut hash = Sha256::new();
    std::io::copy(&mut fs::File::open(exe)?, &mut hash)?;
    let digest = hash.finalize();
    ensure!(
        expected
            .as_ref()
            .is_none_or(|value| vault::equal(&digest, value.as_slice())),
        "Unverified build"
    );
    let mut tmp = tempfile::NamedTempFile::new_in(exe.parent().context("Executable directory")?)?;
    writeln!(tmp, "{}", hex::encode(digest))?;
    tmp.as_file().sync_all()?;
    tmp.persist_noclobber(path)?;
    Ok(())
}
pub fn local(dir: &Path) -> Result<()> {
    ensure!(
        fs::symlink_metadata(dir)?.file_attributes() & 0x400 == 0,
        "Unsafe directory"
    );
    let sec = dir.join("security");
    vault::secure_dir(&sec)?;
    for file in [
        "profile.rastudio",
        "session.dpapi",
        "workspace-v1.required",
        "peer-pins.enc",
        "verified-build.enc",
    ] {
        let p = sec.join(file);
        if ordinary(&p)? {
            vault::private(&p)?
        }
    }
    let store = dir.join("localStorage.json");
    ensure!(ordinary(&store)?, "Missing workspace");
    let marker = sec.join("workspace-v1.required");
    // Preserve the anti-rollback marker. Never seal arbitrary plaintext in an already migrated workspace.
    if !marker.try_exists()? {
        let raw = vault::bounded(&store, (64 << 20) + 65536)?;
        if !raw.starts_with(sealed::MAGIC) {
            let config: serde_json::Map<String, serde_json::Value> = serde_json::from_slice(&raw)?;
            ensure!(
                config.keys().all(|k| storage::KEYS.contains(&k.as_str())),
                "Unknown workspace fields"
            );
        }
        vault::read(&store, vault::WORK, true)?;
        storage::atomic(&marker, b"1")?;
    }
    vault::private(&store)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repair_requires_a_known_good_digest() -> Result<()> {
        use sha2::{Digest, Sha256};
        let d = tempfile::tempdir()?;
        let dir = d.path();
        vault::secure_dir(&dir.join("security"))?;
        let exe = dir.join("app.exe");
        let side = dir.join("app.exe.sha256");
        fs::write(&exe, b"app")?;
        let restore_fixture = || {
            restore_with_verification(
                dir,
                &exe,
                Ok(None),
                crate::integrity::AuthenticodeStatus::Unsigned,
            )
        };
        assert!(restore_fixture().is_err());
        remember(dir, &Sha256::digest(b"app"))?;
        fs::write(&exe, b"modified")?;
        assert!(restore_fixture().is_err() && !side.exists());
        fs::write(&exe, b"app")?;
        restore_fixture()?;
        assert_eq!(
            fs::read_to_string(&side)?.trim(),
            hex::encode(Sha256::digest(b"app"))
        );
        fs::write(&side, b"mismatch")?;
        restore_fixture()?;
        assert_eq!(fs::read(side)?, b"mismatch");
        Ok(())
    }
    #[test]
    fn repair_preserves_rollback_boundary() -> Result<()> {
        let d = tempfile::tempdir()?;
        let p = d.path().join("localStorage.json");
        let json = serde_json::json!({(storage::LANGUAGE):"he"}).to_string();
        fs::write(&p, &json)?;
        local(d.path())?;
        assert_eq!(
            vault::read(&p, vault::WORK, false)?.as_slice(),
            json.as_bytes()
        );
        fs::write(&p, &json)?;
        local(d.path())?;
        assert!(vault::read(&p, vault::WORK, false).is_err());
        let l = d.path().join("other");
        fs::hard_link(&p, &l)?;
        assert!(local(d.path()).is_err());
        Ok(())
    }
}
