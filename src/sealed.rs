//! Purpose-bound Windows user envelopes. Shared with the feedback build step.
use aes_gcm::{Aes256Gcm, KeyInit, Nonce, aead::AeadInPlace};
use zeroize::{Zeroize, Zeroizing};
pub type Secret = Zeroizing<Vec<u8>>;
pub const MAGIC: &[u8; 8] = b"RAV9GCM\0";
pub fn protect(bytes: &[u8], purpose: &[u8], encrypt: bool) -> Option<Secret> {
    use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};
    let blob = |b: &[u8]| CRYPT_INTEGER_BLOB {
        cbData: b.len() as u32,
        pbData: b.as_ptr().cast_mut(),
    };
    if bytes.is_empty() || bytes.len() > 65536 {
        return None;
    }
    let input = blob(bytes);
    let entropy = blob(purpose);
    let extra = if purpose.is_empty() {
        std::ptr::null()
    } else {
        &entropy
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    // SAFETY: DPAPI borrows the live slices synchronously and returns a LocalAlloc buffer.
    unsafe {
        let ok = if encrypt {
            CryptProtectData(
                &input,
                std::ptr::null(),
                extra,
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &input,
                std::ptr::null_mut(),
                extra,
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if ok == 0 || out.pbData.is_null() {
            return None;
        }
        let raw = std::slice::from_raw_parts_mut(out.pbData, out.cbData as usize);
        let copy = Zeroizing::new(raw.to_vec());
        raw.zeroize();
        LocalFree(out.pbData.cast());
        Some(copy)
    }
}
pub fn seal(purpose: &[u8], plain: &[u8]) -> Option<Vec<u8>> {
    let mut key = Zeroizing::new([0; 32]);
    getrandom::fill(key.as_mut()).ok()?;
    let mut iv = [0; 12];
    getrandom::fill(&mut iv).ok()?;
    let wrapped = protect(key.as_ref(), purpose, true)?;
    let mut out = Vec::with_capacity(40 + wrapped.len() + plain.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&(wrapped.len() as u32).to_le_bytes());
    out.extend_from_slice(&wrapped);
    out.extend_from_slice(&iv);
    let mut data = Secret::new(Vec::with_capacity(plain.len() + 16));
    data.extend_from_slice(plain);
    Aes256Gcm::new_from_slice(key.as_ref())
        .ok()?
        .encrypt_in_place(Nonce::from_slice(&iv), purpose, &mut *data)
        .ok()?;
    out.extend_from_slice(&data);
    Some(out)
}
pub fn open(purpose: &[u8], record: &[u8]) -> Option<Secret> {
    if !record.starts_with(MAGIC) {
        return None;
    }
    let n = u32::from_le_bytes(record.get(8..12)?.try_into().ok()?) as usize;
    let key = protect(record.get(12..12 + n)?, purpose, false)?;
    let iv = record.get(12 + n..24 + n)?;
    let mut data = Secret::new(record.get(24 + n..)?.to_vec());
    Aes256Gcm::new_from_slice(&key)
        .ok()?
        .decrypt_in_place(Nonce::from_slice(iv), purpose, &mut *data)
        .ok()?;
    Some(data)
}

pub type DataKey = Zeroizing<[u8; 32]>;
pub const KEYED: &[u8; 8] = b"RAKEYG1\0";

pub fn seal_keyed(key: &DataKey, purpose: &[u8], plain: &[u8]) -> Option<Vec<u8>> {
    let mut iv = [0; 12];
    getrandom::fill(&mut iv).ok()?;
    let mut data = Secret::new(Vec::with_capacity(plain.len() + 16));
    data.extend_from_slice(plain);
    Aes256Gcm::new_from_slice(key.as_ref())
        .ok()?
        .encrypt_in_place(Nonce::from_slice(&iv), purpose, &mut *data)
        .ok()?;
    let mut record = Vec::with_capacity(20 + data.len());
    record.extend_from_slice(KEYED);
    record.extend_from_slice(&iv);
    record.extend_from_slice(&data);
    Some(record)
}

pub fn open_keyed(key: &DataKey, purpose: &[u8], record: &[u8]) -> Option<Secret> {
    let record = record.strip_prefix(KEYED)?;
    let (iv, data) = record.split_at_checked(12)?;
    let mut data = Secret::new(data.to_vec());
    Aes256Gcm::new_from_slice(key.as_ref())
        .ok()?
        .decrypt_in_place(Nonce::from_slice(iv), purpose, &mut *data)
        .ok()?;
    Some(data)
}
