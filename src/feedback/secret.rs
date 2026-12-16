use zeroize::Zeroizing;

const AAD: &[u8] = b"RA-Studio/feedback/v2";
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

// The AES key is bound to the provisioning Windows account by DPAPI.
#[cfg_attr(not(test), allow(dead_code))]
pub fn seal(value: &str) -> Option<Vec<u8>> {
    if !valid_url(value) {
        return None;
    }
    crate::sealed::seal(AAD, value.as_bytes())
}
pub fn open(record: &[u8]) -> Option<Zeroizing<String>> {
    let data = crate::sealed::open(AAD, record)?;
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
        let mut record = seal(&url).expect("fixture");
        assert_ne!(record, seal(&url).expect("new nonce"));
        assert!(!record.windows(url.len()).any(|w| w == url.as_bytes()));
        assert_eq!(**open(&record).expect("decode"), url);
        assert!(open(&record[..43]).is_none());
        record[44] ^= 1;
        assert!(open(&record).is_none());
        for invalid in [
            url.replace("discord.com", "discord.com.example.org"),
            format!("{url}?redirect=true"),
            url.replace("https:", "http:"),
        ] {
            assert!(seal(&invalid).is_none())
        }
    }
}
