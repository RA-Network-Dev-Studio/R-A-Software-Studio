use super::protocol::*;
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use notify::{EventKind, RecursiveMode, Watcher, event::ModifyKind};
use serde_json::{Value as V, json};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    io::{Read, Write},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use uuid::Uuid;
const MAX: u64 = 15 * 1024 * 1024;
const MAX_SNAPSHOT_FILES: usize = 100_000;
const MAX_SNAPSHOT_BYTES: u64 = 2 * 1024 * 1024 * 1024;

pub(crate) fn snapshot_budget(files: usize, total: u64, next: u64) -> bool {
    files < MAX_SNAPSHOT_FILES
        && next <= MAX_SNAPSHOT_BYTES
        && total.checked_add(next).is_some_and(|sum| sum <= MAX_SNAPSHOT_BYTES)
}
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
    let mut options = fs::OpenOptions::new();
    options.read(true).custom_flags(0x0020_0000); // FILE_FLAG_OPEN_REPARSE_POINT
    let f = options.open(p)?;
    let before = f.metadata()?;
    ensure!(
        before.is_file() && before.file_attributes() & 0x400 == 0 && before.len() <= MAX,
        "oversized or reparse-point file"
    );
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
#[derive(Default)]
pub struct Disk {
    pub root: Option<PathBuf>,
    known: HashMap<String, String>,
    synced: HashMap<String, String>,
    suppressed: HashMap<String, Instant>,
    pub queue: Queue,
}
#[derive(Default)]
pub struct Queue {
    path: Option<PathBuf>,
    bindings: HashMap<PathBuf, String>,
    events: Vec<V>,
}
impl Queue {
    pub fn load(path: PathBuf) -> Result<Self> {
        let mut q = Self {
            path: Some(path.clone()),
            ..Default::default()
        };
        if !path.try_exists()? {
            return Ok(q);
        }
        let v: V = serde_json::from_slice(&crate::vault::read(&path, crate::vault::QUEUE, true)?)?;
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
                q.events.push(e.clone())
            }
        }
        Ok(q)
    }
    fn save(&self) -> Result<()> {
        let path = self.path.as_deref().context("outbox unavailable")?;
        let bindings: Vec<_> = self.bindings.iter().collect();
        #[derive(serde::Serialize)]
        struct Out<'a> {
            workspaces: Vec<(&'a PathBuf, &'a String)>,
            events: &'a [V],
        }
        crate::vault::save(
            path,
            crate::vault::QUEUE,
            serde_json::to_vec(&Out {
                workspaces: bindings,
                events: &self.events,
            })?,
        )
    }
}
impl Disk {
    pub fn set(&mut self, root: Option<PathBuf>) {
        self.root = root;
        self.known.clear();
        self.synced.clear();
        self.suppressed.clear()
    }
    pub fn bind(&mut self, id: &str) -> Result<()> {
        if let Some(root) = &self.root
            && !id.is_empty()
            && self.queue.bindings.get(root).is_none_or(|b| b != id)
        {
            self.queue.bindings.insert(root.clone(), id.into());
            self.queue.save()?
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
    pub fn ack(&mut self, id: &str, sync: &str) -> Result<()> {
        if let Some(i) = self.queue.events.iter().position(|e| {
            self.root.as_deref() == Some(Path::new(text(e, "workspace")))
                && e["peerId"] == id
                && e["message"]["syncId"] == sync
        }) {
            let e = self.queue.events.remove(i);
            let m = &e["message"];
            let rel = text(m, "relativePath");
            if let Some(h) = self.known.get(rel) {
                if crate::vault::equal(text(m, "hash").as_bytes(), h.as_bytes()) {
                    self.synced.insert(rel.into(), h.clone());
                }
            } else if m["action"] == "unlink" {
                self.synced.remove(rel);
            }
            self.queue.save()?
        }
        Ok(())
    }
    pub fn local(&mut self, rel: &str, action: &str, host: &str) -> Result<Option<V>> {
        let root = self.root.as_deref().context("no folder")?;
        self.suppressed
            .retain(|_, at| at.elapsed() < Duration::from_millis(2500));
        if self
            .suppressed
            .keys()
            .any(|p| Path::new(rel).starts_with(p))
        {
            return Ok(None);
        }
        let p = target(root, rel, false)?;
        let mut m = json!({"type":"FILE_SYNC_EVENT","timestamp":now(),"syncId":Uuid::new_v4().to_string(),"originHost":host,"relativePath":rel,"action":action,"direction":"outbound"});
        if p.is_dir() {
            m["action"] = json!("addDir")
        } else if p.try_exists()? {
            let data = zeroize::Zeroizing::new(bytes(&p)?);
            let h = hash(&data);
            if same(self.known.get(rel), Some(&h)) {
                return Ok(None);
            }
            if action != "add" {
                m["action"] = json!("change")
            }
            m["hash"] = json!(h);
            m["contentBase64"] = json!(STANDARD.encode(data.as_slice()));
            self.known.insert(rel.into(), h);
        } else {
            self.known.remove(rel);
            if action != "unlinkDir" {
                m["action"] = json!("unlink")
            }
        }
        if let Some(id) = self.queue.bindings.get(root) {
            self.queue
                .events
                .push(json!({"workspace":root,"peerId":id,"message":m}));
            self.queue.save()?;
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
            "addDir" => {
                target(root, rel, false)?;
                fs::create_dir_all(&p)?;
                target(root, rel, false)?;
            }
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
        self.suppressed.insert(rel.into(), Instant::now());
        Ok(None)
    }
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
pub fn snapshot(root: &Path) -> Result<V> {
    ensure!(
        root.is_dir() && !link(&fs::symlink_metadata(root)?),
        "missing or unsafe folder"
    );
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
    let mut zip =
        zip::ZipWriter::new_stream(crate::archive::Writer::new(fs::File::create_new(&path)?)?);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .compression_level(Some(6));
    let mut file_count = 0usize;
    let mut total_bytes = 0u64;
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
            let size = e.metadata()?.len();
            ensure!(
                snapshot_budget(file_count, total_bytes, size),
                "snapshot exceeds file-count or total-size limit"
            );
            file_count += 1;
            total_bytes += size;
            zip.start_file(rel, opts)?;
            let input = fs::File::open(e.path())?;
            ensure!(
                input.metadata()?.len() == size,
                "file changed before snapshot read"
            );
            let copied = std::io::copy(&mut input.take(size), &mut zip)?;
            ensure!(copied == size, "file changed during snapshot");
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
