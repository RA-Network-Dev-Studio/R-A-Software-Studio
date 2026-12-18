use crate::sealed;
use anyhow::{Context, Result, ensure};
use std::{fs, io::Read, os::windows::fs::MetadataExt, path::Path};
use zeroize::Zeroizing;
pub const WORK: &[u8] = b"RA-Studio/workspace/v1";
pub const QUEUE: &[u8] = b"RA-Studio/outbox/v1";
pub fn equal(a: &[u8], b: &[u8]) -> bool {
    use subtle::ConstantTimeEq;
    a.ct_eq(b).into()
}
pub fn bounded(path: &Path, max: u64) -> Result<sealed::Secret> {
    let m = fs::symlink_metadata(path)?;
    ensure!(
        m.is_file() && m.file_attributes() & 0x400 == 0 && m.len() <= max,
        "invalid protected file"
    );
    let mut data = Zeroizing::new(Vec::with_capacity(m.len() as usize));
    fs::File::open(path)?.take(max + 1).read_to_end(&mut data)?;
    ensure!(data.len() as u64 <= max, "size limit");
    Ok(data)
}
pub fn secure_dir(path: &Path) -> Result<()> {
    fs::create_dir_all(path)?;
    ensure!(
        fs::symlink_metadata(path)?.file_attributes() & 0x400 == 0,
        "invalid security directory"
    );
    private(path)
}
pub fn private(path: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        Security::{Authorization::*, *},
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    };
    let mut name: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: both storage arrays are pointer aligned. The SID remains backed by token_data
    // while Windows copies the ACL. Only handles opened here are closed.
    unsafe {
        let mut token = std::ptr::null_mut();
        ensure!(
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) != 0,
            "Windows user"
        );
        let mut token_data = [0usize; 128];
        let mut n = 0;
        let ok = GetTokenInformation(
            token,
            TokenUser,
            token_data.as_mut_ptr().cast(),
            std::mem::size_of_val(&token_data) as u32,
            &mut n,
        );
        CloseHandle(token);
        ensure!(ok != 0, "Windows SID");
        let sid = (*token_data.as_ptr().cast::<TOKEN_USER>()).User.Sid;
        let mut acl_data = [0usize; 128];
        let acl = acl_data.as_mut_ptr().cast::<ACL>();
        ensure!(
            InitializeAcl(acl, std::mem::size_of_val(&acl_data) as u32, ACL_REVISION) != 0
                && AddAccessAllowedAceEx(
                    acl,
                    ACL_REVISION,
                    OBJECT_INHERIT_ACE | CONTAINER_INHERIT_ACE,
                    0x1f01ff,
                    sid
                ) != 0,
            "Windows ACL"
        );
        let status = SetNamedSecurityInfoW(
            name.as_mut_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            acl,
            std::ptr::null(),
        );
        ensure!(status == 0, "Windows DACL {status}");
    }
    Ok(())
}
pub fn save(path: &Path, purpose: &[u8], input: Vec<u8>) -> Result<()> {
    save_with(path, purpose, input, None)
}
pub fn save_with(
    path: &Path,
    purpose: &[u8],
    input: Vec<u8>,
    key: Option<&sealed::DataKey>,
) -> Result<()> {
    let input = Zeroizing::new(input);
    let limit = if purpose == QUEUE {
        512 << 20
    } else {
        64 << 20
    };
    ensure!(input.len() <= limit, "protected storage limit");
    let ciphertext = match key {
        Some(key) => sealed::seal_keyed(key, purpose, &input),
        None => sealed::seal(purpose, &input),
    }
    .context("protect storage")?;
    crate::storage::atomic(path, &ciphertext)
}
pub fn read(path: &Path, purpose: &[u8], migrate: bool) -> Result<sealed::Secret> {
    read_with(path, purpose, migrate, None)
}
pub fn read_with(
    path: &Path,
    purpose: &[u8],
    migrate: bool,
    key: Option<&sealed::DataKey>,
) -> Result<sealed::Secret> {
    let raw = bounded(
        path,
        if purpose == QUEUE {
            (512 << 20) + 65536
        } else {
            (64 << 20) + 65536
        },
    )?;
    if raw.starts_with(sealed::KEYED) {
        return sealed::open_keyed(key.context("unlock the profile first")?, purpose, &raw)
            .context("protected data failed authentication");
    }
    if raw.starts_with(sealed::MAGIC) {
        return sealed::open(purpose, &raw).context("protected data failed authentication");
    }
    ensure!(migrate, "missing encryption");
    let obj: serde_json::Value = serde_json::from_slice(&raw)?;
    ensure!(
        obj.is_object()
            && (purpose != QUEUE || (obj["workspaces"].is_array() && obj["events"].is_array())),
        "invalid migration"
    );
    save_with(path, purpose, raw.to_vec(), key)?;
    Ok(raw)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migration_and_tamper() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let p = dir.path().join("localStorage.json");
        let fixture = br#"{"board":"unique-sensitive-marker"}"#;
        fs::write(&p, fixture)?;
        assert_eq!(read(&p, WORK, true)?.as_slice(), fixture);
        let mut data = fs::read(&p)?;
        assert!(!data.windows(9).any(|v| v == b"sensitive"));
        assert!(read(&p, QUEUE, false).is_err());
        let i = data.len() - 1;
        data[i] ^= 1;
        fs::write(&p, &data)?;
        assert!(read(&p, WORK, true).is_err());
        assert_eq!(fs::read(p)?, data);
        Ok(())
    }
    #[test]
    fn distinct_nonces_and_wiping() -> Result<()> {
        let mut seen = std::collections::HashSet::new();
        for _ in 0..64 {
            let b = sealed::seal(WORK, b"secret").context("seal")?;
            assert!(seen.insert(b[b.len() - 34..b.len() - 22].to_vec()));
        }
        use zeroize::Zeroize;
        let mut secret = Zeroizing::new([65u8; 32]);
        secret.zeroize();
        assert_eq!(*secret, [0; 32]);
        Ok(())
    }
}
