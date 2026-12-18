use aes_gcm::{Aes256Gcm, KeyInit, Nonce, aead::AeadInPlace};
use zeroize::Zeroizing;

pub fn join(a: &[u8; 32], b: &[u8; 32]) -> Zeroizing<[u8; 32]> {
    let mut key = Zeroizing::new([0; 32]);
    for (i, byte) in key.iter_mut().enumerate() {
        *byte = a[i] ^ b[31 - i];
    }
    key
}

const AAD: &[u8] = b"RA-Studio/feedback/v3";
pub fn valid_url(value: &str) -> bool {
    let Some((id, token)) = value
        .strip_prefix("https://discord.com/api/webhooks/")
        .and_then(|s| s.split_once('/'))
    else {
        return false;
    };
    (15..=20).contains(&id.len())
        && id.bytes().all(|c| c.is_ascii_digit())
        && (32..=200).contains(&token.len())
        && token
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
}

// This protects the URL from plaintext inspection. The executable can reconstruct its key.
#[cfg_attr(not(test), allow(dead_code))]
pub fn seal(key: &[u8; 32], value: &str) -> Option<Vec<u8>> {
    if !valid_url(value) {
        return None;
    }
    let mut iv = [0; 12];
    getrandom::fill(&mut iv).ok()?;
    let mut data = Zeroizing::new(Vec::with_capacity(value.len() + 16));
    data.extend_from_slice(value.as_bytes());
    Aes256Gcm::new_from_slice(key)
        .ok()?
        .encrypt_in_place(Nonce::from_slice(&iv), AAD, &mut *data)
        .ok()?;
    let mut record = iv.to_vec();
    record.extend_from_slice(&data);
    Some(record)
}

pub fn open(key: &[u8; 32], record: &[u8]) -> Option<Zeroizing<String>> {
    if !(28..=300).contains(&record.len()) {
        return None;
    }
    let (iv, ciphertext) = record.split_at(12);
    let mut data = Zeroizing::new(ciphertext.to_vec());
    Aes256Gcm::new_from_slice(key)
        .ok()?
        .decrypt_in_place(Nonce::from_slice(iv), AAD, &mut *data)
        .ok()?;
    let value = std::str::from_utf8(&data).ok()?;
    valid_url(value).then(|| Zeroizing::new(value.to_owned()))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn build_cipher_roundtrip_and_authentication() {
        let url = format!(
            "https://discord.com/api/webhooks/{}/{}",
            123456789012345678u64,
            "fake_token-".repeat(6)
        );
        let key = join(&[19; 32], &[21; 32]);
        let mut record = seal(&key, &url).expect("fixture");
        assert_ne!(record, seal(&key, &url).expect("new nonce"));
        assert!(!record.windows(url.len()).any(|w| w == url.as_bytes()));
        assert_eq!(**open(&key, &record).expect("decode"), url);
        assert!(open(&key, &record[..43]).is_none());
        assert!(open(&[0; 32], &record).is_none());
        record[44] ^= 1;
        assert!(open(&key, &record).is_none());
        for invalid in [
            url.replace("discord.com", "discord.com.example.org"),
            format!("{url}?redirect=true"),
            url.replace("https:", "http:"),
        ] {
            assert!(seal(&key, &invalid).is_none())
        }
    }
}
