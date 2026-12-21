use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

pub const LANGUAGE: &str = "ra_studio_language";
pub const THEME: &str = "ra_studio_theme_mode_v3";
pub const BOARD: &str = "ra_studio_board_cards_v2";
pub const VAULT: &str = "ra_studio_code_vault_v1";
pub const TIMELINE: &str = "ra_studio_snapshot_timeline_v1";
pub const TOUR: &str = "ra_studio_onboarding_done_v2";
pub const FLOAT: &str = "ra_studio_show_floating_call_bar_v1";
pub const NOTIFY: &str = "ra_studio_notif_settings_v1";
pub const AUTO_LOCK: &str = "ra_studio_auto_lock_minutes";
pub const KEYS: [&str; 9] = [
    LANGUAGE, THEME, BOARD, VAULT, TIMELINE, TOUR, FLOAT, NOTIFY, AUTO_LOCK,
];
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "snake_case")]
pub enum Column {
    #[default]
    Todo,
    InProgress,
    Done,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Note,
    Code,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "lowercase")]
pub enum SnippetKind {
    Code,
    Command,
    Template,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub id: String,
    pub column: Column,
    pub kind: Kind,
    pub title: String,
    pub body: String,
    pub language: Option<String>,
    pub tag: Option<String>,
    pub author: String,
    pub updated_at: i64,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Snippet {
    pub id: String,
    pub title: String,
    pub kind: SnippetKind,
    pub language: String,
    pub content: String,
    pub author: String,
    pub updated_at: i64,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub id: String,
    pub file_name: String,
    pub file_path: Option<String>,
    pub size_bytes: Option<u64>,
    pub author: String,
    pub note: String,
    pub timestamp: i64,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct Notifications {
    pub position: String,
    pub sound_preset: String,
    pub volume: u8,
    pub accent_color: String,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}
impl Default for Notifications {
    fn default() -> Self {
        Self {
            position: "bottom-right".into(),
            sound_preset: "mixkit".into(),
            volume: 80,
            accent_color: "cyan".into(),
            extra: Map::new(),
        }
    }
}
pub fn atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().context("missing parent")?;
    fs::create_dir_all(parent)?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    crate::vault::private(file.path())?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}
pub(crate) fn append(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().context("missing parent")?;
    fs::create_dir_all(parent)?;
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    crate::vault::private(path)?;
    let original_length = file.metadata()?.len();
    if let Err(error) = file.write_all(bytes) {
        file.set_len(original_length)?;
        return Err(error.into());
    }
    file.sync_all()?;
    Ok(())
}
fn decode(bytes: &[u8]) -> Option<String> {
    match bytes.split_first()? {
        (1, b) => Some(b.iter().map(|&x| char::from(x)).collect()),
        (0, b) if b.len() % 2 == 0 => String::from_utf16(
            &b.as_chunks::<2>()
                .0
                .iter()
                .map(|s| u16::from_le_bytes([s[0], s[1]]))
                .collect::<Vec<_>>(),
        )
        .ok(),
        _ => None,
    }
}
// Chromium stores each value as a tagged Latin-1 or little-endian UTF-16 string.
// Open a private snapshot. Recovery/compaction must never touch Electron's live DB.
fn legacy(dir: &Path) -> Result<Map<String, Value>> {
    let mut map = Map::new();
    let db = dir.join("Local Storage/leveldb");
    if !db.join("CURRENT").is_file() {
        return Ok(map);
    }
    let tmp = tempfile::tempdir()?;
    for entry in fs::read_dir(&db)? {
        let e = entry?;
        let name = e.file_name();
        let n = name.to_string_lossy();
        if n == "CURRENT"
            || n.starts_with("MANIFEST-")
            || n.ends_with(".log")
            || n.ends_with(".ldb")
            || n.ends_with(".sst")
        {
            fs::copy(e.path(), tmp.path().join(name))?;
        }
    }
    let mut copy = rusty_leveldb::DB::open(
        tmp.path(),
        rusty_leveldb::Options {
            create_if_missing: false,
            ..Default::default()
        },
    )
    .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    for key in KEYS {
        for origin in ["file://", "http://localhost:5173", "http://127.0.0.1:5173"] {
            let encoded = format!("_{origin}\0\x01{key}");
            if let Some(s) = copy.get(encoded.as_bytes()).and_then(|v| decode(&v)) {
                map.insert(key.into(), Value::String(s));
                break;
            }
        }
    }
    Ok(map)
}
type Preferences = Map<String, Value>;
struct Writer {
    send: async_channel::Sender<Preferences>,
    task: Option<std::thread::JoinHandle<()>>,
}
impl Drop for Writer {
    fn drop(&mut self) {
        self.send.close();
        if let Some(task) = self.task.take() {
            let _ = task.join();
        }
    }
}
const OUTBOX: &str = ".ra-studio-sync-outbox-v2.json";

pub(crate) fn outbox_path(dir: &Path) -> PathBuf {
    let standard =
        std::env::var_os("APPDATA").map(|base| PathBuf::from(base).join("RA-Studio-Rust"));
    if standard.as_deref() == Some(dir)
        && std::env::var_os("RA_STUDIO_DATA_DIR").is_none()
        && let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))
    {
        return PathBuf::from(home).join(OUTBOX);
    }
    dir.join(OUTBOX)
}

fn move_workspace_entry(
    from: &Path,
    to: &Path,
    rename: impl FnOnce(&Path, &Path) -> std::io::Result<()>,
) -> Result<()> {
    use std::os::windows::fs::MetadataExt;
    let metadata = fs::symlink_metadata(from)?;
    ensure!(
        metadata.file_attributes() & 0x400 == 0,
        "Invalid workspace entry"
    );
    match rename(from, to) {
        Ok(()) => Ok(()),
        Err(error)
            if metadata.is_file()
                && (error.kind() == std::io::ErrorKind::CrossesDevices
                    || error.raw_os_error() == Some(17)) =>
        {
            verified_copy_move(from, to)
        }
        Err(error) => Err(error.into()),
    }
}

fn verified_copy_move(from: &Path, to: &Path) -> Result<()> {
    use sha2::{Digest, Sha256};
    use std::{
        io::{self, Seek},
        os::windows::fs::OpenOptionsExt,
    };
    use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;

    let mut source = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(from)?;
    let mut expected = Sha256::new();
    let length = io::copy(&mut source, &mut expected)?;
    source.rewind()?;

    let mut staged =
        tempfile::NamedTempFile::new_in(to.parent().context("Missing archive directory")?)?;
    crate::vault::private(staged.path())?;
    let copied = io::copy(&mut source, staged.as_file_mut())?;
    staged.as_file().sync_all()?;
    staged.as_file_mut().rewind()?;
    let mut actual = Sha256::new();
    let verified = io::copy(staged.as_file_mut(), &mut actual)?;
    ensure!(
        copied == length && verified == length && expected.finalize() == actual.finalize(),
        "Workspace copy verification failed"
    );

    // Keep the source until the verified copy is published without overwriting.
    drop(staged.persist_noclobber(to)?);
    drop(source);
    if let Err(error) = fs::remove_file(from) {
        if let Err(cleanup) = fs::remove_file(to) {
            anyhow::bail!(
                "Could not remove source: {error}; verified copy retained at {}: {cleanup}",
                to.display()
            );
        }
        return Err(error.into());
    }
    Ok(())
}

pub(crate) fn archive_workspace(dir: &Path, timestamp: u64) -> Result<()> {
    let parent = dir.join("archived-profiles");
    crate::vault::secure_dir(&parent)?;
    let fresh = tempfile::tempdir_in(dir)?;
    Store::open(fresh.path().to_owned(), None)?;
    let archive = parent.join(format!("deleted-{timestamp}-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&archive)?;
    crate::vault::private(&archive)?;
    let mut moves = Vec::new();
    let mut transfer = |from: PathBuf, to: PathBuf| -> Result<()> {
        match move_workspace_entry(&from, &to, |from, to| fs::rename(from, to)) {
            Ok(()) => moves.push((from, to)),
            Err(error)
                if error
                    .downcast_ref::<std::io::Error>()
                    .is_some_and(|error| error.kind() == std::io::ErrorKind::NotFound)
                    && !from.try_exists()? => {}
            Err(error) => return Err(error),
        }
        Ok(())
    };
    let result = (|| -> Result<()> {
        for name in ["security", "localStorage.json"] {
            transfer(dir.join(name), archive.join(name))?;
        }
        transfer(outbox_path(dir), archive.join(OUTBOX))?;
        for name in ["security", "localStorage.json"] {
            transfer(fresh.path().join(name), dir.join(name))?;
        }
        Ok(())
    })();
    if let Err(error) = result {
        for (from, to) in moves.into_iter().rev() {
            if let Err(rollback) = move_workspace_entry(&to, &from, |from, to| fs::rename(from, to))
            {
                let staging = fresh.keep();
                anyhow::bail!(
                    "{error:#}; rollback failed: {rollback}; archive: {}; staging: {}",
                    archive.display(),
                    staging.display()
                );
            }
        }
        let _ = fs::remove_dir(&archive);
        return Err(error);
    }
    Ok(())
}

pub fn password_protected(dir: &Path) -> Result<bool> {
    use std::io::Read;
    let mut file = match fs::File::open(dir.join("localStorage.json")) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e.into()),
    };
    let mut header = [0; 8];
    Ok(file.read(&mut header)? == 8 && &header == crate::sealed::KEYED)
}
pub struct Store {
    pub(crate) data_key: Option<crate::sealed::DataKey>,
    parked: bool,
    writer: Option<Writer>,
    pub dir: PathBuf,
    pub prefs: Map<String, Value>,
    pub cards: Vec<Card>,
    pub snippets: Vec<Snippet>,
    pub snapshots: Vec<Snapshot>,
    pub notice: Notifications,
    pub warning: Option<String>,
}
fn parse<T: serde::de::DeserializeOwned + Default>(p: &Map<String, Value>, k: &str) -> T {
    p.get(k)
        .and_then(|v| match v {
            Value::String(s) => serde_json::from_str(s).ok(),
            v => serde_json::from_value(v.clone()).ok(),
        })
        .unwrap_or_default()
}
impl Store {
    pub fn load() -> Result<Self> {
        let base = PathBuf::from(std::env::var_os("APPDATA").context("APPDATA")?);
        if let Some(dir) = std::env::var_os("RA_STUDIO_DATA_DIR") {
            return Self::open(dir.into(), None);
        }
        Self::open(
            base.join("RA-Studio-Rust"),
            Some(&base.join("ra-studio-ui")),
        )
    }
    pub fn open(dir: PathBuf, source: Option<&Path>) -> Result<Self> {
        crate::vault::secure_dir(&dir.join("security"))?;
        let path = dir.join("localStorage.json");
        let marker = dir.join("security/workspace-v1.required");
        let mut warning = None;
        let protected = password_protected(&dir)?;
        let prefs = if protected {
            Map::new()
        } else if path.try_exists()? {
            serde_json::from_slice(&crate::vault::read(
                &path,
                crate::vault::WORK,
                !marker.try_exists()?,
            )?)?
        } else {
            ensure!(!marker.try_exists()?, "encrypted workspace missing");
            let mut data = Map::new();
            if let Some(src) = source {
                let profile = src.join("security/profile.rastudio");
                let target = dir.join("security/profile.rastudio");
                if profile.try_exists()? && !target.try_exists()? {
                    atomic(
                        &target,
                        &crate::vault::bounded(&profile, crate::auth::MAX_PROFILE_BYTES)?,
                    )?;
                }
                match legacy(src) {
                    Ok(p) => data = p,
                    Err(_) => {
                        warning =
                            Some("ייבוא ההעדפות לא הושלם. סגור את הגרסה הישנה והפעל מחדש.".into())
                    }
                }
            }
            if warning.is_none() {
                crate::vault::save(&path, crate::vault::WORK, serde_json::to_vec(&data)?)?;
            }
            data
        };
        if warning.is_none() && !marker.try_exists()? {
            atomic(&marker, b"1")?;
        }
        Ok(Self {
            data_key: None,
            parked: protected,
            writer: None,
            dir,
            cards: parse(&prefs, BOARD),
            snippets: parse(&prefs, VAULT),
            snapshots: parse(&prefs, TIMELINE),
            notice: parse(&prefs, NOTIFY),
            prefs,
            warning,
        })
    }
    fn drain_writer(&mut self) {
        // Writer::drop closes its queue and joins after consuming its last snapshot.
        drop(self.writer.take());
    }
    pub fn park(&mut self) {
        self.drain_writer();
        self.data_key = None;
        use zeroize::Zeroize;
        for card in &mut self.cards {
            card.body.zeroize();
            card.title.zeroize();
        }
        for item in &mut self.snippets {
            item.content.zeroize();
            item.title.zeroize();
        }
        for item in &mut self.snapshots {
            item.note.zeroize();
        }
        self.cards = vec![];
        self.snippets = vec![];
        self.snapshots = vec![];
        for key in [BOARD, VAULT, TIMELINE] {
            if let Some(Value::String(mut raw)) = self.prefs.remove(key) {
                raw.zeroize();
            }
        }
        self.parked = true;
    }
    pub fn resume(&mut self) -> Result<()> {
        if self.parked {
            self.drain_writer();
            let path = self.dir.join("localStorage.json");
            if path.try_exists()? {
                let mut full: Preferences = serde_json::from_slice(&crate::vault::read_with(
                    &path,
                    crate::vault::WORK,
                    false,
                    self.data_key.as_ref(),
                )?)?;
                for key in KEYS {
                    if let Some(v) = full.remove(key) {
                        self.prefs.insert(key.into(), v);
                    }
                }
                self.cards = parse(&self.prefs, BOARD);
                self.snippets = parse(&self.prefs, VAULT);
                self.snapshots = parse(&self.prefs, TIMELINE);
                self.notice = parse(&self.prefs, NOTIFY);
            }
            self.parked = false;
            self.persist()?;
        }
        Ok(())
    }
    pub fn enable_password(&mut self, key: crate::sealed::DataKey) -> Result<()> {
        self.drain_writer();
        self.data_key = Some(key);
        self.parked = true;
        self.resume()
    }
    pub fn get<'a>(&'a self, key: &str, default: &'a str) -> &'a str {
        self.prefs
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or(default)
    }

    // One writer per store. Every queued value is a complete snapshot.
    pub fn background(&mut self) -> Result<async_channel::Receiver<String>> {
        ensure!(self.writer.is_none(), "writer already running");
        let path = self.dir.join("localStorage.json");
        let key = self.data_key.clone();
        let (send, rx) = async_channel::bounded::<Preferences>(1);
        let (errors, events) = async_channel::bounded(4);
        let task = std::thread::Builder::new()
            .name("studio-storage".into())
            .spawn(move || {
                while let Ok(prefs) = rx.recv_blocking() {
                    let result = serde_json::to_vec_pretty(&prefs)
                        .map_err(anyhow::Error::from)
                        .and_then(|data| {
                            crate::vault::save_with(&path, crate::vault::WORK, data, key.as_ref())
                        });
                    if let Err(e) = result {
                        let _ = errors.try_send(format!("שמירה נכשלה · {e}"));
                    }
                }
            })?;
        self.writer = Some(Writer {
            send,
            task: Some(task),
        });
        Ok(events)
    }
    fn persist(&self) -> Result<()> {
        if self.parked {
            return Ok(());
        }
        if let Some(w) = &self.writer {
            w.send
                .force_send(self.prefs.clone())
                .map_err(|_| anyhow::anyhow!("storage stopped"))?;
            Ok(())
        } else {
            crate::vault::save_with(
                &self.dir.join("localStorage.json"),
                crate::vault::WORK,
                serde_json::to_vec(&self.prefs)?,
                self.data_key.as_ref(),
            )
        }
    }
    pub fn put(&mut self, key: &str, s: &str) -> Result<()> {
        ensure!(self.warning.is_none(), "migration pending");
        let old = self
            .prefs
            .insert(key.to_owned(), Value::String(s.to_owned()));
        if let Err(err) = self.persist() {
            if let Some(v) = old {
                self.prefs.insert(key.into(), v);
            } else {
                self.prefs.remove(key);
            }
            return Err(err);
        }
        match key {
            BOARD => self.cards = parse(&self.prefs, key),
            VAULT => self.snippets = parse(&self.prefs, key),
            TIMELINE => self.snapshots = parse(&self.prefs, key),
            NOTIFY => self.notice = parse(&self.prefs, key),
            _ => {}
        }
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn cross_device_workspace_move_and_rollback() -> Result<()> {
    let root = tempfile::tempdir()?;
    let source = root.path().join("outbox");
    let destination = root.path().join("archived-outbox");
    let data = vec![0x93; 150_013];
    let cross_device = |_: &Path, _: &Path| Err(std::io::Error::from_raw_os_error(17));

    fs::write(&source, &data)?;
    move_workspace_entry(&source, &destination, cross_device)?;
    assert!(!source.exists());
    assert_eq!(fs::read(&destination)?, data);

    move_workspace_entry(&destination, &source, cross_device)?;
    assert!(!destination.exists());
    assert_eq!(fs::read(&source)?, data);

    fs::write(&destination, b"existing archive")?;
    assert!(move_workspace_entry(&source, &destination, cross_device).is_err());
    assert_eq!(fs::read(&source)?, data);
    assert_eq!(fs::read(&destination)?, b"existing archive");
    fs::remove_file(&destination)?;

    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(&source)?;
    let result = move_workspace_entry(&source, &destination, cross_device);
    drop(held);
    assert!(result.is_err());
    assert_eq!(fs::read(&source)?, data);
    assert!(!destination.exists());
    Ok(())
}
