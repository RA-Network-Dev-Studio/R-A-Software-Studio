use aes_gcm::{Aes256Gcm, KeyInit, Nonce, aead::AeadInPlace};
use anyhow::{Context, Result, ensure};
use data_encoding::BASE32_NOPAD;
use serde::{Deserialize, Serialize};
use std::path::Path;
use zeroize::Zeroizing;

pub type RecoveryKey = Zeroizing<[u8; 32]>;
pub const PROFILE_PURPOSE: &[u8] = b"RA-Studio/recovery/profile/v1";
pub const ARCHIVE_PURPOSE: &[u8] = b"RA-Studio/recovery/archive/v1";
const LOCAL_PURPOSE: &[u8] = b"RA-Studio/recovery/local-key/v1";
const CHECKSUM_PURPOSE: &[u8] = b"RA-Studio/recovery/checksum/v1";
const VERSION: u8 = 1;
const MAX_PLAINTEXT: usize = 20 * 1024 * 1024;

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Wrapped {
    version: u8,
    nonce_hex: String,
    ciphertext_hex: String,
}

pub fn generate() -> Result<RecoveryKey> {
    let mut key = RecoveryKey::default();
    getrandom::fill(key.as_mut()).map_err(|_| anyhow::anyhow!("recovery key entropy"))?;
    Ok(key)
}

fn checksum(key: &[u8; 32]) -> [u8; 4] {
    use sha2::Digest;
    let mut digest = sha2::Sha256::new();
    digest.update(CHECKSUM_PURPOSE);
    digest.update(key);
    digest.finalize()[..4]
        .try_into()
        .expect("fixed checksum length")
}

pub fn encode(key: &RecoveryKey) -> String {
    let mut payload = Zeroizing::new([0u8; 36]);
    payload[..32].copy_from_slice(key.as_ref());
    payload[32..].copy_from_slice(&checksum(key));
    let encoded = BASE32_NOPAD.encode(&*payload);
    let mut output = String::from("RA1");
    for group in encoded.as_bytes().chunks(4) {
        output.push('-');
        output.push_str(std::str::from_utf8(group).expect("Base32 is ASCII"));
    }
    output
}

pub fn decode(value: &str) -> Result<RecoveryKey> {
    ensure!(
        value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c.is_ascii_whitespace()),
        "Invalid recovery key format"
    );
    let compact = Zeroizing::new(
        value
            .chars()
            .filter(|c| *c != '-' && !c.is_ascii_whitespace())
            .map(|c| c.to_ascii_uppercase())
            .collect::<String>(),
    );
    let encoded = compact
        .as_str()
        .strip_prefix("RA1")
        .context("Unsupported recovery key format")?;
    let payload = Zeroizing::new(
        BASE32_NOPAD
            .decode(encoded.as_bytes())
            .context("Invalid recovery key encoding")?,
    );
    ensure!(payload.len() == 36, "Invalid recovery key length");
    let mut key = RecoveryKey::default();
    key.copy_from_slice(&payload[..32]);
    ensure!(
        crate::vault::equal(&checksum(&key), &payload[32..]),
        "Recovery key checksum mismatch"
    );
    Ok(key)
}

pub fn seal(key: &RecoveryKey, purpose: &[u8], plaintext: &[u8]) -> Result<Wrapped> {
    ensure!(
        plaintext.len() <= MAX_PLAINTEXT,
        "Recovery data is too large"
    );
    let mut nonce = [0u8; 12];
    getrandom::fill(&mut nonce).map_err(|_| anyhow::anyhow!("recovery nonce"))?;
    let mut ciphertext = Zeroizing::new(plaintext.to_vec());
    Aes256Gcm::new_from_slice(key.as_ref())
        .map_err(|_| anyhow::anyhow!("recovery key"))?
        .encrypt_in_place(Nonce::from_slice(&nonce), purpose, &mut *ciphertext)
        .map_err(|_| anyhow::anyhow!("recovery encryption"))?;
    Ok(Wrapped {
        version: VERSION,
        nonce_hex: hex::encode(nonce),
        ciphertext_hex: hex::encode(&*ciphertext),
    })
}

pub fn open(key: &RecoveryKey, purpose: &[u8], wrapped: &Wrapped) -> Result<Zeroizing<Vec<u8>>> {
    ensure!(wrapped.version == VERSION, "Unsupported recovery data");
    ensure!(
        wrapped.nonce_hex.len() == 24
            && wrapped.ciphertext_hex.len() >= 32
            && wrapped.ciphertext_hex.len() <= (MAX_PLAINTEXT + 16) * 2
            && wrapped.ciphertext_hex.len().is_multiple_of(2),
        "Invalid recovery data"
    );
    let nonce = hex::decode(&wrapped.nonce_hex).context("Invalid recovery nonce")?;
    let mut ciphertext = Zeroizing::new(
        hex::decode(&wrapped.ciphertext_hex).context("Invalid recovery ciphertext")?,
    );
    Aes256Gcm::new_from_slice(key.as_ref())
        .map_err(|_| anyhow::anyhow!("recovery key"))?
        .decrypt_in_place(Nonce::from_slice(&nonce), purpose, &mut *ciphertext)
        .map_err(|_| anyhow::anyhow!("Recovery key authentication failed"))?;
    Ok(ciphertext)
}

pub fn save_local(path: &Path, key: &RecoveryKey) -> Result<()> {
    let protected = crate::sealed::protect(key.as_ref(), LOCAL_PURPOSE, true)
        .context("Could not protect the local recovery key")?;
    crate::storage::atomic(path, &protected)
}

pub fn load_local(path: &Path) -> Result<RecoveryKey> {
    let raw = crate::vault::bounded(path, 4096)?;
    let plaintext = Zeroizing::new(
        crate::sealed::protect(&raw, LOCAL_PURPOSE, false)
            .context("Could not open the local recovery key")?,
    );
    ensure!(plaintext.len() == 32, "Invalid local recovery key");
    let mut key = RecoveryKey::default();
    key.copy_from_slice(&plaintext);
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base32_key_roundtrips_and_rejects_a_bad_checksum() -> Result<()> {
        let key = RecoveryKey::new([0x5a; 32]);
        let encoded = encode(&key);
        assert!(encoded.starts_with("RA1-"));
        assert_eq!(decode(&encoded)?.as_ref(), key.as_ref());
        let mut damaged = encoded.into_bytes();
        let last = damaged.len() - 1;
        damaged[last] = if damaged[last] == b'A' { b'B' } else { b'A' };
        assert!(decode(std::str::from_utf8(&damaged)?).is_err());
        Ok(())
    }

    #[test]
    fn recovery_wrap_authenticates_purpose_and_plaintext() -> Result<()> {
        let key = RecoveryKey::new([0x23; 32]);
        let wrapped = seal(&key, PROFILE_PURPOSE, b"profile fixture")?;
        assert_eq!(&*open(&key, PROFILE_PURPOSE, &wrapped)?, b"profile fixture");
        assert!(open(&key, ARCHIVE_PURPOSE, &wrapped).is_err());
        Ok(())
    }
}
