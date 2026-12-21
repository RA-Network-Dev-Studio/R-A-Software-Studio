use anyhow::{Context, Result, ensure};
use ring::signature::{ED25519, Ed25519KeyPair, KeyPair, UnparsedPublicKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};
use zeroize::Zeroizing;

const FORMAT: &str = "ra-studio-integrity-v1";
const MAX_MANIFEST_BYTES: u64 = 4096;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    format: String,
    version: String,
    sha256: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthenticodeStatus {
    Valid,
    Unsigned,
    Invalid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedManifest {
    pub sha256: String,
    pub version: String,
}

fn manifest_paths(executable: &Path) -> Result<(PathBuf, PathBuf)> {
    let parent = executable.parent().context("Executable has no parent")?;
    Ok((parent.join("manifest.json"), parent.join("manifest.sig")))
}

fn digest_file(path: &Path) -> Result<[u8; 32]> {
    let mut file = File::open(path).context("Could not open executable for integrity check")?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher.finalize().into())
}

fn manifest_bytes(digest: &[u8; 32]) -> Result<Vec<u8>> {
    serde_json::to_vec(&Manifest {
        format: FORMAT.to_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
        sha256: hex::encode(digest),
    })
    .context("Could not encode integrity manifest")
}

fn read_limited(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let metadata = std::fs::metadata(path)?;
    ensure!(
        metadata.is_file() && metadata.len() <= limit,
        "Invalid integrity file"
    );
    let mut file = File::open(path)?;
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= limit, "Integrity file is too large");
    Ok(bytes)
}

pub fn verify(executable: &Path) -> Result<Option<VerifiedManifest>> {
    let key = option_env!("RA_MANIFEST_PUBLIC_KEY_HEX").unwrap_or_default();
    let (manifest, signature) = manifest_paths(executable)?;
    if option_env!("RA_MANIFEST_SIGNATURE_REQUIRED").is_none()
        && !manifest.try_exists()?
        && !signature.try_exists()?
    {
        return Ok(None);
    }
    verify_with_public_key(
        executable,
        &hex::decode(key).context("Invalid embedded public key")?,
    )
    .map(Some)
}

pub fn verify_with_public_key(executable: &Path, public_key: &[u8]) -> Result<VerifiedManifest> {
    let (manifest_path, signature_path) = manifest_paths(executable)?;
    let manifest = read_limited(&manifest_path, MAX_MANIFEST_BYTES)?;
    let signature = read_limited(&signature_path, 256)?;
    let signature = hex::decode(
        std::str::from_utf8(&signature)
            .context("Invalid manifest signature encoding")?
            .trim(),
    )
    .context("Invalid manifest signature encoding")?;
    UnparsedPublicKey::new(&ED25519, public_key)
        .verify(&manifest, &signature)
        .map_err(|_| anyhow::anyhow!("Integrity manifest signature is invalid"))?;

    let parsed: Manifest =
        serde_json::from_slice(&manifest).context("Invalid integrity manifest")?;
    ensure!(parsed.format == FORMAT, "Unsupported integrity manifest");
    ensure!(
        parsed.version == env!("CARGO_PKG_VERSION"),
        "Integrity manifest version does not match this build"
    );
    let digest = hex::decode(&parsed.sha256).context("Invalid manifest digest")?;
    ensure!(digest.len() == 32, "Invalid manifest digest");
    ensure!(
        manifest_bytes(digest.as_slice().try_into().expect("checked digest length"))? == manifest,
        "Integrity manifest is not canonical"
    );

    let actual_digest = digest_file(executable)?;
    ensure!(
        actual_digest.as_slice() == digest.as_slice(),
        "Executable does not match its signed integrity manifest"
    );
    Ok(VerifiedManifest {
        sha256: parsed.sha256,
        version: parsed.version,
    })
}

fn signing_key() -> Result<Ed25519KeyPair> {
    let secret = Zeroizing::new(
        std::env::var("RA_MANIFEST_SIGNING_KEY_HEX")
            .context("RA_MANIFEST_SIGNING_KEY_HEX is required to sign a release")?,
    );
    let seed = Zeroizing::new(hex::decode(&*secret).context("Invalid manifest signing key")?);
    ensure!(seed.len() == 32, "Manifest signing key must be 32 bytes");
    let pair = Ed25519KeyPair::from_seed_unchecked(&seed)
        .map_err(|_| anyhow::anyhow!("Invalid manifest signing key"))?;
    let embedded_key = option_env!("RA_MANIFEST_PUBLIC_KEY_HEX").unwrap_or_default();
    ensure!(
        hex::encode(pair.public_key().as_ref()) == embedded_key,
        "Manifest signing key does not match the embedded public key"
    );

    Ok(pair)
}

fn signed_checksums(checksums: &[u8]) -> Result<Vec<u8>> {
    ensure!(
        !checksums.is_empty() && checksums.len() <= 16 * 1024,
        "Invalid release checksums"
    );
    Ok([b"RA-Studio/release-checksums/v1\n".as_slice(), checksums].concat())
}

pub(crate) fn verify_release_checksums(checksums: &[u8], signature: &[u8]) -> Result<()> {
    let public = hex::decode(env!("RA_MANIFEST_PUBLIC_KEY_HEX"))?;
    verify_release_checksums_with_key(checksums, signature, &public)
}

fn verify_release_checksums_with_key(
    checksums: &[u8],
    signature: &[u8],
    public: &[u8],
) -> Result<()> {
    ensure!(signature.len() <= 256, "Invalid release signature");
    let signature = hex::decode(std::str::from_utf8(signature)?.trim())?;
    UnparsedPublicKey::new(&ED25519, public)
        .verify(&signed_checksums(checksums)?, &signature)
        .map_err(|_| anyhow::anyhow!("Invalid release checksum signature"))
}

pub fn sign_release_checksums(source: &Path, output: &Path) -> Result<()> {
    let key = signing_key()?;
    let checksums = read_limited(source, 16 * 1024)?;
    let signature = format!(
        "{}\n",
        hex::encode(key.sign(&signed_checksums(&checksums)?).as_ref())
    );
    verify_release_checksums(&checksums, signature.as_bytes())?;
    crate::storage::atomic(output, signature.as_bytes())
}

pub fn sign_from_environment(executable: &Path) -> Result<()> {
    let pair = signing_key()?;
    let digest = digest_file(executable)?;
    let manifest = manifest_bytes(&digest)?;
    let signature = pair.sign(&manifest);
    let signature = format!("{}\n", hex::encode(signature.as_ref()));
    let (manifest_path, signature_path) = manifest_paths(executable)?;
    crate::storage::atomic(&manifest_path, &manifest)?;
    crate::storage::atomic(&signature_path, signature.as_bytes())?;
    let sidecar = format!("{}\n", hex::encode(digest));
    crate::storage::atomic(&executable.with_extension("exe.sha256"), sidecar.as_bytes())?;
    verify_with_public_key(executable, pair.public_key().as_ref())?;
    Ok(())
}

#[cfg(windows)]
pub fn authenticode_status(executable: &Path) -> AuthenticodeStatus {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Security::WinTrust::{
        WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO,
        WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_FILE, WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE,
        WTD_STATEACTION_VERIFY, WTD_UI_NONE, WinVerifyTrust,
    };

    let path: Vec<u16> = executable
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut file = WINTRUST_FILE_INFO {
        cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: path.as_ptr(),
        ..Default::default()
    };
    let mut data = WINTRUST_DATA {
        cbStruct: std::mem::size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL,
        ..Default::default()
    };
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let result = unsafe {
        WinVerifyTrust(
            std::ptr::null_mut(),
            &mut action,
            (&mut data as *mut WINTRUST_DATA).cast(),
        )
    };
    data.dwStateAction = WTD_STATEACTION_CLOSE;
    unsafe {
        WinVerifyTrust(
            std::ptr::null_mut(),
            &mut action,
            (&mut data as *mut WINTRUST_DATA).cast(),
        );
    }
    match result {
        0 => AuthenticodeStatus::Valid,
        code if code as u32 == 0x800B0100 => AuthenticodeStatus::Unsigned,
        _ => AuthenticodeStatus::Invalid,
    }
}

#[cfg(not(windows))]
pub fn authenticode_status(_executable: &Path) -> AuthenticodeStatus {
    AuthenticodeStatus::Unsigned
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_key() -> Ed25519KeyPair {
        Ed25519KeyPair::from_seed_unchecked(&[7u8; 32]).expect("test key")
    }

    fn sign_fixture(executable: &Path, pair: &Ed25519KeyPair) {
        let digest = digest_file(executable).expect("digest");
        let manifest = manifest_bytes(&digest).expect("manifest");
        let signature = pair.sign(&manifest);
        let (manifest_path, signature_path) = manifest_paths(executable).expect("paths");
        std::fs::write(manifest_path, manifest).expect("write manifest");
        std::fs::write(signature_path, hex::encode(signature.as_ref())).expect("write signature");
        std::fs::write(
            executable.with_extension("exe.sha256"),
            format!("{}\n", hex::encode(digest)),
        )
        .expect("write checksum sidecar");
    }

    #[test]
    fn signed_manifest_rejects_replaced_binary_and_checksum_sidecar() {
        let dir = tempfile::tempdir().expect("temporary directory");
        let executable = dir.path().join("ra-studio.exe");
        let pair = test_key();
        std::fs::write(&executable, b"trusted executable").expect("write executable");
        sign_fixture(&executable, &pair);

        assert!(
            verify_with_public_key(&executable, pair.public_key().as_ref()).is_ok(),
            "valid signed build must verify"
        );

        std::fs::write(&executable, b"replaced executable").expect("replace executable");
        let replacement_digest = digest_file(&executable).expect("replacement digest");
        std::fs::write(
            executable.with_extension("exe.sha256"),
            format!("{}\n", hex::encode(replacement_digest)),
        )
        .expect("replace checksum sidecar");

        assert!(
            verify_with_public_key(&executable, pair.public_key().as_ref()).is_err(),
            "replacing both the binary and unsigned checksum must not bypass the signature"
        );
    }
}

#[cfg(test)]
#[test]
fn detached_release_signature_binds_the_exact_checksums() -> Result<()> {
    let key = Ed25519KeyPair::from_seed_unchecked(&[0x42; 32])
        .map_err(|_| anyhow::anyhow!("test signing key"))?;
    let original = b"checksum  installer.exe\n";
    let signature = hex::encode(key.sign(&signed_checksums(original)?).as_ref());
    let public = key.public_key().as_ref();
    verify_release_checksums_with_key(original, signature.as_bytes(), public)?;
    assert!(
        verify_release_checksums_with_key(
            b"modified  installer.exe\n",
            signature.as_bytes(),
            public
        )
        .is_err()
    );
    assert!(verify_release_checksums_with_key(original, signature.as_bytes(), &[5; 32]).is_err());
    Ok(())
}
