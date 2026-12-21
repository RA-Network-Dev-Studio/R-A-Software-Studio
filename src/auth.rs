use crate::storage::atomic;
use aes_gcm::{Aes256Gcm, KeyInit, Nonce, Tag, aead::AeadInPlace};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use zeroize::{Zeroize, Zeroizing};

const MAX_IDENTITY_BYTES: usize = 10 * 1024 * 1024;
// A recovery-enabled profile can store two hex-encoded copies of the identity.
pub(crate) const MAX_PROFILE_BYTES: u64 = (4 * MAX_IDENTITY_BYTES + 1024 * 1024) as u64;

const V3: &str = "RA-STUDIO-VAULT-V3";
const REMEMBERED: &[u8] = b"RA-Studio/remembered-session/v1";
const SESSION: &[u8] = b"RA-Studio/dpapi-session/v2";
const V2: &str = "RA-STUDIO-VAULT-V2";
const INVALID: &str = "סיסמה שגויה או קובץ פרופיל פגום";
type Key = Zeroizing<[u8; 32]>;
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
fn random<const N: usize>() -> Result<[u8; N]> {
    let mut x = [0; N];
    getrandom::fill(&mut x).map_err(|_| anyhow::anyhow!("random"))?;
    Ok(x)
}
fn user(name: &str) -> Result<String> {
    let name = name.trim();
    ensure!(
        (2..=32).contains(&name.encode_utf16().count())
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || "_. -".contains(c)),
        "שם המשתמש חייב להכיל 2–32 תווים תקינים"
    );
    Ok(name.to_owned())
}
fn dpapi(input: &[u8], encrypt: bool) -> Result<Zeroizing<Vec<u8>>> {
    crate::sealed::protect(input, SESSION, encrypt).context("Windows DPAPI")
}
fn token_key(path: &Path, legacy: bool) -> Result<Key> {
    let raw = crate::vault::bounded(path, 16384)?;
    let bytes = dpapi(&raw, false).or_else(|e| {
        if legacy {
            crate::sealed::protect(&raw, b"", false).ok_or(e)
        } else {
            Err(e)
        }
    })?;
    let mut key = Key::default();
    hex::decode_to_slice(&bytes, key.as_mut())?;
    Ok(key)
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Identity {
    pub username: String,
    identity_key_hex: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    data_key_hex: Option<String>,
    created_at: u64,
    pub avatar_data_url: Option<String>,
    pub banner_data_url: Option<String>,
}
impl Drop for Identity {
    fn drop(&mut self) {
        self.identity_key_hex.zeroize();
        self.data_key_hex.zeroize();
    }
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Envelope {
    format: String,
    username: String,
    kdf: Value,
    cipher: String,
    iv_hex: String,
    auth_tag_hex: String,
    ciphertext_hex: String,
    updated_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    recovery: Option<crate::recovery::Wrapped>,
}
fn derive(kdf: &Value, password: &str) -> Result<Key> {
    let mut key = Key::default();
    let salt = hex::decode(kdf["saltHex"].as_str().context("salt")?)?;
    ensure!(salt.len() == 32, INVALID);
    let param = |k: &str| kdf[k].as_u64().context("KDF");
    match kdf["algorithm"].as_str() {
        Some("Argon2id") => {
            ensure!(
                param("memoryKiB")? == 65536
                    && param("iterations")? == 3
                    && param("parallelism")? == 1
                    && param("version")? == 19,
                INVALID
            );
            let params =
                argon2::Params::new(65536, 3, 1, Some(32)).map_err(|_| anyhow::anyhow!(INVALID))?;
            let mut blocks = Zeroizing::new(vec![argon2::Block::default(); params.block_count()]);
            argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params)
                .hash_password_into_with_memory(
                    password.as_bytes(),
                    &salt,
                    key.as_mut(),
                    &mut *blocks,
                )
                .map_err(|_| anyhow::anyhow!(INVALID))?;
        }
        Some("scrypt") => {
            let (n, r, p) = (param("N")?, param("r")?, param("p")?);
            ensure!(
                matches!(n, 16384 | 32768)
                    && (1..=16).contains(&r)
                    && (1..=4).contains(&p)
                    && 128 * r * (n + p + 2) <= 64 * 1024 * 1024,
                INVALID
            );
            let params = scrypt::Params::new(n.ilog2() as u8, r as u32, p as u32, 32)
                .map_err(|_| anyhow::anyhow!(INVALID))?;
            scrypt::scrypt(password.as_bytes(), &salt, &params, key.as_mut())
                .map_err(|_| anyhow::anyhow!(INVALID))?;
        }
        Some("PBKDF2") => {
            let n = param("iterations")?;
            ensure!((100000..=1000000).contains(&n), INVALID);
            pbkdf2::pbkdf2_hmac::<sha2::Sha512>(password.as_bytes(), &salt, n as u32, key.as_mut());
        }
        _ => bail!(INVALID),
    }
    Ok(key)
}
fn canonical_v3_aad(username: &str, kdf: &Value) -> Result<Vec<u8>> {
    ensure!(kdf["algorithm"] == "Argon2id", INVALID);
    let mut aad = V3.as_bytes().to_vec();
    let username_len = u32::try_from(username.len())?;
    aad.extend_from_slice(&username_len.to_be_bytes());
    aad.extend_from_slice(username.as_bytes());
    aad.extend_from_slice(b"Argon2id");
    for name in ["memoryKiB", "iterations", "parallelism", "version"] {
        let value = u32::try_from(kdf[name].as_u64().context("KDF parameter")?)?;
        aad.extend_from_slice(&value.to_be_bytes());
    }
    let salt = hex::decode(kdf["saltHex"].as_str().context("KDF salt")?)?;
    ensure!(salt.len() == 32, INVALID);
    aad.extend_from_slice(&salt);
    Ok(aad)
}
fn historical_v3_aad(username: &str, kdf: &Value) -> Result<Vec<u8>> {
    let ordered_kdf = format!(
        "{{\"algorithm\":{},\"version\":{},\"memoryKiB\":{},\"iterations\":{},\"parallelism\":{},\"saltHex\":{}}}",
        serde_json::to_string(&kdf["algorithm"])?,
        serde_json::to_string(&kdf["version"])?,
        serde_json::to_string(&kdf["memoryKiB"])?,
        serde_json::to_string(&kdf["iterations"])?,
        serde_json::to_string(&kdf["parallelism"])?,
        serde_json::to_string(&kdf["saltHex"])?
    );
    Ok(format!("{V3}:{username}:{ordered_kdf}").into_bytes())
}
fn fresh(password: &str) -> Result<(Key, Value)> {
    ensure!(
        (12..=1024).contains(&password.encode_utf16().count()),
        "נדרשת סיסמה באורך 12–1024 תווים"
    );
    fresh_key(password)
}
fn fresh_key(password: &str) -> Result<(Key, Value)> {
    let kdf = json!({"algorithm":"Argon2id","version":19,"memoryKiB":65536,"iterations":3,"parallelism":1,"saltHex":hex::encode(random::<32>()?)});
    Ok((derive(&kdf, password)?, kdf))
}
impl Envelope {
    fn read(path: &Path) -> Result<Self> {
        let v: Self = serde_json::from_slice(&crate::vault::bounded(path, MAX_PROFILE_BYTES)?)?;
        ensure!(
            matches!(v.format.as_str(), V3 | V2 | "RA-STUDIO-VAULT-V1")
                && (v.format == V3) == (v.kdf["algorithm"] == "Argon2id")
                && v.cipher == "AES-256-GCM"
                && (2..=32).contains(&v.username.encode_utf16().count())
                && v.iv_hex.len() == 24
                && v.auth_tag_hex.len() == 32
                && v.ciphertext_hex.len() <= 2 * MAX_IDENTITY_BYTES,
            INVALID
        );
        Ok(v)
    }
    fn decrypt(self, key: Key) -> Result<Session> {
        let iv = hex::decode(&self.iv_hex)?;
        let tag = hex::decode(&self.auth_tag_hex)?;
        let ciphertext = hex::decode(&self.ciphertext_hex)?;
        let cipher =
            Aes256Gcm::new_from_slice(key.as_ref()).map_err(|_| anyhow::anyhow!("invalid key"))?;
        let decrypt = |aad: &[u8]| -> Result<Zeroizing<Vec<u8>>> {
            let mut plain = Zeroizing::new(ciphertext.clone());
            cipher
                .decrypt_in_place_detached(
                    Nonce::from_slice(&iv),
                    aad,
                    plain.as_mut_slice(),
                    Tag::from_slice(&tag),
                )
                .map_err(|_| anyhow::anyhow!(INVALID))?;
            Ok(plain)
        };
        let (plain, needs_canonical_reseal) = if self.format == V3 {
            let canonical = canonical_v3_aad(&self.username, &self.kdf)?;
            match decrypt(&canonical) {
                Ok(plain) => (plain, false),
                Err(_) => {
                    let historical = historical_v3_aad(&self.username, &self.kdf)?;
                    let current = format!("{V3}:{}:{}", self.username, self.kdf);
                    (
                        decrypt(&historical).or_else(|_| decrypt(current.as_bytes()))?,
                        true,
                    )
                }
            }
        } else {
            let aad = if self.format == V2 {
                format!("{V2}:{}", self.username)
            } else {
                String::new()
            };
            (decrypt(aad.as_bytes())?, true)
        };
        let identity: Identity = serde_json::from_slice(&plain)?;
        ensure!(
            identity.username == self.username
                && identity.identity_key_hex.len() == 64
                && identity
                    .identity_key_hex
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit()),
            INVALID
        );
        Ok(Session {
            identity,
            key,
            kdf: self.kdf,
            needs_canonical_reseal,
            recovery: self.recovery,
            recovery_key: None,
        })
    }
    fn unlock(self, password: &str) -> Result<Session> {
        let key = derive(&self.kdf, password)?;
        self.decrypt(key)
    }
}
pub struct Session {
    pub identity: Identity,
    key: Key,
    kdf: Value,
    needs_canonical_reseal: bool,
    recovery: Option<crate::recovery::Wrapped>,
    recovery_key: Option<crate::recovery::RecoveryKey>,
}
impl Session {
    pub fn peer_key(&self) -> Result<Key> {
        let mut seed = Key::default();
        hex::decode_to_slice(&self.identity.identity_key_hex, seed.as_mut())?;
        let mut key = Key::default();
        hkdf::Hkdf::<sha2::Sha256>::new(None, seed.as_ref())
            .expand(b"RA-STUDIO/p2p-identity/v1", key.as_mut())
            .map_err(|_| anyhow::anyhow!(INVALID))?;
        Ok(key)
    }
    pub fn data_key(&self) -> Option<Key> {
        let mut key = Key::default();
        hex::decode_to_slice(self.identity.data_key_hex.as_ref()?, key.as_mut()).ok()?;
        Some(key)
    }
    pub fn recovery_key(&self) -> Option<&crate::recovery::RecoveryKey> {
        self.recovery_key.as_ref()
    }
    pub fn recovery_enabled(&self) -> bool {
        self.recovery.is_some()
    }
    fn refresh_recovery(&mut self) -> Result<()> {
        if self.recovery.is_some() {
            let Some(key) = self.recovery_key.as_ref() else {
                // An imported profile can have a wrapper but no local recovery key.
                // Invalidate the stale copy so Settings can provision a new key.
                self.recovery = None;
                return Ok(());
            };
            let identity = Zeroizing::new(serde_json::to_vec(&self.identity)?);
            self.recovery = Some(crate::recovery::seal(
                key,
                crate::recovery::PROFILE_PURPOSE,
                &identity,
            )?);
        }
        Ok(())
    }
    fn seal(&self) -> Result<Vec<u8>> {
        let iv = random::<12>()?;
        let mut data = Zeroizing::new(serde_json::to_vec(&self.identity)?);
        let version = if self.kdf["algorithm"] == "Argon2id" {
            V3
        } else {
            V2
        };
        let aad = if version == V3 {
            canonical_v3_aad(&self.identity.username, &self.kdf)?
        } else {
            format!("{V2}:{}", self.identity.username).into_bytes()
        };
        let cipher = Aes256Gcm::new_from_slice(self.key.as_ref())
            .map_err(|_| anyhow::anyhow!("invalid key"))?;
        let tag = cipher
            .encrypt_in_place_detached(Nonce::from_slice(&iv), &aad, data.as_mut_slice())
            .map_err(|_| anyhow::anyhow!(INVALID))?;
        ensure!(data.len() <= MAX_IDENTITY_BYTES, INVALID);
        Ok(serde_json::to_vec_pretty(&Envelope {
            format: version.into(),
            username: self.identity.username.clone(),
            cipher: "AES-256-GCM".into(),
            kdf: self.kdf.clone(),
            iv_hex: hex::encode(iv),
            auth_tag_hex: hex::encode(tag),
            ciphertext_hex: hex::encode(&*data),
            updated_at: now(),
            recovery: self.recovery.clone(),
        })?)
    }
}
pub enum Action {
    Register(String),
    Login,
    Recover(Zeroizing<String>),
    Change(Zeroizing<String>),
    Delete,
    Import(PathBuf),
}
pub struct Auth {
    dir: PathBuf,
    pub session: Option<Session>,
    pub username: Option<String>,
    pub remember: bool,
    failures: u32,
    until: Instant,
}
fn remove(path: &Path) -> Result<()> {
    if path.try_exists()? {
        fs::remove_file(path)?;
    }
    Ok(())
}
impl Auth {
    fn recovery_path(&self) -> PathBuf {
        self.dir.join("recovery-key.dpapi")
    }
    pub fn enable_recovery(&mut self) -> Result<String> {
        let path = self.recovery_path();
        let profile = self.profile();
        let session = self.session.as_mut().context("locked")?;
        ensure!(
            session.recovery.is_none(),
            "Recovery key is already configured"
        );
        let key = crate::recovery::generate()?;
        let identity = Zeroizing::new(serde_json::to_vec(&session.identity)?);
        let wrapped = crate::recovery::seal(&key, crate::recovery::PROFILE_PURPOSE, &identity)?;
        crate::recovery::save_local(&path, &key)?;
        session.recovery = Some(wrapped);
        if let Err(error) = session
            .seal()
            .and_then(|profile_bytes| atomic(&profile, &profile_bytes))
        {
            session.recovery = None;
            return Err(error);
        }
        session.recovery_key = Some(key.clone());
        Ok(crate::recovery::encode(&key))
    }
    pub fn open(root: &Path) -> Result<Self> {
        Self::open_mode(root, true)
    }
    pub(crate) fn open_locked(root: &Path) -> Result<Self> {
        Self::open_mode(root, false)
    }
    fn open_mode(root: &Path, auto_unlock: bool) -> Result<Self> {
        crate::vault::secure_dir(&root.join("security"))?;
        let mut auth = Self {
            dir: root.join("security"),
            session: None,
            username: None,
            remember: true,
            failures: 0,
            until: Instant::now(),
        };
        if auth.profile().try_exists()? {
            let v = Envelope::read(&auth.profile())?;
            auth.username = Some(v.username.clone());
            if !auto_unlock {
                auth.remember = auth.has_remembered();
                return Ok(auth);
            }
            if auth.remembered().try_exists()? {
                let result = (|| -> Result<Session> {
                    let raw = crate::vault::bounded(&auth.remembered(), 16384)?;
                    let record =
                        crate::sealed::protect(&raw, REMEMBERED, false).context("Windows DPAPI")?;
                    ensure!(record.len() == 64 && v.format == V3, INVALID);
                    let mut key = Key::default();
                    key.copy_from_slice(&record[..32]);
                    let mut session = v.decrypt(key)?;
                    auth.attach_recovery_key(&mut session)?;
                    let dek = session.data_key().context(INVALID)?;
                    ensure!(crate::vault::equal(dek.as_ref(), &record[32..]), INVALID);
                    Ok(session)
                })();
                if let Ok(session) = result {
                    auth.session = Some(session);
                } else {
                    auth.forget()?;
                }
            } else if auth.token().try_exists()? {
                let resume = || -> Result<Session> {
                    let key = token_key(&auth.token(), v.format != V3)?;
                    let legacy = v.format != V3;
                    let session = v.decrypt(key)?;
                    ensure!(session.identity.data_key_hex.is_none(), "password required");
                    if legacy {
                        auth.save_token(&session)?;
                    }
                    Ok(session)
                };
                if let Ok(s) = resume() {
                    auth.session = Some(s)
                } else {
                    auth.forget()?;
                }
            } else {
                auth.remember = false
            }
        } else {
            auth.forget()?;
            auth.remember = true;
        }
        Ok(auth)
    }
    // Read-only scan. Unlike opening a session this never changes an invalid token.
    pub(crate) fn integrity_check(&self) -> Option<impl FnOnce() -> Result<()> + Send + use<>> {
        let key = self.session.as_ref()?.key.clone();
        let path = self.profile();
        let token = self.token();
        let remembered = self.remembered();
        let remember = self.remember;
        let keyed = self.session.as_ref()?.identity.data_key_hex.is_some();
        Some(move || {
            if remember && keyed {
                let raw = crate::vault::bounded(&remembered, 16384)?;
                let record =
                    crate::sealed::protect(&raw, REMEMBERED, false).context("Windows DPAPI")?;
                let profile = Envelope::read(&path)?.decrypt(key.clone())?;
                let dek = profile.data_key().context(INVALID)?;
                ensure!(
                    record.len() == 64
                        && crate::vault::equal(&record[..32], key.as_ref())
                        && crate::vault::equal(&record[32..], dek.as_ref()),
                    INVALID
                );
            } else if remember {
                ensure!(fs::metadata(&token)?.len() < 16384, INVALID);
                let decoded = token_key(&token, false)?;
                ensure!(crate::vault::equal(decoded.as_ref(), key.as_ref()), INVALID)
            } else {
                ensure!(!token.try_exists()? && !remembered.try_exists()?, INVALID);
                if keyed {
                    let profile = Envelope::read(&path)?.decrypt(key)?;
                    ensure!(profile.data_key().is_some(), INVALID);
                    return Ok(());
                }
                let probe = Zeroizing::new(random::<32>()?);
                ensure!(
                    crate::vault::equal(
                        &dpapi(&dpapi(probe.as_ref(), true)?, false)?,
                        probe.as_ref()
                    ),
                    INVALID
                );
            }
            Envelope::read(&path)?.decrypt(key)?;
            Ok(())
        })
    }
    pub(crate) fn modern(&self) -> bool {
        self.session
            .as_ref()
            .is_some_and(|s| s.kdf["algorithm"] == "Argon2id")
    }
    pub fn profile(&self) -> PathBuf {
        self.dir.join("profile.rastudio")
    }
    fn token(&self) -> PathBuf {
        self.dir.join("session.dpapi")
    }
    fn attach_recovery_key(&self, session: &mut Session) -> Result<()> {
        let Some(wrapped) = session.recovery.as_ref() else {
            return Ok(());
        };
        let path = self.recovery_path();
        if !path.try_exists()? {
            return Ok(());
        }
        let Ok(key) = crate::recovery::load_local(&path) else {
            return Ok(());
        };
        let expected = Zeroizing::new(serde_json::to_vec(&session.identity)?);
        let Ok(plain) = crate::recovery::open(&key, crate::recovery::PROFILE_PURPOSE, wrapped)
        else {
            return Ok(());
        };
        if !crate::vault::equal(&expected, &plain) {
            // Older versions saved profile edits without refreshing the recovery copy.
            let Ok(previous) = serde_json::from_slice::<Identity>(&plain) else {
                return Ok(());
            };
            let current = &session.identity;
            if !crate::vault::equal(
                previous.identity_key_hex.as_bytes(),
                current.identity_key_hex.as_bytes(),
            ) || !crate::vault::equal(
                previous
                    .data_key_hex
                    .as_deref()
                    .unwrap_or_default()
                    .as_bytes(),
                current
                    .data_key_hex
                    .as_deref()
                    .unwrap_or_default()
                    .as_bytes(),
            ) {
                return Ok(());
            }
            session.recovery_key = Some(key);
            session.refresh_recovery()?;
            return atomic(&self.profile(), &session.seal()?);
        }
        session.recovery_key = Some(key);
        Ok(())
    }
    fn save_token(&self, s: &Session) -> Result<()> {
        ensure!(
            s.identity.data_key_hex.is_none(),
            "יש להזין סיסמה בכל פתיחה של כספת מוגנת"
        );
        let token = Zeroizing::new(hex::encode(s.key.as_slice()));
        atomic(&self.token(), &dpapi(token.as_bytes(), true)?)
    }
    pub(crate) fn has_remembered(&self) -> bool {
        self.remembered().is_file() || self.token().is_file()
    }
    fn remembered(&self) -> PathBuf {
        self.dir.join("remembered-session.enc")
    }
    pub fn forget(&mut self) -> Result<()> {
        remove(&self.remembered())?;
        remove(&self.token())?;
        self.remember = false;
        Ok(())
    }
    pub fn remember_device(&mut self, enabled: bool) -> Result<()> {
        if !enabled {
            return self.forget();
        }
        let session = self.session.as_ref().context("locked")?;
        let dek = session.data_key().context(INVALID)?;
        // The profile identity is still encrypted with the KEK. Bind both keys to this
        // Windows user and verify both against the current profile on every resume.
        let mut record = Zeroizing::new([0_u8; 64]);
        record[..32].copy_from_slice(session.key.as_ref());
        record[32..].copy_from_slice(dek.as_ref());
        remove(&self.token())?;
        atomic(
            &self.remembered(),
            &crate::sealed::protect(record.as_ref(), REMEMBERED, true).context("Windows DPAPI")?,
        )?;
        self.remember = true;
        Ok(())
    }
    pub fn lock(&mut self) -> Result<()> {
        self.session = None;
        self.remember = false;
        self.forget()
    }
    pub(crate) fn archive_key(profile: &Path, password: &str) -> Result<Key> {
        Envelope::read(profile)?
            .unlock(password)?
            .data_key()
            .context("password vault required")
    }
    pub(crate) fn protect_workspace(&mut self, password: &str) -> Result<()> {
        let path = self.profile();
        let mut session = self
            .session
            .take()
            .context("password authentication required")?;
        if session.identity.data_key_hex.is_none() {
            // Rotate the KEK before storing the DEK so a saved legacy session cannot unwrap it.
            (session.key, session.kdf) = fresh_key(password)?;
            session.identity.data_key_hex =
                Some(hex::encode(Zeroizing::new(random::<32>()?).as_slice()));
            session.refresh_recovery()?;
            remove(&self.token())?;
            atomic(&path, &session.seal()?)?;
        }
        self.remember = false;
        self.session = Some(session);
        Ok(())
    }
    #[cfg(test)]
    pub fn remember(&mut self, enabled: bool) -> Result<()> {
        if enabled {
            self.save_token(self.session.as_ref().context("locked")?)?;
        } else {
            remove(&self.token())?;
        }
        self.remember = enabled;
        Ok(())
    }
    pub fn edit(&mut self, name: &str, image: Option<(bool, Option<String>)>) -> Result<()> {
        let name = user(name)?;
        let mut s = Envelope::read(&self.profile())?
            .decrypt(self.session.as_ref().context("locked")?.key.clone())?;
        self.attach_recovery_key(&mut s)?;
        s.identity.username = name.clone();
        if let Some((banner, data)) = image {
            if banner {
                s.identity.banner_data_url = data
            } else {
                s.identity.avatar_data_url = data
            }
        }
        s.refresh_recovery()?;
        atomic(&self.profile(), &s.seal()?)?;
        self.username = Some(name);
        self.session = Some(s);
        Ok(())
    }
    pub fn run(&mut self, action: Action, password: &str) -> Result<()> {
        ensure!(
            !password.is_empty() && password.encode_utf16().count() <= 1024,
            "יש להזין סיסמה"
        );
        let path = self.profile();
        let mut write = false;
        let mut s = match action {
            Action::Register(name) => {
                ensure!(!path.try_exists()?, "כבר קיים פרופיל");
                let username = user(&name)?;
                let (key, kdf) = fresh(password)?;
                write = true;
                Session {
                    key,
                    kdf,
                    needs_canonical_reseal: false,
                    identity: Identity {
                        username,
                        created_at: now(),
                        identity_key_hex: hex::encode(Zeroizing::new(random::<32>()?).as_slice()),
                        data_key_hex: None,
                        avatar_data_url: None,
                        banner_data_url: None,
                    },
                    recovery: None,
                    recovery_key: None,
                }
            }
            Action::Login => {
                let wait = self.until.saturating_duration_since(Instant::now());
                if !wait.is_zero() {
                    return Err(crate::locale::RetryLogin(wait.as_secs() + 1).into());
                }
                match Envelope::read(&path)?.unlock(password) {
                    Ok(mut s) => {
                        self.attach_recovery_key(&mut s)?;
                        if s.kdf["algorithm"] != "Argon2id" {
                            (s.key, s.kdf) = fresh_key(password)?;
                            write = true;
                        } else if s.needs_canonical_reseal {
                            write = true;
                        }
                        s
                    }
                    Err(_) => {
                        self.failures += 1;
                        if self.failures >= 2 {
                            let secs = (1u64 << (self.failures - 2).min(5)).min(30);
                            self.until = Instant::now() + Duration::from_secs(secs);
                            return Err(crate::locale::RetryLogin(secs).into());
                        }
                        bail!(INVALID)
                    }
                }
            }
            Action::Recover(value) => {
                let recovery_key = crate::recovery::decode(&value)?;
                let envelope = Envelope::read(&path)?;
                let wrapped = envelope
                    .recovery
                    .as_ref()
                    .context("No recovery key is configured")?;
                let plain = crate::recovery::open(
                    &recovery_key,
                    crate::recovery::PROFILE_PURPOSE,
                    wrapped,
                )?;
                let identity: Identity = serde_json::from_slice(&plain)?;
                ensure!(identity.username == envelope.username, INVALID);
                let (key, kdf) = fresh(password)?;
                crate::recovery::save_local(&self.recovery_path(), &recovery_key)?;
                write = true;
                Session {
                    key,
                    kdf,
                    needs_canonical_reseal: false,
                    identity,
                    recovery: Some(wrapped.clone()),
                    recovery_key: Some(recovery_key),
                }
            }
            Action::Change(new) => {
                ensure!(self.session.is_some(), "locked");
                let mut old = Envelope::read(&path)?.unlock(password)?;
                self.attach_recovery_key(&mut old)?;
                let (key, kdf) = fresh(&new)?;
                write = true;
                Session {
                    key,
                    kdf,
                    needs_canonical_reseal: false,
                    identity: old.identity,
                    recovery: old.recovery,
                    recovery_key: old.recovery_key,
                }
            }
            Action::Delete => {
                ensure!(self.session.is_some(), "locked");
                Envelope::read(&path)?.unlock(password)?;
                self.forget()?;
                crate::storage::archive_workspace(
                    self.dir.parent().context("workspace directory")?,
                    now(),
                )?;
                remove(&self.recovery_path())?;
                self.session = None;
                self.username = None;
                self.failures = 0;
                self.until = Instant::now();
                return Ok(());
            }
            Action::Import(src) => {
                let v = Envelope::read(&src)?;
                let mut s = v.unlock(password)?;
                if path.try_exists()?
                    && self
                        .dir
                        .parent()
                        .is_some_and(|dir| crate::storage::password_protected(dir).unwrap_or(true))
                {
                    ensure!(
                        s.data_key()
                            .is_some_and(|key| self.dir.parent().is_some_and(|dir| {
                                crate::vault::read_with(
                                    &dir.join("localStorage.json"),
                                    crate::vault::WORK,
                                    false,
                                    Some(&key),
                                )
                                .is_ok()
                            })),
                        "הפרופיל אינו יכול לפתוח את סביבת העבודה הקיימת"
                    );
                }
                if s.kdf["algorithm"] != "Argon2id" {
                    (s.key, s.kdf) = fresh_key(password)?;
                }
                let bytes = s.seal()?;
                if path.try_exists()? {
                    atomic(
                        &self.dir.join(format!("profile.rastudio.backup-{}", now())),
                        &fs::read(&path)?,
                    )?;
                }
                self.lock()?;
                remove(&self.recovery_path())?;
                atomic(&path, &bytes)?;
                self.username = Some(s.identity.username.clone());
                self.failures = 0;
                self.until = Instant::now();
                return Ok(());
            }
        };
        if write {
            if s.data_key().is_some() {
                self.forget()?;
            }
            s.needs_canonical_reseal = false;
            atomic(&path, &s.seal()?)?;
        }
        self.username = Some(s.identity.username.clone());
        self.failures = 0;
        self.until = Instant::now();
        if self.remember && s.identity.data_key_hex.is_none() {
            self.save_token(&s)?
        } else {
            remove(&self.token())?;
            self.remember = false;
        }
        self.session = Some(s);
        Ok(())
    }
}

#[cfg(test)]
mod password_vault_tests {
    use super::*;

    #[test]
    fn legacy_v3_aad_changes_with_kdf_json_key_order() -> Result<()> {
        let username = "Fixture";
        let first: Value = serde_json::from_str(
            r#"{"algorithm":"Argon2id","version":19,"memoryKiB":65536,"iterations":3,"parallelism":1,"saltHex":"0101010101010101010101010101010101010101010101010101010101010101"}"#,
        )?;
        let reordered: Value = serde_json::from_str(
            r#"{"saltHex":"0101010101010101010101010101010101010101010101010101010101010101","parallelism":1,"iterations":3,"memoryKiB":65536,"version":19,"algorithm":"Argon2id"}"#,
        )?;
        assert_eq!(first, reordered);
        assert_ne!(
            format!("{V3}:{username}:{first}"),
            format!("{V3}:{username}:{reordered}")
        );
        Ok(())
    }

    #[test]
    fn edited_profile_preserves_password_login_and_recovery() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut auth = Auth::open(dir.path())?;
        let password = "fixture-profile-password";
        auth.run(Action::Register("Initial".into()), password)?;
        auth.protect_workspace(password)?;
        let code = Zeroizing::new(auth.enable_recovery()?);
        use base64::{Engine as _, engine::general_purpose::STANDARD};
        let avatar = format!(
            "data:image/png;base64,{}",
            STANDARD.encode(vec![1; 2_621_440])
        );
        let banner = format!(
            "data:image/png;base64,{}",
            STANDARD.encode(vec![2; 2_621_440])
        );
        auth.edit("Renamed", Some((false, Some(avatar.clone()))))?;
        auth.edit("Renamed", Some((true, Some(banner.clone()))))?;
        assert!(fs::metadata(auth.profile())?.len() > 22 * 1024 * 1024);
        auth.lock()?;
        auth.run(Action::Login, password)?;
        let session = auth.session.as_ref().context("password session")?;
        assert_eq!(session.identity.username, "Renamed");
        assert!(session.recovery_key().is_some());
        auth.lock()?;
        fs::remove_file(auth.recovery_path())?;
        auth.run(Action::Recover(code), "fixture-recovered-password")?;
        let session = auth.session.as_ref().context("recovered session")?;
        assert_eq!(session.identity.username, "Renamed");
        assert!(session.identity.avatar_data_url.as_ref() == Some(&avatar));
        assert!(session.identity.banner_data_url.as_ref() == Some(&banner));
        Ok(())
    }

    #[test]
    fn imported_recovery_profile_can_be_edited_and_reprovisioned() -> Result<()> {
        let source = tempfile::tempdir()?;
        let destination = tempfile::tempdir()?;
        let password = "fixture-import-password";
        let mut auth = Auth::open(source.path())?;
        auth.run(Action::Register("Original".into()), password)?;
        auth.protect_workspace(password)?;
        let _original = Zeroizing::new(auth.enable_recovery()?);

        let mut imported = Auth::open(destination.path())?;
        imported.run(Action::Import(auth.profile()), password)?;
        assert!(!imported.recovery_path().exists());
        imported.run(Action::Login, password)?;
        let session = imported.session.as_ref().context("imported session")?;
        assert!(session.recovery_enabled() && session.recovery_key().is_none());

        let avatar = "data:image/png;base64,dGVzdA==".to_owned();
        imported.edit("Renamed", Some((false, Some(avatar.clone()))))?;
        assert!(
            !imported
                .session
                .as_ref()
                .context("edited session")?
                .recovery_enabled()
        );
        let code = Zeroizing::new(imported.enable_recovery()?);
        imported.lock()?;
        imported.run(Action::Recover(code), "fixture-new-import-password")?;
        let recovered = imported.session.as_ref().context("recovered session")?;
        assert_eq!(recovered.identity.username, "Renamed");
        assert_eq!(recovered.identity.avatar_data_url.as_ref(), Some(&avatar));
        Ok(())
    }

    #[test]
    fn recovery_key_restores_profile_with_a_new_password_without_dpapi() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let security = directory.path().join("security");
        std::fs::create_dir_all(&security)?;
        let recovery_key = crate::recovery::RecoveryKey::new([0x42; 32]);
        let identity = Identity {
            username: "Portable".into(),
            identity_key_hex: hex::encode([0x31; 32]),
            data_key_hex: Some(hex::encode([0x73; 32])),
            created_at: now(),
            avatar_data_url: None,
            banner_data_url: None,
        };
        let identity_bytes = Zeroizing::new(serde_json::to_vec(&identity)?);
        let recovery = crate::recovery::seal(
            &recovery_key,
            crate::recovery::PROFILE_PURPOSE,
            &identity_bytes,
        )?;
        let (key, kdf) = fresh_key("Initial portable password")?;
        let original = Session {
            identity,
            key,
            kdf,
            needs_canonical_reseal: false,
            recovery: Some(recovery),
            recovery_key: None,
        };
        atomic(&security.join("profile.rastudio"), &original.seal()?)?;
        let code = crate::recovery::encode(&recovery_key);
        let mut auth = Auth::open(directory.path())?;
        auth.run(
            Action::Recover(Zeroizing::new(code)),
            "Replacement profile password",
        )?;
        let restored = Envelope::read(&security.join("profile.rastudio"))?
            .unlock("Replacement profile password")?;
        assert_eq!(restored.identity.username, "Portable");
        assert_eq!(
            restored.identity.data_key_hex.as_deref(),
            Some(hex::encode([0x73; 32]).as_str())
        );
        assert!(restored.recovery.is_some());
        Ok(())
    }

    fn reorder_kdf(profile: &mut Value) -> Result<()> {
        let kdf = profile["kdf"].clone();
        let mut reordered = serde_json::Map::new();
        for name in [
            "saltHex",
            "parallelism",
            "iterations",
            "memoryKiB",
            "version",
            "algorithm",
        ] {
            reordered.insert(name.to_owned(), kdf.get(name).context("KDF field")?.clone());
        }
        profile["kdf"] = Value::Object(reordered);
        Ok(())
    }

    fn legacy_v3_profile(session: &Session) -> Result<Vec<u8>> {
        let iv = random::<12>()?;
        let mut data = Zeroizing::new(serde_json::to_vec(&session.identity)?);
        let aad = format!("{V3}:{}:{}", session.identity.username, session.kdf);
        let cipher = Aes256Gcm::new_from_slice(session.key.as_ref())
            .map_err(|_| anyhow::anyhow!("invalid key"))?;
        let tag = cipher
            .encrypt_in_place_detached(Nonce::from_slice(&iv), aad.as_bytes(), data.as_mut_slice())
            .map_err(|_| anyhow::anyhow!(INVALID))?;
        Ok(serde_json::to_vec(&Envelope {
            format: V3.into(),
            username: session.identity.username.clone(),
            kdf: session.kdf.clone(),
            cipher: "AES-256-GCM".into(),
            iv_hex: hex::encode(iv),
            auth_tag_hex: hex::encode(tag),
            ciphertext_hex: hex::encode(&*data),
            updated_at: now(),
            recovery: None,
        })?)
    }

    #[test]
    fn canonical_v3_profiles_ignore_kdf_json_key_order() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let mut auth = Auth::open(tmp.path())?;
        let password = "fixture-canonical-password";
        auth.run(Action::Register("Fixture".into()), password)?;
        let mut envelope: Value = serde_json::from_slice(&fs::read(auth.profile())?)?;
        reorder_kdf(&mut envelope)?;
        atomic(&auth.profile(), &serde_json::to_vec(&envelope)?)?;
        auth.lock()?;
        auth.run(Action::Login, password)?;
        assert_eq!(
            auth.session.as_ref().context("session")?.identity.username,
            "Fixture"
        );
        Ok(())
    }

    #[test]
    fn legacy_v3_profiles_migrate_to_canonical_aad() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let mut auth = Auth::open(tmp.path())?;
        let password = "fixture-legacy-password";
        auth.run(Action::Register("Fixture".into()), password)?;
        let bytes = legacy_v3_profile(auth.session.as_ref().context("session")?)?;
        let mut envelope: Value = serde_json::from_slice(&bytes)?;
        reorder_kdf(&mut envelope)?;
        atomic(&auth.profile(), &serde_json::to_vec(&envelope)?)?;
        auth.lock()?;

        auth.run(Action::Login, password)?;
        assert_eq!(
            auth.session.as_ref().context("session")?.identity.username,
            "Fixture"
        );
        let mut migrated: Value = serde_json::from_slice(&fs::read(auth.profile())?)?;
        reorder_kdf(&mut migrated)?;
        atomic(&auth.profile(), &serde_json::to_vec(&migrated)?)?;
        auth.lock()?;
        auth.run(Action::Login, password)?;
        assert_eq!(
            auth.session.as_ref().context("session")?.identity.username,
            "Fixture"
        );
        Ok(())
    }

    #[test]
    fn workspace_key_survives_password_change_and_is_unavailable_while_locked() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let mut auth = Auth::open(tmp.path())?;
        auth.run(Action::Register("Test".into()), "fixture-old-password")?;
        let legacy_key = auth.session.as_ref().context("session")?.key.clone();
        auth.protect_workspace("fixture-old-password")?;
        assert!(
            Envelope::read(&auth.profile())?
                .decrypt(legacy_key)
                .is_err()
        );
        let key = auth
            .session
            .as_ref()
            .and_then(Session::data_key)
            .context("DEK")?;
        let encrypted = crate::sealed::seal_keyed(&key, b"test", b"vault").context("seal")?;
        let mut store = crate::storage::Store::open(tmp.path().into(), None)?;
        store.put(crate::storage::LANGUAGE, "en")?;
        store.enable_password(key.clone())?;
        assert!(crate::storage::password_protected(tmp.path())?);
        store.park();
        let file = tmp.path().join("localStorage.json");
        assert!(crate::vault::read(&file, crate::vault::WORK, false).is_err());
        auth.run(
            Action::Change(Zeroizing::new("fixture-new-password".into())),
            "fixture-old-password",
        )?;
        auth.lock()?;
        assert!(Auth::open(tmp.path())?.session.is_none());
        assert!(crate::sealed::open(b"test", &encrypted).is_none());
        auth.run(Action::Login, "fixture-new-password")?;
        let key = auth
            .session
            .as_ref()
            .and_then(Session::data_key)
            .context("DEK")?;
        let mut reopened = crate::storage::Store::open(tmp.path().into(), None)?;
        reopened.enable_password(key.clone())?;
        assert_eq!(reopened.get(crate::storage::LANGUAGE, ""), "en");
        assert_eq!(
            &**crate::sealed::open_keyed(&key, b"test", &encrypted).context("open")?,
            b"vault"
        );
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn v3_remembered_workspace_is_encrypted_and_revoked_on_lock() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut auth = Auth::open(tmp.path())?;
    let password = "fixture-password-remember";
    auth.run(Action::Register("Fixture".into()), password)?;
    auth.protect_workspace(password)?;
    auth.remember_device(true)?;
    let path = auth.remembered();
    let raw = fs::read(&path)?;
    let key = auth
        .session
        .as_ref()
        .and_then(Session::data_key)
        .context("missing key")?;
    assert!(!raw.windows(32).any(|part| part == key.as_ref()));
    assert!(
        !raw.windows(password.len())
            .any(|part| part == password.as_bytes())
    );
    let mut restored = Auth::open(tmp.path())?;
    assert!(restored.remember);
    assert_eq!(
        restored
            .session
            .as_ref()
            .and_then(Session::data_key)
            .as_deref(),
        Some(&*key)
    );
    restored.integrity_check().context("integrity check")?()?;
    restored.lock()?;
    assert!(!path.exists());
    assert!(restored.session.is_none());
    assert!(Auth::open(tmp.path())?.session.is_none());
    restored.run(Action::Login, password)?;
    restored.remember_device(true)?;
    restored.forget()?;
    assert!(restored.session.is_some());
    assert!(!path.exists());
    assert!(Auth::open(tmp.path())?.session.is_none());
    restored.remember_device(true)?;
    atomic(&path, b"invalid record")?;
    assert!(Auth::open(tmp.path())?.session.is_none());
    assert!(!path.exists());
    Ok(())
}

#[cfg(test)]
#[test]
fn delete_rotates_protected_workspace_for_recreated_profile() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let folder = tmp.path();
    let mut store = crate::storage::Store::open(folder.to_owned(), None)?;
    let mut auth = Auth::open(folder)?;
    let first = "test-original-password";
    auth.run(Action::Register("Original".into()), first)?;
    auth.protect_workspace(first)?;
    let old = auth
        .session
        .as_ref()
        .and_then(Session::data_key)
        .context("old key")?;
    store.enable_password(old.clone())?;
    store.put(crate::storage::THEME, "light")?;
    atomic(&folder.join("security/peer-pins.enc"), b"fixture pins")?;
    atomic(&crate::storage::outbox_path(folder), b"fixture outbox")?;
    store.park();
    auth.run(Action::Delete, first)?;
    let archives = folder.join("archived-profiles");
    let archive = fs::read_dir(archives)?
        .next()
        .context("archive missing")??
        .path();
    assert_eq!(
        fs::read(archive.join("security/peer-pins.enc"))?,
        b"fixture pins"
    );
    assert!(archive.join("security/profile.rastudio").exists());
    assert!(!folder.join("security/peer-pins.enc").exists());
    assert!(!crate::storage::outbox_path(folder).exists());
    let prior = crate::vault::read_with(
        &archive.join("localStorage.json"),
        crate::vault::WORK,
        false,
        Some(&old),
    )?;
    assert!(std::str::from_utf8(&prior)?.contains("light"));
    let second = "test-replacement-password";
    auth.run(Action::Register("Replacement".into()), second)?;
    auth.protect_workspace(second)?;
    for cycle in 0..2 {
        let key = auth
            .session
            .as_ref()
            .and_then(Session::data_key)
            .context("new key")?;
        assert_ne!(&*old, &*key);
        let mut new_store = crate::storage::Store::open(folder.to_owned(), None)?;
        new_store.enable_password(key)?;
        if cycle == 0 {
            assert_eq!(new_store.get(crate::storage::THEME, ""), "");
            new_store.put(crate::storage::THEME, "dark")?;
        } else {
            assert_eq!(new_store.get(crate::storage::THEME, ""), "dark");
        }
        auth.lock()?;
        auth.run(Action::Login, second)?;
    }
    Ok(())
}
