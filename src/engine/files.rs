use super::protocol::*;
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use notify::{EventKind, RecursiveMode, Watcher, event::ModifyKind};
use serde_json::{Value as V, json};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use uuid::Uuid;
const MAX: u64 = 15 * 1024 * 1024;
const MAX_ACTIVE_CHUNK_TRANSFERS: usize = 4;
const OUTBOX_DEBOUNCE: Duration = Duration::from_millis(350);
const OUTBOX_COMPACT_BYTES: u64 = 1 << 20;
const OUTBOX_MAX_JOURNAL_BYTES: u64 = 64 << 20;
const OUTBOX_MAX_RECORD_BYTES: usize = 1 << 20;
fn ignored(name: &str, core: bool) -> bool {
    let name = name.to_ascii_lowercase();
    matches!(name.as_str(), ".git" | "node_modules" | "dist" | ".next")
        || if core {
            matches!(
                name.as_str(),
                "dist-release" | "dist-electron" | "release" | "build" | ".ra-snapshots" | "target"
            )
        } else {
            matches!(
                name.as_str(),
                ".studio-snapshots" | ".ds_store" | "thumbs.db" | ".ra-studio-sync-outbox-v2.json"
            ) || name.starts_with(".ra-part-")
                || name.starts_with(".ra-studio-sync-outbox-")
        }
}
fn link(md: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        md.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        md.is_symlink()
    }
}
fn target(root: &Path, rel: &str, core: bool) -> Result<PathBuf> {
    ensure!(
        !rel.starts_with("..") && rel.encode_utf16().count() <= 1024,
        "invalid path"
    );
    let mut p = root.to_owned();
    ensure!(
        !link(&fs::symlink_metadata(root)?) && root.is_dir(),
        "invalid root"
    );
    for name in rel.split(['/', '\\']) {
        let stem = name
            .split('.')
            .next()
            .unwrap_or_default()
            .to_ascii_uppercase();
        ensure!(
            !matches!(name, "" | "." | "..")
                && !name.ends_with([' ', '.'])
                && !name.contains([':', '\0'])
                && !ignored(name, core)
                && !matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
                && !((stem.starts_with("COM") || stem.starts_with("LPT")) && stem.len() == 4),
            "unsafe file"
        );
        p.push(name);
        match fs::symlink_metadata(&p) {
            Ok(md) => {
                ensure!(!link(&md), "link");
                ensure!(
                    p.canonicalize()?.starts_with(root.canonicalize()?),
                    "outside root"
                )
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(p)
}
fn bytes(p: &Path) -> Result<Vec<u8>> {
    let f = fs::File::open(p)?;
    let before = f.metadata()?;
    ensure!(before.is_file() && before.len() <= MAX, "oversized file");
    let mut b = Vec::new();
    (&f).take(MAX + 1).read_to_end(&mut b)?;
    let after = f.metadata()?;
    ensure!(
        before.len() == b.len() as u64
            && before.len() == after.len()
            && before.modified()? == after.modified()?,
        "file changed during read"
    );
    ensure!(b.len() as u64 <= MAX, "oversized file");
    Ok(b)
}
fn same(a: Option<&String>, b: Option<&String>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => crate::vault::equal(x.as_bytes(), y.as_bytes()),
        (None, None) => true,
        _ => false,
    }
}
fn hash(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}
fn hash_path(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path)?;
    let before = file.metadata()?;
    ensure!(before.is_file() && before.len() <= MAX, "oversized file");
    let mut digest = Sha256::new();
    let mut buffer = [0; 64 * 1024];
    let mut total = 0u64;
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        total += count as u64;
        ensure!(total <= MAX, "oversized file");
        digest.update(&buffer[..count]);
    }
    let after = file.metadata()?;
    ensure!(
        total == before.len()
            && before.len() == after.len()
            && before.modified()? == after.modified()?,
        "file changed during hash"
    );
    Ok(hex::encode(digest.finalize()))
}
pub(super) fn source_for_transfer(
    root: &Path,
    relative_path: &str,
) -> Result<(PathBuf, u64, String)> {
    let path = target(root, relative_path, false)?;
    let metadata = fs::metadata(&path)?;
    ensure!(
        metadata.is_file() && metadata.len() <= MAX,
        "invalid transfer source"
    );
    let sha256 = hash_path(&path)?;
    let after = fs::metadata(&path)?;
    ensure!(
        metadata.len() == after.len() && metadata.modified()? == after.modified()?,
        "transfer source changed"
    );
    Ok((path, after.len(), sha256))
}
fn transfer_path(root: &Path, id: &str) -> Result<PathBuf> {
    let id = Uuid::parse_str(id)?.to_string();
    let root = root.canonicalize()?;
    let snapshots = root.join(".studio-snapshots");
    if !snapshots.exists() {
        fs::create_dir(&snapshots)?;
    }
    let metadata = fs::symlink_metadata(&snapshots)?;
    ensure!(
        !link(&metadata) && metadata.is_dir(),
        "invalid transfer directory"
    );
    let snapshots = snapshots.canonicalize()?;
    ensure!(
        snapshots.starts_with(&root),
        "transfer directory outside root"
    );
    let transfers = snapshots.join(".transfers");
    if !transfers.exists() {
        fs::create_dir(&transfers)?;
    }
    let metadata = fs::symlink_metadata(&transfers)?;
    ensure!(
        !link(&metadata) && metadata.is_dir(),
        "invalid transfer directory"
    );
    let transfers = transfers.canonicalize()?;
    ensure!(
        transfers.starts_with(&root),
        "transfer directory outside root"
    );
    Ok(transfers.join(format!(".ra-part-{id}.bin")))
}
fn validate_partial(root: &Path, path: &Path) -> Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    ensure!(
        !link(&metadata) && metadata.is_file(),
        "invalid partial file"
    );
    ensure!(
        path.canonicalize()?.starts_with(root.canonicalize()?),
        "partial file outside root"
    );
    Ok(())
}
#[derive(Clone)]
struct PendingTransfer {
    relative_path: String,
    action: String,
    origin_host: String,
    sync_id: String,
    total_bytes: u64,
    total_chunks: u64,
    sha256: String,
    path: PathBuf,
}
pub struct ChunkOutcome {
    pub acknowledgement: V,
    pub sync_acknowledgement: Option<V>,
    pub conflict: Option<V>,
    pub progress: V,
}
#[derive(Default)]
pub struct Disk {
    pub root: Option<PathBuf>,
    known: HashMap<String, String>,
    synced: HashMap<String, String>,
    suppressed: HashMap<String, (Instant, bool)>,
    transfers: HashMap<String, PendingTransfer>,
    pub queue: Queue,
}
#[derive(Default)]
pub struct Queue {
    key: Option<crate::sealed::DataKey>,
    path: Option<PathBuf>,
    bindings: HashMap<PathBuf, String>,
    events: Vec<V>,
    baselines: HashMap<PathBuf, HashMap<String, HashMap<String, String>>>,
    save_deadline: Option<Instant>,
    pending_ops: Vec<QueueOp>,
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum QueueOp {
    Upsert {
        event: V,
    },
    Ack {
        workspace: PathBuf,
        peer_id: String,
        sync_id: String,
    },
    Bind {
        workspace: PathBuf,
        peer_id: String,
    },
    BaselineSet {
        workspace: PathBuf,
        peer_id: String,
        relative_path: String,
        hash: String,
    },
    BaselineRemove {
        workspace: PathBuf,
        peer_id: String,
        relative_path: String,
    },
}
impl Queue {
    pub fn load(path: PathBuf, key: Option<crate::sealed::DataKey>) -> Result<Self> {
        let mut q = Self {
            path: Some(path.clone()),
            key,
            ..Default::default()
        };
        let has_snapshot = path.try_exists()?;
        let mut changed = false;
        if has_snapshot {
            let v: V = serde_json::from_slice(&crate::vault::read_with(
                &path,
                crate::vault::QUEUE,
                true,
                q.key.as_ref(),
            )?)?;
            ensure!(
                v["workspaces"].is_array() && v["events"].is_array(),
                "invalid outbox"
            );
            for b in v["workspaces"].as_array().into_iter().flatten() {
                if let (Some(p), Some(id)) = (b[0].as_str(), b[1].as_str())
                    && Path::new(p).is_absolute()
                    && !id.is_empty()
                {
                    q.bindings.insert(p.into(), id.into());
                }
            }
            for e in v["events"].as_array().into_iter().flatten() {
                let m = &e["message"];
                if Path::new(text(e, "workspace")).is_absolute()
                    && !text(e, "peerId").is_empty()
                    && m["type"] == "FILE_SYNC_EVENT"
                    && valid(m)
                    && !text(m, "syncId").is_empty()
                {
                    let message = metadata_message(m)?;
                    changed |= message != *m;
                    let event = json!({
                        "workspace": e["workspace"],
                        "peerId": e["peerId"],
                        "message": message
                    });
                    if q.insert_event(event) {
                        changed = true;
                    }
                }
            }
            if let Some(baselines) = v.get("baselines") {
                q.baselines = serde_json::from_value(baselines.clone())?;
            }
        }
        let (ops, truncated) = read_journal(&journal_path(&path), q.key.as_ref())?;
        for op in ops.iter().cloned() {
            q.apply_op(op)?;
        }
        if (q.key.is_some() && (has_snapshot || !ops.is_empty())) || changed || truncated {
            q.save()?;
        }
        Ok(q)
    }
    fn save(&mut self) -> Result<()> {
        let path = self.path.as_deref().context("outbox unavailable")?;
        let bindings: Vec<_> = self.bindings.iter().collect();
        #[derive(serde::Serialize)]
        struct Out<'a> {
            workspaces: Vec<(&'a PathBuf, &'a String)>,
            events: &'a [V],
            baselines: &'a HashMap<PathBuf, HashMap<String, HashMap<String, String>>>,
        }
        crate::vault::save_with(
            path,
            crate::vault::QUEUE,
            serde_json::to_vec(&Out {
                workspaces: bindings,
                events: &self.events,
                baselines: &self.baselines,
            })?,
            self.key.as_ref(),
        )?;
        let journal = journal_path(path);
        if journal.try_exists()? {
            std::fs::remove_file(journal)?;
        }
        self.save_deadline = None;
        self.pending_ops.clear();
        Ok(())
    }
    fn schedule_save(&mut self) {
        self.save_deadline = Some(Instant::now() + OUTBOX_DEBOUNCE);
    }
    pub fn save_pending(&self) -> bool {
        self.save_deadline.is_some()
    }
    pub fn flush_due(&mut self) -> Result<()> {
        if self
            .save_deadline
            .is_some_and(|deadline| deadline <= Instant::now())
            && let Err(error) = self.append_pending()
        {
            self.save_deadline = Some(Instant::now() + OUTBOX_DEBOUNCE);
            return Err(error);
        }
        Ok(())
    }
    pub fn flush(&mut self) -> Result<()> {
        if self.save_deadline.is_some() {
            self.append_pending()?;
        }
        Ok(())
    }
    fn append_pending(&mut self) -> Result<()> {
        if self.pending_ops.is_empty() {
            self.save_deadline = None;
            if let Some(path) = self.path.as_deref() {
                let journal = journal_path(path);
                if journal.try_exists()?
                    && std::fs::metadata(&journal)?.len() >= OUTBOX_COMPACT_BYTES
                {
                    self.save()?;
                }
            }
            return Ok(());
        }
        let path = self.path.as_deref().context("outbox unavailable")?;
        let mut batch = Vec::new();
        for op in &self.pending_ops {
            let plain = serde_json::to_vec(op)?;
            let record = match self.key.as_ref() {
                Some(key) => crate::sealed::seal_keyed(key, crate::vault::QUEUE, &plain),
                None => crate::sealed::seal(crate::vault::QUEUE, &plain),
            }
            .context("outbox journal encryption failed")?;
            ensure!(
                record.len() <= OUTBOX_MAX_RECORD_BYTES,
                "outbox journal record too large"
            );
            let length = u32::try_from(record.len())?;
            batch.extend_from_slice(&length.to_le_bytes());
            batch.extend_from_slice(&record);
        }
        crate::storage::append(&journal_path(path), &batch)?;
        self.pending_ops.clear();
        self.save_deadline = None;
        if std::fs::metadata(journal_path(path))?.len() >= OUTBOX_COMPACT_BYTES {
            self.save()?;
        }
        Ok(())
    }
    fn record(&mut self, op: QueueOp) {
        self.pending_ops.push(op);
        self.schedule_save();
    }
    fn insert_event(&mut self, event: V) -> bool {
        if let Some(index) = self
            .events
            .iter()
            .position(|old| same_event_path(old, &event))
        {
            self.events.remove(index);
            self.events.push(event);
            true
        } else {
            self.events.push(event);
            false
        }
    }
    fn apply_op(&mut self, op: QueueOp) -> Result<()> {
        match op {
            QueueOp::Upsert { event } => {
                let message = &event["message"];
                ensure!(
                    Path::new(text(&event, "workspace")).is_absolute()
                        && !text(&event, "peerId").is_empty()
                        && message["type"] == "FILE_SYNC_EVENT"
                        && message.get("contentBase64").is_none()
                        && valid(message)
                        && !text(message, "syncId").is_empty(),
                    "invalid outbox journal event"
                );
                self.insert_event(event);
            }
            QueueOp::Ack {
                workspace,
                peer_id,
                sync_id,
            } => self.events.retain(|event| {
                !(Path::new(text(event, "workspace")) == workspace
                    && event["peerId"] == peer_id
                    && event["message"]["syncId"] == sync_id)
            }),
            QueueOp::Bind { workspace, peer_id } => {
                ensure!(
                    workspace.is_absolute() && !peer_id.is_empty(),
                    "invalid outbox binding"
                );
                self.bindings.insert(workspace, peer_id);
            }
            QueueOp::BaselineSet {
                workspace,
                peer_id,
                relative_path,
                hash,
            } => {
                ensure!(
                    workspace.is_absolute()
                        && !peer_id.is_empty()
                        && hash.len() == 64
                        && hash.bytes().all(|byte| byte.is_ascii_hexdigit()),
                    "invalid outbox baseline"
                );
                self.baselines
                    .entry(workspace)
                    .or_default()
                    .entry(peer_id)
                    .or_default()
                    .insert(relative_path, hash);
            }
            QueueOp::BaselineRemove {
                workspace,
                peer_id,
                relative_path,
            } => {
                if let Some(baseline) = self
                    .baselines
                    .get_mut(&workspace)
                    .and_then(|peers| peers.get_mut(&peer_id))
                {
                    baseline.remove(&relative_path);
                }
            }
        }
        Ok(())
    }
    fn enqueue(&mut self, workspace: &Path, peer: &str, message: &V) -> Result<()> {
        let event = json!({
            "workspace": workspace,
            "peerId": peer,
            "message": metadata_message(message)?
        });
        self.insert_event(event.clone());
        self.record(QueueOp::Upsert { event });
        Ok(())
    }
}
fn journal_path(path: &Path) -> PathBuf {
    path.with_extension("journal")
}
fn read_journal(path: &Path, key: Option<&crate::sealed::DataKey>) -> Result<(Vec<QueueOp>, bool)> {
    if !path.try_exists()? {
        return Ok((Vec::new(), false));
    }
    ensure!(
        std::fs::metadata(path)?.len() <= OUTBOX_MAX_JOURNAL_BYTES,
        "outbox journal exceeds its size limit"
    );
    let mut file = fs::File::open(path)?;
    let mut ops = Vec::new();
    let mut truncated = false;
    loop {
        let mut header = [0; 4];
        match file.read(&mut header[..1])? {
            0 => break,
            1 => {}
            _ => unreachable!(),
        }
        if let Err(error) = file.read_exact(&mut header[1..]) {
            if error.kind() == std::io::ErrorKind::UnexpectedEof {
                truncated = true;
                break;
            }
            return Err(error.into());
        }
        let length = u32::from_le_bytes(header) as usize;
        ensure!(
            (1..=OUTBOX_MAX_RECORD_BYTES).contains(&length),
            "invalid outbox journal record length"
        );
        let mut record = vec![0; length];
        if let Err(error) = file.read_exact(&mut record) {
            if error.kind() == std::io::ErrorKind::UnexpectedEof {
                truncated = true;
                break;
            }
            return Err(error.into());
        }
        let plain = if record.starts_with(crate::sealed::KEYED) {
            crate::sealed::open_keyed(
                key.context("unlock the profile to read the outbox journal")?,
                crate::vault::QUEUE,
                &record,
            )
        } else {
            crate::sealed::open(crate::vault::QUEUE, &record)
        }
        .context("outbox journal authentication failed")?;
        ops.push(serde_json::from_slice(&plain)?);
    }
    Ok((ops, truncated))
}
fn metadata_message(message: &V) -> Result<V> {
    let fields = message.as_object().context("invalid outbox message")?;
    Ok(V::Object(
        fields
            .iter()
            .filter(|(key, _)| !matches!(key.as_str(), "contentBase64" | "_sourceRoot"))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect(),
    ))
}
fn same_event_path(left: &V, right: &V) -> bool {
    left["workspace"] == right["workspace"]
        && left["peerId"] == right["peerId"]
        && text(&left["message"], "relativePath")
            .eq_ignore_ascii_case(text(&right["message"], "relativePath"))
}
impl Disk {
    pub fn set(&mut self, root: Option<PathBuf>) {
        self.root = root;
        self.known.clear();
        self.transfers.clear();
        self.restore_baseline();
        self.suppressed.clear()
    }
    fn restore_baseline(&mut self) {
        self.synced = self
            .root
            .as_ref()
            .and_then(|root| {
                let peer = self.queue.bindings.get(root)?;
                self.queue.baselines.get(root)?.get(peer).cloned()
            })
            .unwrap_or_default();
    }
    fn save_baseline(&mut self) -> Result<()> {
        if let Some(root) = self.root.clone()
            && let Some(peer) = self.queue.bindings.get(&root).cloned()
        {
            let previous = self
                .queue
                .baselines
                .get(&root)
                .and_then(|peers| peers.get(&peer))
                .cloned()
                .unwrap_or_default();
            let updates: Vec<_> = self
                .synced
                .iter()
                .filter(|(path, hash)| previous.get(*path) != Some(*hash))
                .map(|(path, hash)| (path.clone(), hash.clone()))
                .collect();
            let removals: Vec<_> = previous
                .keys()
                .filter(|path| !self.synced.contains_key(*path))
                .cloned()
                .collect();
            self.queue
                .baselines
                .entry(root.clone())
                .or_default()
                .insert(peer.clone(), self.synced.clone());
            for (relative_path, hash) in updates {
                self.queue.record(QueueOp::BaselineSet {
                    workspace: root.clone(),
                    peer_id: peer.clone(),
                    relative_path,
                    hash,
                });
            }
            for relative_path in removals {
                self.queue.record(QueueOp::BaselineRemove {
                    workspace: root.clone(),
                    peer_id: peer.clone(),
                    relative_path,
                });
            }
        }
        Ok(())
    }
    pub fn bind(&mut self, id: &str) -> Result<()> {
        if let Some(root) = self.root.clone()
            && !id.is_empty()
            && self.queue.bindings.get(&root).is_none_or(|b| b != id)
        {
            self.queue.bindings.insert(root.clone(), id.into());
            self.restore_baseline();
            self.queue.record(QueueOp::Bind {
                workspace: root,
                peer_id: id.into(),
            });
        }
        Ok(())
    }
    pub fn replay<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a V> {
        self.queue
            .events
            .iter()
            .filter(move |e| {
                self.root.as_deref() == Some(Path::new(text(e, "workspace"))) && e["peerId"] == id
            })
            .map(|e| &e["message"])
    }
    pub fn replay_event(&mut self, id: &str, index: usize) -> Result<Option<V>> {
        let Some((event_index, event)) = self
            .queue
            .events
            .iter()
            .enumerate()
            .filter(|(_, event)| {
                self.root.as_deref() == Some(Path::new(text(event, "workspace")))
                    && event["peerId"] == id
            })
            .nth(index)
            .map(|(event_index, event)| (event_index, event.clone()))
        else {
            return Ok(None);
        };
        let root = Path::new(text(&event, "workspace"));
        let mut message = event["message"].clone();
        let original_action = text(&message, "action").to_owned();
        let path = target(root, text(&message, "relativePath"), false)?;
        if path.is_dir() {
            message["action"] = json!("addDir");
            if let Some(fields) = message.as_object_mut() {
                fields.remove("hash");
                fields.remove("contentBase64");
            }
        } else if path.try_exists()? {
            message["action"] = json!(if matches!(original_action.as_str(), "add" | "addDir") {
                "add"
            } else {
                "change"
            });
            let (source, size, sha256) = source_for_transfer(root, text(&message, "relativePath"))?;
            message["hash"] = json!(sha256);
            if size > FILE_CHUNK_BYTES as u64 {
                if let Some(fields) = message.as_object_mut() {
                    fields.remove("contentBase64");
                }
                message["_sourceRoot"] = json!(root);
            } else {
                let data = zeroize::Zeroizing::new(bytes(&source)?);
                message["hash"] = json!(hash(&data));
                message["contentBase64"] = json!(STANDARD.encode(data.as_slice()));
            }
        } else {
            message["action"] = json!(if original_action == "unlinkDir" {
                "unlinkDir"
            } else {
                "unlink"
            });
            if let Some(fields) = message.as_object_mut() {
                fields.remove("hash");
                fields.remove("contentBase64");
            }
        }
        let mut updated_event = event;
        updated_event["message"] = metadata_message(&message)?;
        if self.queue.events[event_index] != updated_event {
            self.queue.events[event_index] = updated_event.clone();
            self.queue.record(QueueOp::Upsert {
                event: updated_event,
            });
        }
        Ok(Some(message))
    }
    pub fn ack_with_hash(
        &mut self,
        id: &str,
        sync: &str,
        transmitted_hash: Option<&str>,
    ) -> Result<()> {
        if let Some(i) = self.queue.events.iter().position(|e| {
            self.root.as_deref() == Some(Path::new(text(e, "workspace")))
                && e["peerId"] == id
                && e["message"]["syncId"] == sync
        }) {
            let e = self.queue.events.remove(i);
            let m = &e["message"];
            let rel = text(m, "relativePath");
            self.queue.record(QueueOp::Ack {
                workspace: PathBuf::from(text(&e, "workspace")),
                peer_id: text(&e, "peerId").into(),
                sync_id: sync.into(),
            });
            match text(m, "action") {
                "add" | "change" => {
                    let hash = transmitted_hash.unwrap_or_else(|| text(m, "hash"));
                    ensure!(
                        hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()),
                        "invalid acknowledged hash"
                    );
                    self.synced.insert(rel.into(), hash.into());
                }
                "unlink" | "unlinkDir" => {
                    self.synced.retain(|k, _| !Path::new(k).starts_with(rel));
                }
                _ => {}
            }
            self.save_baseline()?;
        }
        Ok(())
    }
    pub fn local(&mut self, rel: &str, action: &str, host: &str) -> Result<Option<V>> {
        let root = self.root.as_deref().context("no folder")?;
        self.suppressed
            .retain(|_, (at, _)| at.elapsed() < Duration::from_millis(2500));
        let p = target(root, rel, false)?;
        // Suppress only watcher echoes that still match the state of the remote operation.
        // A file written after a remote write or delete always reaches the hash check below.
        if self
            .suppressed
            .get(rel)
            .is_some_and(|(_, directory)| *directory && p.is_dir())
            || (!p.try_exists()?
                && self
                    .suppressed
                    .iter()
                    .any(|(path, (_, directory))| !directory && Path::new(rel).starts_with(path)))
        {
            return Ok(None);
        }
        let mut m = json!({"type":"FILE_SYNC_EVENT","timestamp":now(),"syncId":Uuid::new_v4().to_string(),"originHost":host,"relativePath":rel,"action":action,"direction":"outbound"});
        if p.is_dir() {
            m["action"] = json!("addDir")
        } else if p.try_exists()? {
            let (source, size, mut h) = source_for_transfer(root, rel)?;
            if same(self.known.get(rel), Some(&h)) {
                return Ok(None);
            }
            if action != "add" {
                m["action"] = json!("change")
            }
            if size > FILE_CHUNK_BYTES as u64 {
                m["_sourceRoot"] = json!(root);
            } else {
                let data = zeroize::Zeroizing::new(bytes(&source)?);
                h = hash(&data);
                m["contentBase64"] = json!(STANDARD.encode(data.as_slice()));
            }
            m["hash"] = json!(h);
            self.known.insert(rel.into(), h);
        } else {
            self.known.remove(rel);
            if action != "unlinkDir" {
                m["action"] = json!("unlink")
            }
        }
        if let Some(id) = self.queue.bindings.get(root).cloned() {
            self.queue.enqueue(root, &id, &m)?;
        }
        Ok(Some(m))
    }
    pub fn apply(&mut self, m: &V) -> Result<Option<V>> {
        let root = self.root.as_deref().context("no folder")?;
        let rel = text(m, "relativePath");
        let p = target(root, rel, false)?;
        let action = text(m, "action");
        match action {
            "add" | "change" => {
                let data = m["contentBase64"].as_str().context("missing content")?;
                ensure!(data.len() <= 20971520, "size");
                let b = zeroize::Zeroizing::new(STANDARD.decode(data)?);
                let h = hash(&b);
                ensure!(
                    b.len() as u64 <= MAX
                        && STANDARD.encode(b.as_slice()) == data
                        && crate::vault::equal(h.as_bytes(), text(m, "hash").as_bytes()),
                    "invalid digest"
                );
                let local = if p.try_exists()? {
                    Some(hash(&bytes(&p)?))
                } else {
                    None
                };
                if !same(local.as_ref(), Some(&h)) {
                    if !same(local.as_ref(), self.synced.get(rel)) {
                        return Ok(Some(
                            json!({"type":"SYNC_CONFLICT_EVENT","timestamp":now(),"detectedAt":now(),"relativePath":rel,"originHost":m["originHost"],"localHash":local.unwrap_or_default(),"remoteHash":h}),
                        ));
                    }
                    let parent = p.parent().context("parent")?;
                    fs::create_dir_all(parent)?;
                    target(root, rel, false)?;
                    let mut f = tempfile::Builder::new()
                        .prefix(".ra-part-")
                        .tempfile_in(parent)?;
                    f.write_all(&b)?;
                    f.as_file().sync_all()?;
                    target(root, rel, false)?;
                    if local.is_some() {
                        ensure!(
                            same(Some(&hash(&bytes(&p)?)), local.as_ref()),
                            "changed during write"
                        );
                        f.persist(&p)?;
                    } else {
                        f.persist_noclobber(&p)?;
                    }
                }
                self.known.insert(rel.into(), h.clone());
                self.synced.insert(rel.into(), h);
            }
            "addDir" => fs::create_dir_all(&p)?,
            "unlink" | "unlinkDir" => {
                if p.try_exists()? {
                    if action == "unlink" {
                        let current = hash(&bytes(&p)?);
                        ensure!(
                            same(Some(&current), self.synced.get(rel)),
                            "local changes protected"
                        );
                        fs::remove_file(&p)?
                    } else {
                        fs::remove_dir(&p)?
                    }
                }
                self.known.retain(|k, _| !Path::new(k).starts_with(rel));
                self.synced.retain(|k, _| !Path::new(k).starts_with(rel));
            }
            _ => bail!("action"),
        }
        match action {
            "addDir" | "unlink" | "unlinkDir" => {
                self.suppressed
                    .insert(rel.into(), (Instant::now(), action == "addDir"));
            }
            _ => {}
        }
        self.save_baseline()?;
        Ok(None)
    }
    pub fn apply_chunk(&mut self, m: &V) -> Result<ChunkOutcome> {
        let root = self.root.clone().context("no folder")?;
        let id = Uuid::parse_str(text(m, "transferId"))?.to_string();
        match text(m, "phase") {
            "begin" => {
                let relative_path = text(m, "relativePath").to_owned();
                let target_path = target(&root, &relative_path, false)?;
                ensure!(!target_path.is_dir(), "cannot replace a directory");
                let total_bytes = m["totalBytes"].as_u64().context("missing total bytes")?;
                let total_chunks = m["totalChunks"].as_u64().context("missing total chunks")?;
                let expected_hash = text(m, "sha256").to_owned();
                let current_hash = if target_path.try_exists()? {
                    Some(hash_path(&target_path)?)
                } else {
                    None
                };
                if same(current_hash.as_ref(), Some(&expected_hash)) {
                    self.known
                        .insert(relative_path.clone(), expected_hash.clone());
                    self.synced
                        .insert(relative_path.clone(), expected_hash.clone());
                    self.save_baseline()?;
                    return Ok(ChunkOutcome {
                        acknowledgement: json!({"type":"FILE_CHUNK_ACK","timestamp":now(),"transferId":id,"nextOffset":total_bytes,"complete":true}),
                        sync_acknowledgement: Some(
                            json!({"type":"SYNC_ACK","timestamp":now(),"syncId":text(m,"syncId"),"hash":expected_hash}),
                        ),
                        conflict: None,
                        progress: transfer_progress(
                            &id,
                            &relative_path,
                            "inbound",
                            total_bytes,
                            total_bytes,
                        ),
                    });
                }
                if !same(current_hash.as_ref(), self.synced.get(&relative_path)) {
                    return Ok(ChunkOutcome {
                        acknowledgement: json!({"type":"FILE_CHUNK_ACK","timestamp":now(),"transferId":id,"nextOffset":0,"error":"conflict"}),
                        sync_acknowledgement: None,
                        conflict: Some(json!({
                            "type":"SYNC_CONFLICT_EVENT",
                            "timestamp":now(),
                            "detectedAt":now(),
                            "relativePath":relative_path,
                            "originHost":text(m,"originHost"),
                            "localHash":current_hash.unwrap_or_default(),
                            "remoteHash":expected_hash
                        })),
                        progress: transfer_progress(&id, &relative_path, "inbound", 0, total_bytes),
                    });
                }
                let pending = PendingTransfer {
                    relative_path,
                    action: text(m, "action").to_owned(),
                    origin_host: text(m, "originHost").to_owned(),
                    sync_id: text(m, "syncId").to_owned(),
                    total_bytes,
                    total_chunks,
                    sha256: expected_hash,
                    path: transfer_path(&root, &id)?,
                };
                let matches_existing = self.transfers.get(&id).is_some_and(|existing| {
                    existing.relative_path == pending.relative_path
                        && existing.action == pending.action
                        && existing.total_bytes == pending.total_bytes
                        && existing.total_chunks == pending.total_chunks
                        && existing.sha256 == pending.sha256
                        && existing.sync_id == pending.sync_id
                        && existing.path == pending.path
                });
                if !matches_existing {
                    ensure!(
                        self.transfers.contains_key(&id)
                            || self.transfers.len() < MAX_ACTIVE_CHUNK_TRANSFERS,
                        "too many active file transfers"
                    );
                    if pending.path.exists() {
                        let metadata = fs::symlink_metadata(&pending.path)?;
                        ensure!(
                            !link(&metadata) && metadata.is_file(),
                            "invalid partial file"
                        );
                        fs::remove_file(&pending.path)?;
                    }
                    let file = fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(&pending.path)?;
                    file.sync_all()?;
                    self.transfers.insert(id.clone(), pending.clone());
                }
                let current = self.transfers.get(&id).context("transfer state missing")?;
                let metadata = fs::symlink_metadata(&current.path)?;
                ensure!(
                    !link(&metadata) && metadata.is_file(),
                    "invalid partial file"
                );
                let next_offset = metadata.len();
                ensure!(
                    next_offset <= total_bytes
                        && (next_offset == total_bytes
                            || next_offset % FILE_CHUNK_BYTES as u64 == 0),
                    "invalid partial offset"
                );
                Ok(ChunkOutcome {
                    acknowledgement: json!({"type":"FILE_CHUNK_ACK","timestamp":now(),"transferId":id,"nextOffset":next_offset}),
                    sync_acknowledgement: None,
                    conflict: None,
                    progress: transfer_progress(
                        &id,
                        &current.relative_path,
                        "inbound",
                        next_offset,
                        total_bytes,
                    ),
                })
            }
            "data" => {
                let transfer = self.transfers.get(&id).context("unknown transfer")?.clone();
                ensure!(
                    m["totalChunks"].as_u64() == Some(transfer.total_chunks),
                    "chunk count changed"
                );
                let index = m["chunkIndex"].as_u64().context("missing chunk index")?;
                let offset = m["offset"].as_u64().context("missing chunk offset")?;
                ensure!(
                    offset == index * FILE_CHUNK_BYTES as u64
                        && index < transfer.total_chunks
                        && offset < transfer.total_bytes,
                    "invalid chunk offset"
                );
                let encoded = text(m, "contentBase64");
                let data = zeroize::Zeroizing::new(STANDARD.decode(encoded)?);
                let expected_len =
                    (transfer.total_bytes - offset).min(FILE_CHUNK_BYTES as u64) as usize;
                ensure!(
                    data.len() == expected_len && STANDARD.encode(data.as_slice()) == encoded,
                    "invalid chunk payload"
                );
                validate_partial(&root, &transfer.path)?;
                let mut file = fs::OpenOptions::new()
                    .read(true)
                    .write(true)
                    .open(&transfer.path)?;
                let current_len = file.metadata()?.len();
                let next_offset = if offset < current_len {
                    ensure!(
                        offset + data.len() as u64 <= current_len,
                        "partial chunk overlap"
                    );
                    file.seek(SeekFrom::Start(offset))?;
                    let mut existing = vec![0; data.len()];
                    file.read_exact(&mut existing)?;
                    ensure!(existing == *data, "duplicate chunk differs");
                    current_len
                } else {
                    ensure!(offset == current_len, "out-of-order chunk");
                    file.seek(SeekFrom::End(0))?;
                    file.write_all(&data)?;
                    file.sync_all()?;
                    current_len + data.len() as u64
                };
                Ok(ChunkOutcome {
                    acknowledgement: json!({"type":"FILE_CHUNK_ACK","timestamp":now(),"transferId":id,"nextOffset":next_offset}),
                    sync_acknowledgement: None,
                    conflict: None,
                    progress: transfer_progress(
                        &id,
                        &transfer.relative_path,
                        "inbound",
                        next_offset,
                        transfer.total_bytes,
                    ),
                })
            }
            "end" => {
                let transfer = self.transfers.get(&id).context("unknown transfer")?.clone();
                validate_partial(&root, &transfer.path)?;
                ensure!(
                    text(m, "sha256") == transfer.sha256
                        && fs::metadata(&transfer.path)?.len() == transfer.total_bytes,
                    "incomplete transfer"
                );
                let actual_hash = hash_path(&transfer.path)?;
                if !crate::vault::equal(actual_hash.as_bytes(), transfer.sha256.as_bytes()) {
                    self.transfers.remove(&id);
                    fs::remove_file(&transfer.path)?;
                    bail!("file transfer digest mismatch");
                }
                let target_path = target(&root, &transfer.relative_path, false)?;
                ensure!(!target_path.is_dir(), "cannot replace a directory");
                let current_hash = if target_path.try_exists()? {
                    Some(hash_path(&target_path)?)
                } else {
                    None
                };
                let conflict = if !same(current_hash.as_ref(), Some(&transfer.sha256))
                    && !same(
                        current_hash.as_ref(),
                        self.synced.get(&transfer.relative_path),
                    ) {
                    Some(json!({
                        "type":"SYNC_CONFLICT_EVENT",
                        "timestamp":now(),
                        "detectedAt":now(),
                        "relativePath":transfer.relative_path,
                        "originHost":transfer.origin_host,
                        "localHash":current_hash.as_deref().unwrap_or_default(),
                        "remoteHash":transfer.sha256
                    }))
                } else {
                    None
                };
                if conflict.is_none() && !same(current_hash.as_ref(), Some(&transfer.sha256)) {
                    let parent = target_path.parent().context("parent")?;
                    fs::create_dir_all(parent)?;
                    target(&root, &transfer.relative_path, false)?;
                    let mut staged = tempfile::Builder::new()
                        .prefix(".ra-part-")
                        .tempfile_in(parent)?;
                    let mut partial = fs::File::open(&transfer.path)?;
                    std::io::copy(&mut partial, &mut staged)?;
                    staged.as_file().sync_all()?;
                    let check = if target_path.try_exists()? {
                        Some(hash_path(&target_path)?)
                    } else {
                        None
                    };
                    ensure!(
                        same(check.as_ref(), current_hash.as_ref()),
                        "file changed during transfer commit"
                    );
                    target(&root, &transfer.relative_path, false)?;
                    if current_hash.is_some() {
                        staged.persist(&target_path)?;
                    } else {
                        staged.persist_noclobber(&target_path)?;
                    }
                }
                self.transfers.remove(&id);
                fs::remove_file(&transfer.path)?;
                let sync_acknowledgement = if conflict.is_none() {
                    self.known
                        .insert(transfer.relative_path.clone(), transfer.sha256.clone());
                    self.synced
                        .insert(transfer.relative_path.clone(), transfer.sha256.clone());
                    self.save_baseline()?;
                    self.suppressed
                        .insert(transfer.relative_path.clone(), (Instant::now(), false));
                    Some(
                        json!({"type":"SYNC_ACK","timestamp":now(),"syncId":transfer.sync_id,"hash":transfer.sha256}),
                    )
                } else {
                    None
                };
                Ok(ChunkOutcome {
                    acknowledgement: if conflict.is_some() {
                        json!({"type":"FILE_CHUNK_ACK","timestamp":now(),"transferId":id,"nextOffset":transfer.total_bytes,"error":"conflict"})
                    } else {
                        json!({"type":"FILE_CHUNK_ACK","timestamp":now(),"transferId":id,"nextOffset":transfer.total_bytes,"complete":true})
                    },
                    sync_acknowledgement,
                    conflict,
                    progress: transfer_progress(
                        &id,
                        &transfer.relative_path,
                        "inbound",
                        transfer.total_bytes,
                        transfer.total_bytes,
                    ),
                })
            }
            _ => bail!("invalid transfer phase"),
        }
    }
}
fn transfer_progress(id: &str, path: &str, direction: &str, done: u64, total: u64) -> V {
    let progress_percent = if total == 0 {
        100.0
    } else {
        ((done as f64 / total as f64) * 100.0).round()
    };
    json!({
        "type":"FILE_TRANSFER_PROGRESS",
        "timestamp":now(),
        "transferId":id,
        "relativePath":path,
        "direction":direction,
        "bytesTransferred":done,
        "totalBytes":total,
        "progressPercent":progress_percent
    })
}
pub type Change = (String, &'static str);
pub struct Watch {
    pub root: PathBuf,
    pub rx: tokio::sync::mpsc::Receiver<Change>,
    _handle: notify::RecommendedWatcher,
}
impl Watch {
    pub fn start(root: PathBuf, core: bool) -> Result<Self> {
        let root = std::path::absolute(root)?;
        ensure!(
            root.is_dir() && !link(&fs::symlink_metadata(&root)?),
            "invalid folder"
        );
        let dir = root.clone();
        let (tx, rx) = tokio::sync::mpsc::channel(4096);
        let mut watcher = notify::recommended_watcher(move |e: notify::Result<notify::Event>| {
            let Ok(event) = e else { return };
            for (i, p) in event.paths.iter().enumerate() {
                let Ok(rel) = p.strip_prefix(&dir) else {
                    continue;
                };
                if rel
                    .components()
                    .any(|s| ignored(&s.as_os_str().to_string_lossy(), core))
                {
                    continue;
                }
                let action = match event.kind {
                    EventKind::Create(_) => "add",
                    EventKind::Remove(notify::event::RemoveKind::Folder) if !core => "unlinkDir",
                    EventKind::Remove(_) => "unlink",
                    EventKind::Modify(ModifyKind::Name(mode)) => {
                        if i == 0 && mode != notify::event::RenameMode::To {
                            "unlink"
                        } else {
                            "add"
                        }
                    }
                    EventKind::Modify(_) => "change",
                    _ => continue,
                };
                let _ = tx.blocking_send((rel.to_string_lossy().replace('\\', "/"), action));
            }
        })?;
        watcher.watch(&root, RecursiveMode::Recursive)?;
        Ok(Self {
            _handle: watcher,
            root,
            rx,
        })
    }
}
pub fn metadata(root: &Path, rel: &str, action: &str) -> Result<V> {
    let p = target(root, rel, true)?;
    let mut m = json!({"action":action,"relativePath":rel,"timestamp":now(),"sizeBytes":0});
    if action != "unlink" {
        if p.is_dir() {
            m["action"] = json!("addDir")
        } else if let Ok(mut f) = fs::File::open(p) {
            m["sizeBytes"] = json!(f.metadata()?.len());
            let mut digest = Sha256::new();
            if std::io::copy(&mut f, &mut digest).is_ok() {
                m["sha256"] = json!(hex::encode(digest.finalize()))
            }
        }
    }
    Ok(m)
}
pub fn snapshot(root: &Path, key: Option<crate::sealed::DataKey>) -> Result<V> {
    ensure!(root.is_dir(), "missing folder");
    let out = root.join(".studio-snapshots");
    fs::create_dir_all(&out)?;
    ensure!(!link(&fs::symlink_metadata(&out)?), "unsafe destination");
    let name: String = root
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("repo")
        .chars()
        .take(32)
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let file = format!(
        "{name}-snapshot-{}-{}.zip.enc",
        chrono::Local::now().format("%Y%m%d-%H%M%S"),
        Uuid::new_v4()
    );
    let stage = tempfile::Builder::new()
        .prefix(".pending-")
        .tempdir_in(&out)?;
    let path = stage.path().join(&file);
    let mut zip = zip::ZipWriter::new_stream(crate::archive::Writer::new(
        fs::File::create_new(&path)?,
        key.as_ref(),
    )?);
    drop(key);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .compression_level(Some(6));
    for e in walkdir::WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| e.depth() == 0 || !ignored(&e.file_name().to_string_lossy(), false))
    {
        let e = e?;
        if e.depth() == 0 || link(&fs::symlink_metadata(e.path())?) {
            continue;
        }
        let rel = e
            .path()
            .strip_prefix(root)?
            .to_string_lossy()
            .replace('\\', "/");
        if e.file_type().is_dir() {
            zip.add_directory(rel, opts)?
        } else if e.file_type().is_file() {
            zip.start_file(rel, opts)?;
            std::io::copy(&mut fs::File::open(e.path())?, &mut zip)?;
        }
    }
    let archive = zip.finish()?.into_inner().finish()?;
    archive.sync_all()?;
    let size = archive.metadata()?.len();
    drop(archive);
    let dest = out.join(&file);
    fs::rename(path, &dest)?;
    Ok(
        json!({"type":"SNAPSHOT_RESULT","success":true,"fileName":file,"filePath":dest,"sizeBytes":size,"timestamp":now()}),
    )
}

pub(crate) fn preview(root: &Path, rel: &str) -> Result<Vec<u8>> {
    let path = target(root, rel, false)?;
    let data = bytes(&path)?;
    if let Ok(format) = image::guess_format(&data)
        && matches!(
            format,
            image::ImageFormat::Jpeg | image::ImageFormat::Png | image::ImageFormat::WebP
        )
    {
        let (w, h) = image::ImageReader::with_format(std::io::Cursor::new(&data), format)
            .into_dimensions()?;
        ensure!(
            u64::from(w) * u64::from(h) <= 16_000_000,
            "התמונה גדולה מדי"
        );
        return Ok(data);
    }
    ensure!(
        data.len() <= 262144 && !data.contains(&0) && std::str::from_utf8(&data).is_ok(),
        "אין תצוגה מקדימה לקובץ בינארי או לטקסט מעל 256 KB"
    );
    Ok(data)
}
