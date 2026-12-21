use super::protocol::*;
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ignore::{
    Match,
    gitignore::{Gitignore, GitignoreBuilder},
};
use notify::{EventKind, RecursiveMode, Watcher, event::ModifyKind};
use serde_json::{Value as V, json};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use uuid::Uuid;
const MAX: u64 = 15 * 1024 * 1024;
const MAX_ACTIVE_CHUNK_TRANSFERS: usize = 4;
const CHUNK_IDLE_TIMEOUT: Duration = Duration::from_secs(60);
const MAX_PENDING_QUARANTINE_BYTES: u64 = 256 << 20;
const OUTBOX_DEBOUNCE: Duration = Duration::from_millis(350);
const OUTBOX_COMPACT_BYTES: u64 = 1 << 20;
const OUTBOX_MAX_JOURNAL_BYTES: u64 = 64 << 20;
const OUTBOX_MAX_RECORD_BYTES: usize = 1 << 20;
const MAX_PENDING_APPROVALS: usize = 100;
fn ignored(name: &str, core: bool) -> bool {
    let name = name.to_ascii_lowercase();
    matches!(
        name.as_str(),
        ".git"
            | "node_modules"
            | "dist"
            | ".next"
            | "bin"
            | "obj"
            | ".venv"
            | "__pycache__"
            | ".idea"
            | ".vs"
            | "coverage"
            | "out"
    ) || if core {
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SkipReason {
    IgnoreRule,
    SizeLimit,
    Internal,
}
impl SkipReason {
    fn key(self) -> Option<&'static str> {
        match self {
            Self::IgnoreRule => Some("ignore"),
            Self::SizeLimit => Some("size"),
            Self::Internal => None,
        }
    }
}
pub(super) struct IgnoreRules {
    root: PathBuf,
    core: bool,
    matchers: Vec<(PathBuf, Gitignore)>,
}
impl IgnoreRules {
    pub(super) fn load(root: &Path, core: bool) -> Result<(Self, HashMap<String, SkipReason>)> {
        let mut rules = Self {
            root: root.to_path_buf(),
            core,
            matchers: Vec::new(),
        };
        let mut skipped = HashMap::new();
        rules.scan_directory(root, &mut skipped)?;
        Ok((rules, skipped))
    }
    fn add_matcher(&mut self, directory: &Path) -> Result<()> {
        let mut builder = GitignoreBuilder::new(directory);
        for name in [".gitignore", ".rastudioignore"] {
            let path = directory.join(name);
            if path.is_file()
                && let Some(error) = builder.add(path)
            {
                return Err(error.into());
            }
        }
        let matcher = builder.build()?;
        if !matcher.is_empty() {
            self.matchers.push((directory.to_path_buf(), matcher));
        }
        Ok(())
    }
    pub(super) fn reason(&self, path: &Path, is_dir: bool) -> Option<(String, SkipReason)> {
        let relative = path.strip_prefix(&self.root).ok()?;
        let components: Vec<_> = relative.components().collect();
        let mut current = self.root.clone();
        let mut ignored_at: Option<PathBuf> = None;
        for (index, component) in components.iter().enumerate() {
            let name = component.as_os_str().to_string_lossy();
            current.push(component.as_os_str());
            if ignored(&name, self.core) {
                let reason = if matches!(
                    name.to_ascii_lowercase().as_str(),
                    ".studio-snapshots"
                        | ".ds_store"
                        | "thumbs.db"
                        | ".ra-studio-sync-outbox-v2.json"
                ) || name.starts_with(".ra-part-")
                    || name.starts_with(".ra-studio-sync-outbox-")
                {
                    SkipReason::Internal
                } else {
                    SkipReason::IgnoreRule
                };
                let rel = current.strip_prefix(&self.root).ok()?.to_string_lossy();
                return Some((rel.replace('\\', "/"), reason));
            }
            let parent_ignored = ignored_at.is_some();
            let mut current_match = None;
            let is_current_dir = index + 1 < components.len() || is_dir;
            for (base, matcher) in self
                .matchers
                .iter()
                .filter(|(base, _)| current.starts_with(base))
            {
                let candidate = current.strip_prefix(base).ok()?;
                match matcher.matched(candidate, is_current_dir) {
                    Match::Ignore(_) => current_match = Some(current.clone()),
                    Match::Whitelist(_) => current_match = None,
                    Match::None => {}
                }
            }
            if !parent_ignored {
                ignored_at = current_match;
            }
        }
        let ignored_path = ignored_at?;
        let rel = ignored_path
            .strip_prefix(&self.root)
            .ok()?
            .to_string_lossy();
        Some((rel.replace('\\', "/"), SkipReason::IgnoreRule))
    }
    fn scan_directory(
        &mut self,
        directory: &Path,
        skipped: &mut HashMap<String, SkipReason>,
    ) -> Result<()> {
        self.add_matcher(directory)?;
        for entry in fs::read_dir(directory)? {
            let entry = entry?;
            let path = entry.path();
            let metadata = fs::symlink_metadata(&path)?;
            if link(&metadata) {
                continue;
            }
            let is_dir = metadata.is_dir();
            if let Some((relative, reason)) = self.reason(&path, is_dir) {
                if reason.key().is_some() {
                    skipped.insert(relative, reason);
                }
                continue;
            }
            if is_dir {
                self.scan_directory(&path, skipped)?;
            } else if metadata.is_file() && metadata.len() > MAX {
                let relative = path.strip_prefix(&self.root)?.to_string_lossy();
                skipped.insert(relative.replace('\\', "/"), SkipReason::SizeLimit);
            }
        }
        Ok(())
    }
}
fn is_ignore_file(path: &str) -> bool {
    matches!(
        Path::new(path).file_name().and_then(|name| name.to_str()),
        Some(".gitignore" | ".rastudioignore")
    )
}
fn sensitive_path(path: &str) -> bool {
    let path = path.replace('\\', "/").to_ascii_lowercase();
    if path == ".github/workflows" || path.starts_with(".github/workflows/") {
        return true;
    }
    let mut previous = "";
    for component in path.split('/') {
        if matches!(component, "package.json" | "build.rs") {
            return true;
        }
        if previous == ".vscode" && component == "tasks.json" {
            return true;
        }
        if previous == ".cargo" && component == "config.toml" {
            return true;
        }
        if matches!(
            component.rsplit_once('.').map(|(_, extension)| extension),
            Some("ps1" | "bat" | "cmd" | "lnk" | "exe")
        ) {
            return true;
        }
        previous = component;
    }
    false
}
fn is_conflict_copy_path(path: &str) -> bool {
    path.replace('\\', "/")
        .split('/')
        .any(|component| component.contains(".conflict-"))
}
fn preserve_conflict<F>(root: &Path, relative_path: &str, peer: &str, write: F) -> Result<String>
where
    F: Fn(&mut fs::File) -> Result<()>,
{
    let original = Path::new(relative_path);
    let parent = original.parent().unwrap_or_else(|| Path::new(""));
    let stem = original
        .file_stem()
        .and_then(|stem| stem.to_str())
        .context(crate::locale::message("sync.conflict_invalid"))?;
    let extension = original
        .extension()
        .and_then(|extension| extension.to_str());
    let sanitized_peer: String = peer
        .chars()
        .filter(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_'))
        .take(32)
        .collect();
    let sanitized_peer = if sanitized_peer.is_empty() {
        "peer"
    } else {
        &sanitized_peer
    };
    let timestamp = now();
    for attempt in 0..32 {
        let suffix = if attempt == 0 {
            String::new()
        } else {
            format!("-{attempt}")
        };
        let conflict_name = match extension {
            Some(extension) => {
                format!("{stem}.conflict-{sanitized_peer}-{timestamp}{suffix}.{extension}")
            }
            None => format!("{stem}.conflict-{sanitized_peer}-{timestamp}{suffix}"),
        };
        let conflict_path = parent.join(conflict_name);
        let conflict_relative = conflict_path.to_string_lossy().replace('\\', "/");
        let destination = target(root, &conflict_relative, false)?;
        let Some(destination_parent) = destination.parent() else {
            bail!("{}", crate::locale::message("sync.conflict_invalid"));
        };
        let mut staged = tempfile::Builder::new()
            .prefix(".ra-part-")
            .tempfile_in(destination_parent)?;
        write(staged.as_file_mut())?;
        staged.as_file().sync_all()?;
        match staged.persist_noclobber(&destination) {
            Ok(_) => return Ok(conflict_relative),
            Err(error) if error.error.kind() == std::io::ErrorKind::AlreadyExists => {
                continue;
            }
            Err(error) => return Err(error.into()),
        }
    }
    bail!("{}", crate::locale::message("sync.conflict_copy_failed"))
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
fn short_alias(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default();
    stem.rsplit_once('~').is_some_and(|(prefix, suffix)| {
        !prefix.is_empty() && !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
    })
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
    let canonical_root = root.canonicalize()?;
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
                && !short_alias(name)
                && !matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
                && !((stem.starts_with("COM") || stem.starts_with("LPT")) && stem.len() == 4),
            "unsafe file"
        );
        p.push(name);
        match fs::symlink_metadata(&p) {
            Ok(md) => {
                ensure!(!link(&md), "link");
                let canonical = p.canonicalize()?;
                ensure!(canonical.starts_with(&canonical_root), "outside root");
                let actual = canonical
                    .file_name()
                    .and_then(|name| name.to_str())
                    .context("invalid canonical name")?;
                ensure!(
                    !ignored(actual, core) && !short_alias(actual),
                    "unsafe file"
                );
                ensure!(
                    name.to_lowercase() == actual.to_lowercase(),
                    "ambiguous file name"
                );
                p.set_file_name(actual);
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
fn valid_digest(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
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
fn snapshots_dir(root: &Path, create: bool) -> Result<Option<PathBuf>> {
    let root = root.canonicalize()?;
    let snapshots = root.join(".studio-snapshots");
    if !snapshots.exists() {
        if !create {
            return Ok(None);
        }
        fs::create_dir(&snapshots)?;
    }
    let metadata = fs::symlink_metadata(&snapshots)?;
    ensure!(
        !link(&metadata) && metadata.is_dir(),
        "invalid workspace state directory"
    );
    let snapshots = snapshots.canonicalize()?;
    ensure!(
        snapshots.starts_with(&root),
        "workspace state directory outside root"
    );
    Ok(Some(snapshots))
}
fn quarantine_dir(root: &Path, queue_path: Option<&Path>, create: bool) -> Result<Option<PathBuf>> {
    let Some(queue_path) = queue_path else {
        ensure!(!create, "outbox path unavailable for quarantine");
        return Ok(None);
    };
    let workspace = root.canonicalize()?;
    let queue_parent = queue_path
        .parent()
        .context("outbox directory")?
        .canonicalize()?;
    ensure!(queue_parent.is_dir(), "invalid outbox directory");
    let external_parent = if queue_parent.starts_with(&workspace) {
        workspace
            .parent()
            .context("workspace parent unavailable for quarantine")?
            .canonicalize()?
    } else {
        queue_parent
    };
    ensure!(
        !external_parent.starts_with(&workspace),
        "quarantine must be outside the workspace"
    );
    let base = external_parent.join(".ra-studio-quarantine");
    if !base.exists() {
        if !create {
            return Ok(None);
        }
        fs::create_dir(&base)?;
    }
    let metadata = fs::symlink_metadata(&base)?;
    ensure!(
        !link(&metadata) && metadata.is_dir(),
        "invalid quarantine directory"
    );
    let base = base.canonicalize()?;
    let workspace_id = hex::encode(Sha256::digest(workspace.to_string_lossy().as_bytes()));
    let directory = base.join(workspace_id);
    if !directory.exists() {
        if !create {
            return Ok(None);
        }
        fs::create_dir(&directory)?;
    }
    let metadata = fs::symlink_metadata(&directory)?;
    ensure!(
        !link(&metadata) && metadata.is_dir(),
        "invalid quarantine directory"
    );
    let directory = directory.canonicalize()?;
    ensure!(
        !directory.starts_with(&workspace),
        "quarantine directory inside workspace"
    );
    Ok(Some(directory))
}
fn approval_paths(root: &Path, queue_path: Option<&Path>, id: &str) -> Result<(PathBuf, PathBuf)> {
    let id = Uuid::parse_str(id)?.to_string();
    let quarantine = quarantine_dir(root, queue_path, true)?.context("quarantine directory")?;
    Ok((
        quarantine.join(format!("{id}.json")),
        quarantine.join(format!("{id}.bin")),
    ))
}
fn transfer_path(root: &Path, id: &str) -> Result<PathBuf> {
    let id = Uuid::parse_str(id)?.to_string();
    let root = root.canonicalize()?;
    let snapshots = snapshots_dir(&root, true)?.context("workspace state directory")?;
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
    peer: String,
    relative_path: String,
    destination: PathBuf,
    last_activity: Instant,
    action: String,
    origin_host: String,
    sync_id: String,
    total_bytes: u64,
    total_chunks: u64,
    sha256: String,
    path: PathBuf,
    requires_approval: bool,
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct PendingApproval {
    id: String,
    relative_path: String,
    action: String,
    origin_host: String,
    sync_id: String,
    sha256: Option<String>,
    expected_local_hash: Option<String>,
    expected_exists: bool,
    size_bytes: u64,
    created_at: i64,
}
enum QuarantinedPayload<'a> {
    Bytes(&'a [u8]),
    Existing(&'a Path),
}
struct ApprovalRequest<'a> {
    relative_path: &'a str,
    action: &'a str,
    origin_host: &'a str,
    sync_id: &'a str,
    sha256: Option<String>,
    expected_local_hash: Option<String>,
    expected_exists: bool,
}
fn read_receive_only(root: &Path) -> Result<bool> {
    let Some(snapshots) = snapshots_dir(root, false)? else {
        return Ok(false);
    };
    let marker = snapshots.join(".receive-only");
    let metadata = match fs::symlink_metadata(&marker) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error.into()),
    };
    ensure!(
        !link(&metadata) && metadata.is_file() && metadata.len() <= 1,
        "invalid receive-only setting"
    );
    let mut value = Vec::new();
    fs::File::open(&marker)?.take(2).read_to_end(&mut value)?;
    ensure!(value.len() <= 1, "invalid receive-only setting");
    match value.as_slice() {
        b"1" => Ok(true),
        b"0" => Ok(false),
        _ => bail!("invalid receive-only setting"),
    }
}
fn write_receive_only(root: &Path, enabled: bool) -> Result<()> {
    let snapshots = snapshots_dir(root, true)?.context("workspace state directory")?;
    let marker = snapshots.join(".receive-only");
    if !enabled {
        match fs::symlink_metadata(&marker) {
            Ok(metadata) => {
                ensure!(
                    !link(&metadata) && metadata.is_file(),
                    "invalid receive-only setting"
                );
                fs::remove_file(marker)?;
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        return Ok(());
    }
    if let Ok(metadata) = fs::symlink_metadata(&marker) {
        ensure!(
            !link(&metadata) && metadata.is_file(),
            "invalid receive-only setting"
        );
    }
    fs::write(marker, b"1")?;
    Ok(())
}
fn load_approvals(
    root: &Path,
    queue_path: Option<&Path>,
) -> Result<HashMap<String, PendingApproval>> {
    let Some(directory) = quarantine_dir(root, queue_path, false)? else {
        return Ok(HashMap::new());
    };
    let mut approvals = HashMap::new();
    let mut total_bytes = 0u64;
    for entry in fs::read_dir(&directory)? {
        let entry = entry?;
        if entry
            .path()
            .extension()
            .is_none_or(|extension| extension != "json")
        {
            continue;
        }
        let metadata = fs::symlink_metadata(entry.path())?;
        ensure!(
            !link(&metadata) && metadata.is_file() && metadata.len() <= 8192,
            "invalid pending approval metadata"
        );
        let mut contents = Vec::new();
        fs::File::open(entry.path())?
            .take(8193)
            .read_to_end(&mut contents)?;
        ensure!(
            contents.len() <= 8192,
            "pending approval metadata too large"
        );
        let approval: PendingApproval = serde_json::from_slice(&contents)?;
        ensure!(
            Uuid::parse_str(&approval.id)?.to_string() == approval.id
                && matches!(
                    approval.action.as_str(),
                    "add" | "change" | "unlink" | "addDir" | "unlinkDir"
                )
                && approval.origin_host.encode_utf16().count() <= 255
                && approval.sync_id.encode_utf16().count() <= 128
                && approval.sha256.as_deref().is_none_or(valid_digest)
                && approval
                    .expected_local_hash
                    .as_deref()
                    .is_none_or(valid_digest),
            "invalid pending approval record"
        );
        target(root, &approval.relative_path, false)?;
        let (metadata_path, payload_path) = approval_paths(root, queue_path, &approval.id)?;
        ensure!(
            metadata_path == entry.path(),
            "pending approval metadata path mismatch"
        );
        ensure!(
            matches!(approval.action.as_str(), "add" | "change") == approval.sha256.is_some(),
            "pending approval digest does not match action"
        );
        if approval.sha256.is_some() {
            let payload_metadata = fs::symlink_metadata(&payload_path)?;
            ensure!(
                !link(&payload_metadata)
                    && payload_metadata.is_file()
                    && payload_metadata.len() <= MAX
                    && payload_metadata.len() == approval.size_bytes,
                "invalid pending approval payload"
            );
        } else {
            ensure!(approval.size_bytes == 0, "unexpected pending approval size");
        }
        total_bytes = total_bytes
            .checked_add(approval.size_bytes)
            .context("pending quarantine size overflow")?;
        ensure!(
            total_bytes <= MAX_PENDING_QUARANTINE_BYTES,
            "pending quarantine size limit reached"
        );
        ensure!(
            approvals.len() < MAX_PENDING_APPROVALS,
            "too many pending file approvals"
        );
        approvals.insert(approval.id.clone(), approval);
    }
    Ok(approvals)
}
fn approval_event(approval: &PendingApproval) -> V {
    json!({
        "type":"PENDING_FILE_APPROVAL",
        "timestamp":approval.created_at,
        "id":approval.id,
        "relativePath":approval.relative_path,
        "action":approval.action,
        "originHost":approval.origin_host
    })
}
pub struct ChunkOutcome {
    pub acknowledgement: V,
    pub sync_acknowledgement: Option<V>,
    pub conflict: Option<V>,
    pub approval: Option<V>,
    pub progress: V,
}
#[derive(Default)]
pub struct Disk {
    pub root: Option<PathBuf>,
    ignore_rules: Option<IgnoreRules>,
    known: HashMap<String, String>,
    synced: HashMap<String, String>,
    suppressed: HashMap<String, (Instant, bool)>,
    transfers: HashMap<String, PendingTransfer>,
    pending_approvals: HashMap<String, PendingApproval>,
    receive_only: bool,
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
    pub fn set(&mut self, root: Option<PathBuf>) -> Result<()> {
        let ignore_rules = root
            .as_deref()
            .map(|root| IgnoreRules::load(root, false).map(|(rules, _)| rules))
            .transpose()?;
        let receive_only = root
            .as_deref()
            .map(read_receive_only)
            .transpose()?
            .unwrap_or(false);
        let queue_path = self.queue.path.clone();
        let pending_approvals = root
            .as_deref()
            .map(|root| load_approvals(root, queue_path.as_deref()))
            .transpose()?
            .unwrap_or_default();
        self.discard_transfers(|_| true)?;
        self.root = root;
        self.ignore_rules = ignore_rules;
        self.receive_only = receive_only;
        self.known.clear();
        self.pending_approvals = pending_approvals;
        self.restore_baseline();
        self.suppressed.clear();
        Ok(())
    }
    pub fn receive_only(&self) -> bool {
        self.receive_only
    }
    pub fn set_receive_only(&mut self, enabled: bool) -> Result<()> {
        let root = self.root.as_deref().context("no folder")?;
        ensure!(self.queue.path.is_some(), "outbox path unavailable");
        write_receive_only(root, enabled)?;
        self.receive_only = enabled;
        Ok(())
    }
    pub fn pending_approvals(&self) -> Vec<V> {
        let mut approvals: Vec<_> = self.pending_approvals.values().collect();
        approvals.sort_by_key(|approval| approval.created_at);
        approvals.into_iter().map(approval_event).collect()
    }
    fn requires_approval(&self, root: &Path, relative_path: &str, target: &Path) -> Result<bool> {
        let resolved = target
            .strip_prefix(root)?
            .to_str()
            .context("invalid canonical path")?;
        Ok(self.receive_only || sensitive_path(relative_path) || sensitive_path(resolved))
    }
    fn store_approval(
        &mut self,
        request: ApprovalRequest<'_>,
        payload: Option<QuarantinedPayload<'_>>,
    ) -> Result<V> {
        if !request.sync_id.is_empty()
            && let Some(existing) = self
                .pending_approvals
                .values()
                .find(|approval| approval.sync_id == request.sync_id)
        {
            ensure!(
                existing.relative_path == request.relative_path
                    && existing.action == request.action
                    && existing.origin_host == request.origin_host
                    && existing.sha256 == request.sha256,
                "pending approval identifier reused with different content"
            );
            return Ok(approval_event(existing));
        }
        ensure!(
            self.pending_approvals.len() < MAX_PENDING_APPROVALS,
            "pending file approval limit reached"
        );
        if let Some(digest) = &request.sha256 {
            ensure!(valid_digest(digest), "invalid pending file digest");
        }
        let root = self.root.as_deref().context("no folder")?;
        let approval = PendingApproval {
            id: Uuid::new_v4().to_string(),
            relative_path: request.relative_path.to_owned(),
            action: request.action.to_owned(),
            origin_host: request.origin_host.to_owned(),
            sync_id: request.sync_id.to_owned(),
            sha256: request.sha256,
            expected_local_hash: request.expected_local_hash,
            expected_exists: request.expected_exists,
            size_bytes: match payload.as_ref() {
                Some(QuarantinedPayload::Bytes(bytes)) => bytes.len() as u64,
                Some(QuarantinedPayload::Existing(path)) => fs::metadata(path)?.len(),
                None => 0,
            },
            created_at: now(),
        };
        ensure!(approval.size_bytes <= MAX, "oversized pending file");
        let pending_bytes = self
            .pending_approvals
            .values()
            .try_fold(0u64, |total, pending| total.checked_add(pending.size_bytes))
            .context("pending quarantine size overflow")?;
        ensure!(
            pending_bytes
                .checked_add(approval.size_bytes)
                .is_some_and(|total| total <= MAX_PENDING_QUARANTINE_BYTES),
            "pending quarantine size limit reached"
        );
        let record_bytes = serde_json::to_vec(&approval)?;
        let queue_path = self.queue.path.clone();
        let (record_path, payload_path) =
            approval_paths(root, queue_path.as_deref(), &approval.id)?;
        let mut payload_source = None;
        match payload {
            Some(QuarantinedPayload::Bytes(bytes)) => {
                ensure!(bytes.len() as u64 <= MAX, "oversized pending file");
                let directory = payload_path.parent().context("quarantine directory")?;
                let mut file = tempfile::Builder::new()
                    .prefix(".ra-part-")
                    .tempfile_in(directory)?;
                file.write_all(bytes)?;
                file.as_file().sync_all()?;
                file.persist_noclobber(&payload_path)?;
            }
            Some(QuarantinedPayload::Existing(source)) => {
                validate_partial(root, source)?;
                let directory = payload_path.parent().context("quarantine directory")?;
                let mut file = tempfile::Builder::new()
                    .prefix(".ra-part-")
                    .tempfile_in(directory)?;
                std::io::copy(&mut fs::File::open(source)?, &mut file)?;
                file.as_file().sync_all()?;
                let staged_hash = hash_path(file.path())?;
                ensure!(
                    approval
                        .sha256
                        .as_deref()
                        .is_some_and(|digest| crate::vault::equal(
                            staged_hash.as_bytes(),
                            digest.as_bytes()
                        )),
                    "pending transfer changed during quarantine"
                );
                file.persist_noclobber(&payload_path)?;
                payload_source = Some(source.to_owned());
            }
            None => {}
        }
        let metadata_result = (|| -> Result<()> {
            let directory = record_path.parent().context("quarantine directory")?;
            let mut file = tempfile::Builder::new()
                .prefix(".ra-part-")
                .tempfile_in(directory)?;
            file.write_all(&record_bytes)?;
            file.as_file().sync_all()?;
            file.persist_noclobber(&record_path)?;
            Ok(())
        })();
        if let Err(error) = metadata_result {
            if payload_path.exists() {
                fs::remove_file(&payload_path)?;
            }
            return Err(error);
        }
        let event = approval_event(&approval);
        self.pending_approvals.insert(approval.id.clone(), approval);
        if let Some(source) = payload_source {
            fs::remove_file(source)?;
        }
        Ok(event)
    }
    pub fn approve_pending(&mut self, id: &str) -> Result<()> {
        let approval = self
            .pending_approvals
            .get(id)
            .context("pending approval not found")?
            .clone();
        let root = self.root.clone().context("no folder")?;
        let path = target(&root, &approval.relative_path, false)?;
        let exists = path.try_exists()?;
        ensure!(
            exists == approval.expected_exists,
            "workspace changed since approval was requested"
        );
        let current_hash =
            if exists && matches!(approval.action.as_str(), "add" | "change" | "unlink") {
                ensure!(!path.is_dir(), "expected a file");
                Some(hash_path(&path)?)
            } else {
                None
            };
        ensure!(
            same(current_hash.as_ref(), approval.expected_local_hash.as_ref()),
            "workspace changed since approval was requested"
        );
        match approval.action.as_str() {
            "add" | "change" => {
                let digest = approval
                    .sha256
                    .as_deref()
                    .context("missing pending digest")?;
                let queue_path = self.queue.path.clone();
                let (_, payload_path) = approval_paths(&root, queue_path.as_deref(), &approval.id)?;
                let metadata = fs::symlink_metadata(&payload_path)?;
                ensure!(
                    !link(&metadata) && metadata.is_file() && metadata.len() <= MAX,
                    "invalid pending payload"
                );
                ensure!(
                    crate::vault::equal(hash_path(&payload_path)?.as_bytes(), digest.as_bytes()),
                    "pending payload digest mismatch"
                );
                let parent = path.parent().context("parent")?;
                fs::create_dir_all(parent)?;
                target(&root, &approval.relative_path, false)?;
                let mut staged = tempfile::Builder::new()
                    .prefix(".ra-part-")
                    .tempfile_in(parent)?;
                std::io::copy(&mut fs::File::open(&payload_path)?, &mut staged)?;
                staged.as_file().sync_all()?;
                ensure!(
                    crate::vault::equal(hash_path(staged.path())?.as_bytes(), digest.as_bytes()),
                    "pending payload changed during approval"
                );
                target(&root, &approval.relative_path, false)?;
                if exists {
                    ensure!(
                        same(
                            Some(&hash_path(&path)?),
                            approval.expected_local_hash.as_ref()
                        ),
                        "workspace changed during approval"
                    );
                    staged.persist(&path)?;
                } else {
                    staged.persist_noclobber(&path)?;
                }
                self.known
                    .insert(approval.relative_path.clone(), digest.to_owned());
                self.synced
                    .insert(approval.relative_path.clone(), digest.to_owned());
                self.suppressed
                    .insert(approval.relative_path.clone(), (Instant::now(), false));
            }
            "unlink" => {
                if exists {
                    fs::remove_file(&path)?;
                }
                self.known.remove(&approval.relative_path);
                self.synced.remove(&approval.relative_path);
            }
            "addDir" => {
                if !exists {
                    fs::create_dir_all(&path)?;
                }
            }
            "unlinkDir" => {
                if exists {
                    ensure!(path.is_dir(), "expected a directory");
                    fs::remove_dir(&path)?;
                }
                self.known
                    .retain(|key, _| !Path::new(key).starts_with(&approval.relative_path));
                self.synced
                    .retain(|key, _| !Path::new(key).starts_with(&approval.relative_path));
            }
            _ => bail!("invalid pending action"),
        }
        self.suppressed.insert(
            approval.relative_path.clone(),
            (Instant::now(), approval.action == "addDir"),
        );
        self.save_baseline()?;
        self.remove_approval(&root, &approval)?;
        self.pending_approvals.remove(id);
        Ok(())
    }
    pub fn reject_pending(&mut self, id: &str) -> Result<()> {
        let approval = self
            .pending_approvals
            .get(id)
            .context("pending approval not found")?
            .clone();
        let root = self.root.clone().context("no folder")?;
        self.remove_approval(&root, &approval)?;
        self.pending_approvals.remove(id);
        Ok(())
    }
    fn remove_approval(&self, root: &Path, approval: &PendingApproval) -> Result<()> {
        let (record_path, payload_path) =
            approval_paths(root, self.queue.path.as_deref(), &approval.id)?;
        for path in [record_path, payload_path] {
            match fs::symlink_metadata(&path) {
                Ok(metadata) => {
                    ensure!(
                        !link(&metadata) && metadata.is_file(),
                        "invalid pending approval file"
                    );
                    fs::remove_file(path)?;
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(())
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
        if self
            .ignore_rules
            .as_ref()
            .and_then(|rules| rules.reason(&path, path.is_dir()))
            .is_some()
            || (path.is_file() && fs::metadata(&path)?.len() > MAX)
        {
            self.queue.events.remove(event_index);
            self.queue.record(QueueOp::Ack {
                workspace: root.to_path_buf(),
                peer_id: id.to_owned(),
                sync_id: text(&message, "syncId").to_owned(),
            });
            return Ok(None);
        }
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
        if self.receive_only
            || is_conflict_copy_path(rel)
            || self
                .ignore_rules
                .as_ref()
                .and_then(|rules| rules.reason(&root.join(rel), false))
                .is_some()
        {
            return Ok(None);
        }
        self.suppressed
            .retain(|_, (at, _)| at.elapsed() < Duration::from_millis(2500));
        let p = target(root, rel, false)?;
        if p.is_file() && fs::metadata(&p)?.len() > MAX {
            return Ok(None);
        }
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
        if is_ignore_file(rel) {
            self.ignore_rules = Some(IgnoreRules::load(root, false)?.0);
        }
        Ok(Some(m))
    }
    pub fn apply(&mut self, peer: &str, m: &V) -> Result<Option<V>> {
        let root = self.root.clone().context("no folder")?;
        let root = root.as_path();
        let rel = text(m, "relativePath");
        ensure!(
            !is_conflict_copy_path(rel),
            "conflict copies cannot be synchronized"
        );
        let p = target(root, rel, false)?;
        let action = text(m, "action");
        let requires_approval = self.requires_approval(root, rel, &p)?;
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
                    Some(hash_path(&p)?)
                } else {
                    None
                };
                if !same(local.as_ref(), Some(&h)) {
                    if !same(local.as_ref(), self.synced.get(rel))
                        && !requires_approval
                        && !self.receive_only
                    {
                        let conflict_path =
                            preserve_conflict(root, rel, text(m, "originHost"), |file| {
                                file.write_all(b.as_slice())?;
                                Ok(())
                            })?;
                        return Ok(Some(json!({
                            "type":"SYNC_CONFLICT_EVENT",
                            "timestamp":now(),
                            "detectedAt":now(),
                            "relativePath":rel,
                            "originHost":m["originHost"],
                            "syncId":text(m, "syncId"),
                            "localHash":local.unwrap_or_default(),
                            "remoteHash":h,
                            "conflictPath":conflict_path,
                            "resolutionAvailable":!text(m, "syncId").is_empty()
                        })));
                    }
                    if requires_approval {
                        return Ok(Some(self.store_approval(
                            ApprovalRequest {
                                relative_path: rel,
                                action,
                                origin_host: text(m, "originHost"),
                                sync_id: text(m, "syncId"),
                                sha256: Some(h),
                                expected_local_hash: local.clone(),
                                expected_exists: local.is_some(),
                            },
                            Some(QuarantinedPayload::Bytes(b.as_slice())),
                        )?));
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
            "addDir" => {
                if requires_approval && !p.try_exists()? {
                    return Ok(Some(self.store_approval(
                        ApprovalRequest {
                            relative_path: rel,
                            action,
                            origin_host: text(m, "originHost"),
                            sync_id: text(m, "syncId"),
                            sha256: None,
                            expected_local_hash: None,
                            expected_exists: false,
                        },
                        None,
                    )?));
                }
                fs::create_dir_all(&p)?;
            }
            "unlink" | "unlinkDir" => {
                let destination = p.to_string_lossy().to_lowercase();
                self.discard_transfers(|transfer| {
                    let pending = transfer.destination.to_string_lossy().to_lowercase();
                    transfer.peer == peer
                        && (pending == destination
                            || (action == "unlinkDir"
                                && Path::new(&pending).starts_with(Path::new(&destination))))
                })?;
                if p.try_exists()? {
                    if action == "unlink" {
                        let current = hash_path(&p)?;
                        if requires_approval {
                            return Ok(Some(self.store_approval(
                                ApprovalRequest {
                                    relative_path: rel,
                                    action,
                                    origin_host: text(m, "originHost"),
                                    sync_id: text(m, "syncId"),
                                    sha256: None,
                                    expected_local_hash: Some(current),
                                    expected_exists: true,
                                },
                                None,
                            )?));
                        }
                        ensure!(
                            same(Some(&current), self.synced.get(rel)),
                            "local changes protected"
                        );
                        fs::remove_file(&p)?
                    } else {
                        if requires_approval {
                            return Ok(Some(self.store_approval(
                                ApprovalRequest {
                                    relative_path: rel,
                                    action,
                                    origin_host: text(m, "originHost"),
                                    sync_id: text(m, "syncId"),
                                    sha256: None,
                                    expected_local_hash: None,
                                    expected_exists: true,
                                },
                                None,
                            )?));
                        }
                        fs::remove_dir(&p)?
                    }
                }
                self.known.retain(|k, _| !Path::new(k).starts_with(rel));
                self.synced.retain(|k, _| !Path::new(k).starts_with(rel));
            }
            _ => bail!("action"),
        }
        if is_ignore_file(rel) {
            self.ignore_rules = Some(IgnoreRules::load(root, false)?.0);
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
    pub fn resolve_conflict(
        &mut self,
        relative_path: &str,
        conflict_path: &str,
        expected_local_hash: &str,
        expected_remote_hash: &str,
        resolution: &str,
        host: &str,
    ) -> Result<Option<V>> {
        let root = self.root.clone().context("no folder")?;
        ensure!(
            matches!(resolution, "keep-local" | "accept-remote"),
            "{}",
            crate::locale::message("sync.conflict_invalid")
        );
        ensure!(
            is_conflict_copy_path(conflict_path)
                && !is_conflict_copy_path(relative_path)
                && Path::new(relative_path).parent() == Path::new(conflict_path).parent(),
            "{}",
            crate::locale::message("sync.conflict_invalid")
        );
        ensure!(
            expected_remote_hash.len() == 64
                && expected_remote_hash
                    .bytes()
                    .all(|byte| byte.is_ascii_hexdigit())
                && (expected_local_hash.is_empty()
                    || (expected_local_hash.len() == 64
                        && expected_local_hash
                            .bytes()
                            .all(|byte| byte.is_ascii_hexdigit()))),
            "{}",
            crate::locale::message("sync.conflict_invalid")
        );
        let destination = target(&root, relative_path, false)?;
        let conflict = target(&root, conflict_path, false)?;
        ensure!(
            conflict.is_file(),
            "{}",
            crate::locale::message("sync.conflict_unavailable")
        );
        let current_local_hash = if destination.try_exists()? {
            Some(hash_path(&destination)?)
        } else {
            None
        };
        let expected_local =
            (!expected_local_hash.is_empty()).then(|| expected_local_hash.to_owned());
        ensure!(
            same(current_local_hash.as_ref(), expected_local.as_ref()),
            "{}",
            crate::locale::message("sync.conflict_changed")
        );
        ensure!(
            crate::vault::equal(
                hash_path(&conflict)?.as_bytes(),
                expected_remote_hash.as_bytes()
            ),
            "{}",
            crate::locale::message("sync.conflict_changed")
        );
        if resolution == "accept-remote" {
            let parent = destination.parent().context("parent")?;
            fs::create_dir_all(parent)?;
            let mut staged = tempfile::Builder::new()
                .prefix(".ra-part-")
                .tempfile_in(parent)?;
            let mut source = fs::File::open(&conflict)?;
            std::io::copy(&mut source, &mut staged)?;
            staged.as_file().sync_all()?;
            let current = if destination.try_exists()? {
                Some(hash_path(&destination)?)
            } else {
                None
            };
            ensure!(
                same(current.as_ref(), expected_local.as_ref()),
                "{}",
                crate::locale::message("sync.conflict_changed")
            );
            ensure!(
                crate::vault::equal(
                    hash_path(staged.path())?.as_bytes(),
                    expected_remote_hash.as_bytes()
                ),
                "{}",
                crate::locale::message("sync.conflict_changed")
            );
            target(&root, relative_path, false)?;
            if current.is_some() {
                staged.persist(&destination)?;
            } else {
                staged.persist_noclobber(&destination)?;
            }
            self.known
                .insert(relative_path.into(), expected_remote_hash.into());
            self.synced
                .insert(relative_path.into(), expected_remote_hash.into());
            self.suppressed
                .insert(relative_path.into(), (Instant::now(), false));
            self.save_baseline()?;
            Ok(None)
        } else {
            ensure!(
                !self.receive_only,
                "{}",
                crate::locale::message("sync.conflict_receive_only")
            );
            self.known.remove(relative_path);
            self.suppressed.remove(relative_path);
            self.local(
                relative_path,
                if destination.try_exists()? {
                    "change"
                } else {
                    "unlink"
                },
                host,
            )
        }
    }
    fn remove_transfer(&mut self, id: &str) -> Result<()> {
        let Some(transfer) = self.transfers.remove(id) else {
            return Ok(());
        };
        let root = self.root.as_deref().context("no folder")?;
        if transfer.path.try_exists()? {
            validate_partial(root, &transfer.path)?;
            fs::remove_file(&transfer.path)?;
        }
        Ok(())
    }
    fn discard_transfers(&mut self, predicate: impl Fn(&PendingTransfer) -> bool) -> Result<()> {
        let ids: Vec<_> = self
            .transfers
            .iter()
            .filter(|(_, transfer)| predicate(transfer))
            .map(|(id, _)| id.clone())
            .collect();
        let mut result = Ok(());
        for id in ids {
            result = result.and(self.remove_transfer(&id));
        }
        result
    }
    pub(super) fn shutdown_transfers(&mut self) -> Result<()> {
        self.discard_transfers(|_| true)
    }
    pub(super) fn abort_chunk(&mut self, peer: &str, transfer_id: &str) -> Result<()> {
        let id = Uuid::parse_str(transfer_id)?.to_string();
        if self
            .transfers
            .get(&id)
            .is_some_and(|transfer| transfer.peer == peer)
        {
            self.remove_transfer(&id)?;
        }
        Ok(())
    }
    pub(super) fn next_transfer_expiry(&self) -> Option<Instant> {
        self.transfers
            .values()
            .map(|transfer| transfer.last_activity + CHUNK_IDLE_TIMEOUT)
            .min()
    }
    pub(super) fn expire_transfers(&mut self, now: Instant) -> Result<()> {
        self.discard_transfers(|transfer| transfer.last_activity + CHUNK_IDLE_TIMEOUT <= now)
    }
    pub fn apply_chunk(&mut self, peer: &str, m: &V) -> Result<ChunkOutcome> {
        let root = self.root.clone().context("no folder")?;
        let id = Uuid::parse_str(text(m, "transferId"))?.to_string();
        if self
            .next_transfer_expiry()
            .is_some_and(|deadline| deadline <= Instant::now())
        {
            self.expire_transfers(Instant::now())?;
        }
        ensure!(
            self.transfers
                .get(&id)
                .is_none_or(|transfer| transfer.peer == peer),
            "transfer belongs to a different peer"
        );
        match text(m, "phase") {
            "begin" => {
                let relative_path = text(m, "relativePath").to_owned();
                ensure!(
                    !is_conflict_copy_path(&relative_path),
                    "conflict copies cannot be synchronized"
                );
                let target_path = target(&root, &relative_path, false)?;
                ensure!(!target_path.is_dir(), "cannot replace a directory");
                let total_bytes = m["totalBytes"].as_u64().context("missing total bytes")?;
                let total_chunks = m["totalChunks"].as_u64().context("missing total chunks")?;
                let expected_hash = text(m, "sha256").to_owned();
                let requires_approval =
                    self.requires_approval(&root, &relative_path, &target_path)?;
                if let Some(approval) = self
                    .pending_approvals
                    .values()
                    .find(|approval| approval.sync_id == text(m, "syncId"))
                {
                    ensure!(
                        approval.relative_path == relative_path
                            && approval.action == text(m, "action")
                            && approval.origin_host == text(m, "originHost")
                            && approval.sha256.as_deref() == Some(expected_hash.as_str()),
                        "pending transfer identifier reused with different content"
                    );
                    let approval = approval_event(approval);
                    self.remove_transfer(&id)?;
                    return Ok(ChunkOutcome {
                        acknowledgement: json!({"type":"FILE_CHUNK_ACK","timestamp":now(),"transferId":id,"nextOffset":total_bytes,"complete":true}),
                        sync_acknowledgement: Some(
                            json!({"type":"SYNC_ACK","timestamp":now(),"syncId":text(m,"syncId"),"hash":expected_hash}),
                        ),
                        conflict: None,
                        approval: Some(approval),
                        progress: transfer_progress(
                            &id,
                            &relative_path,
                            "inbound",
                            total_bytes,
                            total_bytes,
                        ),
                    });
                }
                let current_hash = if target_path.try_exists()? {
                    Some(hash_path(&target_path)?)
                } else {
                    None
                };
                if same(current_hash.as_ref(), Some(&expected_hash)) {
                    self.remove_transfer(&id)?;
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
                        approval: None,
                        progress: transfer_progress(
                            &id,
                            &relative_path,
                            "inbound",
                            total_bytes,
                            total_bytes,
                        ),
                    });
                }
                let pending = PendingTransfer {
                    peer: peer.to_owned(),
                    relative_path,
                    destination: target_path,
                    last_activity: Instant::now(),
                    action: text(m, "action").to_owned(),
                    origin_host: text(m, "originHost").to_owned(),
                    sync_id: text(m, "syncId").to_owned(),
                    total_bytes,
                    total_chunks,
                    sha256: expected_hash,
                    path: transfer_path(&root, &id)?,
                    requires_approval,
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
                let current = self
                    .transfers
                    .get_mut(&id)
                    .context("transfer state missing")?;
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
                current.last_activity = Instant::now();
                Ok(ChunkOutcome {
                    acknowledgement: json!({"type":"FILE_CHUNK_ACK","timestamp":now(),"transferId":id,"nextOffset":next_offset}),
                    sync_acknowledgement: None,
                    conflict: None,
                    approval: None,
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
                self.transfers
                    .get_mut(&id)
                    .context("unknown transfer")?
                    .last_activity = Instant::now();
                Ok(ChunkOutcome {
                    acknowledgement: json!({"type":"FILE_CHUNK_ACK","timestamp":now(),"transferId":id,"nextOffset":next_offset}),
                    sync_acknowledgement: None,
                    conflict: None,
                    approval: None,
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
                let requires_approval = transfer.requires_approval
                    || self.requires_approval(&root, &transfer.relative_path, &target_path)?;
                let conflict = if !same(current_hash.as_ref(), Some(&transfer.sha256))
                    && !same(
                        current_hash.as_ref(),
                        self.synced.get(&transfer.relative_path),
                    )
                    && !requires_approval
                {
                    let conflict_path = preserve_conflict(
                        &root,
                        &transfer.relative_path,
                        &transfer.origin_host,
                        |file| {
                            let mut source = fs::File::open(&transfer.path)?;
                            std::io::copy(&mut source, file)?;
                            Ok(())
                        },
                    )?;
                    Some(json!({
                        "type":"SYNC_CONFLICT_EVENT",
                        "timestamp":now(),
                        "detectedAt":now(),
                        "relativePath":transfer.relative_path,
                        "originHost":transfer.origin_host,
                        "syncId":transfer.sync_id,
                        "localHash":current_hash.as_deref().unwrap_or_default(),
                        "remoteHash":transfer.sha256,
                        "conflictPath":conflict_path,
                        "resolutionAvailable":true
                    }))
                } else {
                    None
                };
                let mut approval = None;
                if conflict.is_none()
                    && !same(current_hash.as_ref(), Some(&transfer.sha256))
                    && requires_approval
                {
                    approval = Some(self.store_approval(
                        ApprovalRequest {
                            relative_path: &transfer.relative_path,
                            action: &transfer.action,
                            origin_host: &transfer.origin_host,
                            sync_id: &transfer.sync_id,
                            sha256: Some(transfer.sha256.clone()),
                            expected_local_hash: current_hash.clone(),
                            expected_exists: current_hash.is_some(),
                        },
                        Some(QuarantinedPayload::Existing(&transfer.path)),
                    )?);
                } else if conflict.is_none() && !same(current_hash.as_ref(), Some(&transfer.sha256))
                {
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
                if transfer.path.try_exists()? {
                    fs::remove_file(&transfer.path)?;
                }
                let sync_acknowledgement = if conflict.is_none() {
                    if approval.is_none() {
                        self.known
                            .insert(transfer.relative_path.clone(), transfer.sha256.clone());
                        self.synced
                            .insert(transfer.relative_path.clone(), transfer.sha256.clone());
                        self.save_baseline()?;
                        self.suppressed
                            .insert(transfer.relative_path.clone(), (Instant::now(), false));
                    }
                    Some(
                        json!({"type":"SYNC_ACK","timestamp":now(),"syncId":transfer.sync_id,"hash":transfer.sha256}),
                    )
                } else {
                    None
                };
                Ok(ChunkOutcome {
                    acknowledgement: json!({"type":"FILE_CHUNK_ACK","timestamp":now(),"transferId":id,"nextOffset":transfer.total_bytes,"complete":true}),
                    sync_acknowledgement,
                    conflict,
                    approval,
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
struct WatchState {
    rules: IgnoreRules,
    skipped: HashMap<String, SkipReason>,
}
pub struct Watch {
    pub root: PathBuf,
    pub rx: tokio::sync::mpsc::Receiver<Change>,
    state: Arc<Mutex<WatchState>>,
    _handle: notify::RecommendedWatcher,
}
impl Watch {
    pub fn start(root: PathBuf, core: bool) -> Result<Self> {
        let root = std::path::absolute(root)?;
        ensure!(
            root.is_dir() && !link(&fs::symlink_metadata(&root)?),
            "invalid folder"
        );
        let (rules, skipped) = IgnoreRules::load(&root, core)?;
        let state = Arc::new(Mutex::new(WatchState { rules, skipped }));
        let callback_state = state.clone();
        let dir = root.clone();
        let (tx, rx) = tokio::sync::mpsc::channel(4096);
        let mut watcher = notify::recommended_watcher(move |e: notify::Result<notify::Event>| {
            let Ok(event) = e else { return };
            for (i, p) in event.paths.iter().enumerate() {
                let Ok(rel) = p.strip_prefix(&dir) else {
                    continue;
                };
                let relative = rel.to_string_lossy().replace('\\', "/");
                if is_ignore_file(&relative) {
                    match IgnoreRules::load(&dir, core) {
                        Ok((rules, skipped)) => {
                            let mut state = match callback_state.lock() {
                                Ok(state) => state,
                                Err(_) => {
                                    let _ = tx.blocking_send((relative, "ignore-error"));
                                    continue;
                                }
                            };
                            let previous =
                                std::mem::replace(&mut *state, WatchState { rules, skipped });
                            let current_rules = &state.rules;
                            let mut unskipped = Vec::new();
                            for path in previous.skipped.keys() {
                                if state.skipped.contains_key(path) {
                                    continue;
                                }
                                let full_path = dir.join(path);
                                let Ok(metadata) = fs::symlink_metadata(&full_path) else {
                                    continue;
                                };
                                if link(&metadata) {
                                    continue;
                                }
                                if current_rules
                                    .reason(&full_path, metadata.is_dir())
                                    .is_none()
                                    && (!metadata.is_file() || metadata.len() <= MAX)
                                {
                                    if metadata.is_dir() {
                                        for entry in walkdir::WalkDir::new(&full_path)
                                            .follow_links(false)
                                            .into_iter()
                                            .filter_entry(|entry| {
                                                current_rules
                                                    .reason(
                                                        entry.path(),
                                                        entry.file_type().is_dir(),
                                                    )
                                                    .is_none()
                                            })
                                        {
                                            let Ok(entry) = entry else { continue };
                                            if entry.file_type().is_file()
                                                && fs::metadata(entry.path())
                                                    .is_ok_and(|metadata| metadata.len() <= MAX)
                                                && let Ok(path) = entry.path().strip_prefix(&dir)
                                            {
                                                unskipped.push(
                                                    path.to_string_lossy().replace('\\', "/"),
                                                );
                                            }
                                        }
                                    } else {
                                        unskipped.push(path.clone());
                                    }
                                }
                            }
                            drop(state);
                            let _ = tx.blocking_send((String::new(), "refresh-skipped"));
                            for path in unskipped {
                                let _ = tx.blocking_send((path, "change"));
                            }
                        }
                        Err(_) => {
                            let _ = tx.blocking_send((relative, "ignore-error"));
                            continue;
                        }
                    }
                }
                let mut state = match callback_state.lock() {
                    Ok(state) => state,
                    Err(_) => {
                        let _ = tx.blocking_send((relative, "ignore-error"));
                        continue;
                    }
                };
                let mut skipped_events = Vec::new();
                let mut skip_file_event = false;
                if !p.exists() {
                    let removed: Vec<_> = state
                        .skipped
                        .keys()
                        .filter(|path| {
                            *path == &relative
                                || path
                                    .strip_prefix(&relative)
                                    .is_some_and(|suffix| suffix.starts_with('/'))
                        })
                        .cloned()
                        .collect();
                    for path in removed {
                        state.skipped.remove(&path);
                        skipped_events.push((path, "unskip"));
                    }
                } else if let Ok(metadata) = fs::symlink_metadata(p)
                    && !link(&metadata)
                {
                    if let Some((path, reason)) = state.rules.reason(p, metadata.is_dir()) {
                        if reason.key().is_some() && state.skipped.get(&path) != Some(&reason) {
                            state.skipped.insert(path.clone(), reason);
                            if let Some(key) = reason.key() {
                                skipped_events.push((
                                    path,
                                    if key == "size" {
                                        "skip-size"
                                    } else {
                                        "skip-ignore"
                                    },
                                ));
                            }
                        }
                        skip_file_event = true;
                    } else if metadata.is_file() && metadata.len() > MAX {
                        if state.skipped.get(&relative) != Some(&SkipReason::SizeLimit) {
                            state
                                .skipped
                                .insert(relative.clone(), SkipReason::SizeLimit);
                            skipped_events.push((relative.clone(), "skip-size"));
                        }
                        skip_file_event = true;
                    } else if state.skipped.remove(&relative).is_some() {
                        skipped_events.push((relative.clone(), "unskip"));
                    }
                }
                drop(state);
                for (path, action) in skipped_events {
                    let _ = tx.blocking_send((path, action));
                }
                if skip_file_event {
                    continue;
                }
                if !p.exists() && matches!(event.kind, EventKind::Remove(_)) {
                    let action = match event.kind {
                        EventKind::Remove(notify::event::RemoveKind::Folder) if !core => {
                            "unlinkDir"
                        }
                        EventKind::Remove(_) => "unlink",
                        _ => continue,
                    };
                    let _ = tx.blocking_send((relative, action));
                    continue;
                }
                match fs::symlink_metadata(p) {
                    Ok(metadata) if !link(&metadata) => {}
                    _ => continue,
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
                let _ = tx.blocking_send((relative, action));
            }
        })?;
        watcher.watch(&root, RecursiveMode::Recursive)?;
        Ok(Self {
            _handle: watcher,
            root,
            rx,
            state,
        })
    }
    pub fn skipped_files(&self) -> Result<Vec<V>> {
        let state = self
            .state
            .lock()
            .map_err(|_| anyhow::anyhow!("skipped-file state is unavailable"))?;
        let mut skipped: Vec<_> = state
            .skipped
            .iter()
            .filter_map(|(path, reason)| {
                reason
                    .key()
                    .map(|reason| json!({"relativePath":path,"reason":reason}))
            })
            .collect();
        skipped.sort_by_key(|event| text(event, "relativePath").to_owned());
        Ok(skipped)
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
pub fn snapshot(
    root: &Path,
    profile: Option<&Path>,
    key: Option<crate::sealed::DataKey>,
    recovery_key: Option<crate::recovery::RecoveryKey>,
    retention_count: usize,
    retention_bytes: u64,
) -> Result<V> {
    ensure!(root.is_dir(), "missing folder");
    let appdata = PathBuf::from(std::env::var_os("APPDATA").context("APPDATA")?);
    let canonical_root = root.canonicalize()?;
    let workspace_id = hex::encode(Sha256::digest(
        canonical_root
            .to_string_lossy()
            .to_ascii_lowercase()
            .as_bytes(),
    ));
    let profile = profile.filter(|dir| {
        dir.parent()
            .and_then(Path::file_name)
            .is_some_and(|name| name == "profiles")
    });
    let out = profile
        .map_or_else(|| appdata.join("RA-Studio-Rust"), Path::to_path_buf)
        .join("snapshots")
        .join(workspace_id);
    fs::create_dir_all(&out)?;
    ensure!(!link(&fs::symlink_metadata(&out)?), "unsafe destination");
    crate::vault::secure_dir(&out)?;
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
    let mut zip = zip::ZipWriter::new_stream(crate::archive::Writer::new_with_recovery(
        fs::File::create_new(&path)?,
        key.as_ref(),
        recovery_key.as_ref(),
    )?);
    drop(key);
    drop(recovery_key);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .compression_level(Some(6));
    let (ignore_rules, _) = IgnoreRules::load(root, false)?;
    for e in walkdir::WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            e.depth() == 0
                || ignore_rules
                    .reason(e.path(), e.file_type().is_dir())
                    .is_none()
        })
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
    ensure!(
        size <= retention_bytes,
        "snapshot exceeds the configured retention size limit"
    );
    let dest = out.join(&file);
    fs::rename(path, &dest)?;
    let pruned = prune_snapshots(&out, retention_count.clamp(1, 100), retention_bytes)?;
    Ok(
        json!({"type":"SNAPSHOT_RESULT","success":true,"fileName":file,"filePath":dest,"sizeBytes":size,"timestamp":now(),"prunedFiles":pruned}),
    )
}

fn prune_snapshots(directory: &Path, max_count: usize, max_bytes: u64) -> Result<Vec<PathBuf>> {
    let mut snapshots = Vec::new();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if !entry.file_type()?.is_file()
            || !entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.ends_with(".zip.enc"))
        {
            continue;
        }
        let metadata = entry.metadata()?;
        snapshots.push((entry.path(), metadata.len(), metadata.modified()?));
    }
    snapshots.sort_by_key(|(_, _, modified)| *modified);
    let mut total = snapshots.iter().try_fold(0u64, |total, (_, size, _)| {
        total.checked_add(*size).context("snapshot size overflow")
    })?;
    let mut pruned = Vec::new();
    while snapshots.len() > max_count || total > max_bytes {
        let Some((path, size, _)) = snapshots.first() else {
            break;
        };
        fs::remove_file(path)?;
        pruned.push(path.clone());
        total = total.saturating_sub(*size);
        snapshots.remove(0);
    }
    Ok(pruned)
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
