pub(crate) mod channel;
pub(crate) mod files;
mod network;
pub(crate) use network::scan as inspect_tailnet;
pub mod protocol;
#[cfg(test)]
mod tests;
use anyhow::{Context, Result, ensure};
use files::{Disk, Queue, Watch};
use protocol::*;
use serde_json::{Value as V, json};
use std::{
    collections::{HashMap, VecDeque},
    net::SocketAddr,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{sync::mpsc, task::block_in_place};
use uuid::Uuid;
pub(crate) const VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));
fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}
fn error(e: impl ToString) -> V {
    json!({"type":"ENGINE_ERROR","timestamp":now(),"message":e.to_string()})
}
fn join_failure(task: &str, failure: tokio::task::JoinError) -> anyhow::Error {
    if failure.is_panic() {
        anyhow::anyhow!("{task} task panicked")
    } else {
        anyhow::anyhow!("{task} task was cancelled")
    }
}
type Tx = mpsc::Sender<Event>;
#[derive(Clone, Copy, Debug, Default)]
struct FilePolicy {
    generation: u64,
    paused: bool,
}
impl FilePolicy {
    fn allows(self, generation: u64) -> bool {
        !self.paused && self.generation == generation
    }
}
#[derive(Debug)]
struct QueuedFile {
    generation: u64,
    message: Arc<V>,
}
#[derive(Debug)]
struct Client {
    control: mpsc::Sender<Arc<V>>,
    files: mpsc::Sender<QueuedFile>,
    file_policy: tokio::sync::watch::Sender<FilePolicy>,
}
struct ClientOutput {
    control: mpsc::Receiver<Arc<V>>,
    files: mpsc::Receiver<QueuedFile>,
    file_policy: tokio::sync::watch::Receiver<FilePolicy>,
}
impl Client {
    fn channel(capacity: usize) -> (Self, ClientOutput) {
        let (control, control_rx) = mpsc::channel(capacity);
        let (files, files_rx) = mpsc::channel(capacity);
        let (file_policy, policy_rx) = tokio::sync::watch::channel(FilePolicy::default());
        (
            Self {
                control,
                files,
                file_policy,
            },
            ClientOutput {
                control: control_rx,
                files: files_rx,
                file_policy: policy_rx,
            },
        )
    }
    fn pause_files(&self, paused: bool) {
        self.file_policy.send_if_modified(|policy| {
            if policy.paused == paused {
                return false;
            }
            policy.generation = policy.generation.wrapping_add(1);
            policy.paused = paused;
            true
        });
    }
    fn try_send(&self, message: Arc<V>) -> bool {
        if text(&message, "type") == "FILE_SYNC_EVENT" {
            let policy = *self.file_policy.borrow();
            !policy.paused
                && self
                    .files
                    .try_send(QueuedFile {
                        generation: policy.generation,
                        message,
                    })
                    .is_ok()
        } else {
            self.control.try_send(message).is_ok()
        }
    }
    fn is_closed(&self) -> bool {
        self.control.is_closed()
    }
}
const MAX_PAIRING_QUEUE: usize = 16;
const PAIRING_BACKOFF_MS: u64 = 1000;
const MAX_PAIRING_BACKOFF_MS: u64 = 60000;
#[derive(PartialEq, Clone, Copy, Debug)]
enum Role {
    Core,
    Ui,
    Peer,
}
#[derive(Debug)]
enum Event {
    PeerLatency(Uuid, u64),
    VoiceSeen(String, bool),
    Pair(V, tokio::sync::oneshot::Sender<bool>),
    CoreBound(SocketAddr),
    Join(Uuid, Role, String, String, Client, Option<Uuid>),
    Gone(Uuid),
    Frame(Uuid, V),
    Health(tokio::sync::oneshot::Sender<V>),
    Scan(bool, Result<V>),
    Failed(Uuid, String),
    Publish(V),
    Runtime(tokio::sync::oneshot::Sender<tokio::runtime::Handle>),
}
pub struct Engine {
    pub generation: Uuid,
    cancel: Option<tokio::sync::oneshot::Sender<()>>,
    tx: Tx,
    worker: Option<std::thread::JoinHandle<()>>,
    identity: Option<Arc<channel::Identity>>,
}
impl Engine {
    pub fn stopped() -> Self {
        Self {
            generation: Uuid::nil(),
            cancel: None,
            tx: mpsc::channel(1).0,
            worker: None,
            identity: None,
        }
    }
    pub fn start(
        identity: Arc<channel::Identity>,
        interval: u64,
    ) -> (Self, async_channel::Receiver<V>) {
        let (tx, rx) = mpsc::channel(128);
        let (ui, events) = async_channel::bounded(256);
        let (cancel, stop) = tokio::sync::oneshot::channel();
        let bus = tx.clone();
        let worker_identity = identity.clone();
        let errors = ui.clone();
        let thread_errors = ui.clone();
        let result = std::thread::Builder::new()
            .name("studio-engine".into())
            .spawn(move || {
                match tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .enable_all()
                    .build()
                {
                    Ok(rt) => {
                        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            rt.block_on(run(bus, rx, ui, interval, worker_identity, stop))
                        }));
                        if result.is_err() {
                            let _ = thread_errors.try_send(error(
                                "The engine worker stopped unexpectedly; connection state was reset.",
                            ));
                        }
                        rt.shutdown_timeout(ms(1800))
                    }
                    Err(e) => {
                        let _ = ui.try_send(error(e));
                    }
                }
            });
        let worker = match result {
            Ok(task) => Some(task),
            Err(e) => {
                let _ = errors.try_send(error(e));
                None
            }
        };
        (
            Self {
                generation: Uuid::new_v4(),
                cancel: Some(cancel),
                tx,
                worker,
                identity: Some(identity),
            },
            events,
        )
    }
    pub fn set_recovery_key(&self, key: Option<crate::recovery::RecoveryKey>) {
        if let Some(identity) = &self.identity {
            identity.set_recovery_key(key);
        }
    }
    pub fn runtime(&self) -> tokio::sync::oneshot::Receiver<tokio::runtime::Handle> {
        let (tx, rx) = tokio::sync::oneshot::channel();
        let _ = self.tx.try_send(Event::Runtime(tx));
        rx
    }
    pub fn send(&self, mut v: V) -> Result<()> {
        ensure!(v.is_object(), "command");
        v["timestamp"] = json!(now());
        self.tx
            .try_send(Event::Frame(Uuid::nil(), v))
            .map_err(|_| anyhow::anyhow!("המנוע עמוס או לא זמין"))
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        if let Some(stop) = self.cancel.take() {
            let _ = stop.send(());
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
#[derive(Default)]
struct Monitor {
    watch: Option<Watch>,
    pending: HashMap<String, (&'static str, Instant)>,
    scan: V,
    scanning: bool,
    interval: u64,
    next: Option<Instant>,
}
impl Monitor {
    fn poll(&mut self, core: bool, tx: &Tx) {
        if self.scanning {
            return;
        }
        self.scanning = true;
        let tx = tx.clone();
        tokio::spawn(async move {
            let task = tokio::spawn(network::scan(core));
            let result = match task.await {
                Ok(result) => result,
                Err(error) => Err(join_failure("Tailnet scan", error)),
            };
            let _ = tx.send(Event::Scan(core, result)).await;
        });
    }
    fn select(&mut self, path: Option<PathBuf>, core: bool) -> Result<()> {
        let watch = path.map(|p| Watch::start(p, core)).transpose()?;
        self.watch = watch;
        self.pending.clear();
        Ok(())
    }
    fn changes(&mut self, delay: u64) -> Vec<files::Change> {
        let mut done = vec![];
        if let Some(w) = &mut self.watch {
            while let Ok((path, action)) = w.rx.try_recv() {
                let action = if action == "change"
                    && self.pending.get(&path).is_some_and(|(a, _)| *a == "add")
                {
                    "add"
                } else {
                    action
                };
                self.pending.insert(path, (action, Instant::now()));
            }
            self.pending.retain(|p, (a, at)| {
                if at.elapsed() >= ms(delay) {
                    done.push((p.clone(), *a));
                    false
                } else {
                    true
                }
            });
        }
        done.sort_by_key(|(p, _)| p.len());
        done
    }
}
struct Retry {
    peer_id: String,
    ip: String,
    name: String,
    failures: usize,
    next: Option<Instant>,
}
struct PairingBackoff {
    failures: u32,
    retry_at: Instant,
}
struct Hub {
    voice_watch: bool,
    voice_jobs: HashMap<String, tokio::task::JoinHandle<()>>,
    pairing: Option<(Uuid, String, tokio::sync::oneshot::Sender<bool>)>,
    pairing_queue: VecDeque<(V, tokio::sync::oneshot::Sender<bool>)>,
    pairing_backoff: HashMap<String, PairingBackoff>,
    identity: Option<Arc<channel::Identity>>,
    retry: Option<Retry>,
    tx: Tx,
    ui: async_channel::Sender<V>,
    clients: HashMap<Uuid, (Role, Client)>,
    port: u16,
    started: Instant,
    peer: Option<(Uuid, V)>,
    replay_pending: VecDeque<String>,
    attempt: Option<Uuid>,
    disk: Disk,
    main: Monitor,
    core: Monitor,
    deferred: Vec<Event>,
    initial: bool,
    diagnostics: bool,
    core_addr: Option<SocketAddr>,
}
impl Hub {
    fn publish(&self, v: V) {
        self.relay(v, None)
    }
    fn relay(&self, v: V, skip: Option<Uuid>) {
        for (id, (role, tx)) in &self.clients {
            if *role == Role::Ui && Some(*id) != skip {
                let _ = tx.try_send(Arc::new(v.clone()));
            }
        }
        if skip != Some(Uuid::nil()) {
            let _ = self.ui.try_send(v);
        }
    }
    fn direct(&self, id: Uuid, v: V) {
        if id.is_nil() {
            let _ = self.ui.try_send(v);
        } else if let Some((_, tx)) = self.clients.get(&id) {
            let _ = tx.try_send(Arc::new(v));
        }
    }
    fn core_event(&self, kind: &str, payload: V) {
        let m = Arc::new(json!({"type":kind,"payload":payload,"timestamp":now()}));
        for (role, tx) in self.clients.values() {
            if *role == Role::Core {
                let _ = tx.try_send(m.clone());
            }
        }
    }
    fn known(&self, ip: &str) -> Option<V> {
        self.main.scan["peers"]
            .as_array()?
            .iter()
            .find(|p| p["tailscaleIp"] == ip)
            .cloned()
    }
    fn status(&self, status: &str, reason: &str) {
        self.publish(json!({"type":"PEER_STATUS","timestamp":now(),"status":status,"peer":self.peer.as_ref().map(|p|&p.1),"reason":reason}))
    }
    fn pairing_throttled(&self, node: &str) -> bool {
        self.pairing_backoff
            .get(node)
            .is_some_and(|backoff| Instant::now() < backoff.retry_at)
    }
    fn record_pairing_failure(&mut self, node: &str) {
        if node.is_empty() {
            return;
        }
        let backoff = self
            .pairing_backoff
            .entry(node.to_owned())
            .or_insert(PairingBackoff {
                failures: 0,
                retry_at: Instant::now(),
            });
        let multiplier = 1u64 << backoff.failures.min(6);
        let delay = PAIRING_BACKOFF_MS
            .saturating_mul(multiplier)
            .min(MAX_PAIRING_BACKOFF_MS);
        backoff.failures = backoff.failures.saturating_add(1);
        backoff.retry_at = Instant::now() + ms(delay);
    }
    fn show_pairing(&mut self, mut info: V, decision: tokio::sync::oneshot::Sender<bool>) {
        let id = Uuid::new_v4();
        let node = text(&info, "node").to_owned();
        info["request"] = json!(id);
        if self.ui.try_send(info).is_ok() {
            self.pairing = Some((id, node, decision));
        } else {
            let _ = decision.send(false);
            self.record_pairing_failure(&node);
        }
    }
    fn advance_pairing(&mut self) {
        while self.pairing.is_none() {
            let Some((info, decision)) = self.pairing_queue.pop_front() else {
                break;
            };
            let node = text(&info, "node").to_owned();
            if decision.is_closed() {
                self.record_pairing_failure(&node);
                let _ = decision.send(false);
                continue;
            }
            if self.pairing_throttled(&node) {
                let _ = decision.send(false);
                continue;
            }
            self.show_pairing(info, decision);
        }
    }
    fn finish_pairing(&mut self, approved: bool) {
        if let Some((_, node, decision)) = self.pairing.take() {
            if approved {
                self.pairing_backoff.remove(&node);
            } else {
                self.record_pairing_failure(&node);
            }
            let _ = decision.send(approved);
        }
        self.advance_pairing();
    }
    fn cancel_pairing(&mut self, node: &str) {
        if self
            .pairing
            .as_ref()
            .is_some_and(|(_, paired_node, _)| paired_node == node)
            && let Some((request, _, decision)) = self.pairing.take()
        {
            let _ = decision.send(false);
            self.publish(json!({"type":"PAIR_REQUEST_CANCELLED","request":request}));
        }
        let mut queued = VecDeque::new();
        while let Some((info, decision)) = self.pairing_queue.pop_front() {
            if text(&info, "node") == node {
                let _ = decision.send(false);
            } else {
                queued.push_back((info, decision));
            }
        }
        self.pairing_queue = queued;
        self.advance_pairing();
    }
    fn connect(&mut self) {
        let Some(r) = self.retry.as_mut() else { return };
        r.next = None;
        let ip = r.ip.clone();
        let name = r.name.clone();
        if self
            .known(&ip)
            .is_none_or(|p| Some(text(&p, "id")) != self.retry.as_ref().map(|r| r.peer_id.as_str()))
        {
            self.schedule();
            return;
        }
        self.status("connecting", "");
        let attempt = Uuid::new_v4();
        self.attempt = Some(attempt);
        let tx = self.tx.clone();
        let own = self.main.scan["self"].clone();
        let identity = self.identity.clone();
        let port = self.port;
        tokio::spawn(async move {
            let task = tokio::spawn(network::dial(
                tx.clone(),
                ip,
                port,
                own,
                name,
                attempt,
                identity,
            ));
            let error = match task.await {
                Ok(Ok(())) => None,
                Ok(Err(error)) => Some(error.to_string()),
                Err(error) => Some(join_failure("Peer connection", error).to_string()),
            };
            if let Some(error) = error {
                let _ = tx.send(Event::Failed(attempt, error)).await;
            }
        });
    }
    fn schedule(&mut self) {
        if let Some(r) = &mut self.retry {
            let delay = [150, 350, 750, 1500, 3000].get(r.failures).copied();
            if let Some(d) = delay {
                r.next = Some(Instant::now() + ms(d));
                r.failures += 1;
            } else {
                self.retry = None;
                self.status("error", "ניסיונות החיבור הסתיימו. אפשר להתחבר מחדש.");
            }
        }
    }
    fn detach(&mut self) {
        self.attempt = None;
        self.replay_pending.clear();
        if let Some((id, _)) = self.peer.take() {
            self.clients.remove(&id);
        }
    }
    fn refresh_voice_watch(&mut self) {
        let finished: Vec<_> = self
            .voice_jobs
            .iter()
            .filter(|(_, job)| job.is_finished())
            .map(|(ip, _)| ip.clone())
            .collect();
        for ip in finished {
            self.voice_jobs.remove(&ip);
            self.publish(error(format!(
                "Voice-presence monitor for {ip} stopped unexpectedly."
            )));
        }
        let wanted: Vec<_> = self
            .identity
            .as_ref()
            .filter(|_| self.voice_watch)
            .into_iter()
            .flat_map(|keys| {
                self.main.scan["peers"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|p| keys.fingerprint(text(p, "id")).is_some())
            })
            .map(|p| text(p, "tailscaleIp").to_owned())
            .take(8)
            .collect();
        let removed: Vec<_> = self
            .voice_jobs
            .keys()
            .filter(|ip| !wanted.contains(ip))
            .cloned()
            .collect();
        for ip in removed {
            if let Some(job) = self.voice_jobs.remove(&ip) {
                job.abort();
            }
            self.publish(json!({"type":"LOCAL_VOICE_SEEN","ip":ip,"joined":false}));
        }
        if let Some(keys) = &self.identity {
            for ip in wanted {
                let keys = keys.clone();
                let tx = self.tx.clone();
                let port = self.port;
                self.voice_jobs.entry(ip.clone()).or_insert_with(|| {
                    tokio::spawn(async move {
                        loop {
                            let _ = network::observe_presence(&tx, &ip, port, &keys).await;
                            if tx.send(Event::VoiceSeen(ip.clone(), false)).await.is_err() {
                                break;
                            }
                            tokio::time::sleep(ms(6000)).await;
                        }
                    })
                });
            }
        }
    }
    fn peer_send(&self, m: V) {
        if self.disk.receive_only() && text(&m, "type") == "FILE_SYNC_EVENT" {
            return;
        }
        if let Some((id, _)) = &self.peer
            && let Some((_, tx)) = self.clients.get(id)
            && !tx.try_send(Arc::new(m))
        {
            self.publish(error("תור השליחה מלא. התחבר מחדש כדי לחדש את הסנכרון"))
        }
    }
    fn publish_conflict(&mut self, event: V) {
        let mut peer_event = event.clone();
        if let Some(fields) = peer_event.as_object_mut() {
            fields.remove("conflictPath");
            fields.insert("resolutionAvailable".into(), json!(false));
        }
        self.peer_send(peer_event);
        self.publish(event);
    }
    fn update_file_policy(&self) {
        if let Some((id, _)) = &self.peer
            && let Some((_, client)) = self.clients.get(id)
        {
            client.pause_files(self.disk.root.is_none() || self.disk.receive_only());
        }
    }
    fn resume(&mut self, ready: bool) -> Result<()> {
        self.update_file_policy();
        let Some((_, p)) = &self.peer else {
            return Ok(());
        };
        if self.disk.root.is_none() {
            return Ok(());
        }
        let peer = text(p, "id");
        if ready {
            block_in_place(|| self.disk.bind(peer))?;
            self.peer_send(msg("SYNC_READY"));
        }
        self.replay_pending = self
            .disk
            .replay(peer)
            .map(|message| text(message, "syncId").to_owned())
            .collect();
        self.pump_replay()
    }
    fn pump_replay(&mut self) -> Result<()> {
        if self.disk.root.is_none() || self.disk.receive_only() {
            return Ok(());
        }
        let Some((id, peer)) = &self.peer else {
            return Ok(());
        };
        let Some((_, tx)) = self.clients.get(id) else {
            return Ok(());
        };
        let peer = text(peer, "id");
        while !self.replay_pending.is_empty() {
            let Ok(permit) = tx.files.try_reserve() else {
                break;
            };
            let Some(sync_id) = self.replay_pending.pop_front() else {
                break;
            };
            let index = self
                .disk
                .replay(peer)
                .position(|message| text(message, "syncId") == sync_id);
            if let Some(index) = index
                && let Some(message) = block_in_place(|| self.disk.replay_event(peer, index))?
            {
                let generation = tx.file_policy.borrow().generation;
                permit.send(QueuedFile {
                    generation,
                    message: Arc::new(message),
                });
            }
        }
        Ok(())
    }
    fn health(&self) -> V {
        let scan = if self.identity.is_some() {
            &self.main.scan
        } else {
            &self.core.scan
        };
        let (alloc, sys, private) = memory();
        json!({"service":"ra-core","version":VERSION,"uptimeSeconds":self.started.elapsed().as_secs(),"privateMiB":private,"memoryAllocMB":alloc,"memorySysMB":sys,"goroutines":tokio::runtime::Handle::current().metrics().num_alive_tasks(),"watchedFolder":self.core.watch.as_ref().map(|w|w.root.to_string_lossy()).unwrap_or_default(),"tailscaleReady":scan["connected"]==true && scan["self"]["online"]==true,"peerCount":scan["peers"].as_array().map_or(0,Vec::len),"connectedClients":self.clients.values().filter(|(r,_)|*r==Role::Core).count()})
    }
    fn diagnose(&self) {
        if self.identity.is_some() {
            self.publish(json!({"type":"HEALTH","payload":self.health()}));
            return;
        }
        let tx = self.tx.clone();
        let addr = self.core_addr;
        tokio::spawn(async move {
            let r = tokio::time::timeout(ms(1400), async {
                use tokio::io::{AsyncReadExt, AsyncWriteExt};
                let mut stream =
                    tokio::net::TcpStream::connect(addr.context("core address")?).await?;
                stream
                    .write_all(
                        b"GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
                    )
                    .await?;
                let mut buf = String::new();
                stream.take(65536).read_to_string(&mut buf).await?;
                let (hdr, data) = buf.split_once("\r\n\r\n").context("response")?;
                ensure!(hdr.contains(" 200 "), "health");
                let v: V = serde_json::from_str(data)?;
                ensure!(v["service"] == "ra-core", "service");
                Ok::<_, anyhow::Error>(v)
            })
            .await;
            let v = match r {
                Ok(Ok(v)) => v,
                _ => V::Null,
            };
            let _ = tx
                .send(Event::Publish(json!({"type":"HEALTH","payload":v})))
                .await;
        });
    }
    fn scanned(&mut self, core: bool, result: Result<V>) {
        let mon = if core { &mut self.core } else { &mut self.main };
        mon.scanning = false;
        if mon.next.is_some() {
            mon.next = Some(Instant::now() + ms(mon.interval));
        }
        if core {
            let v = result.unwrap_or_else(|_| network::discovery(&V::Null, true));
            let changed = ["connected", "peers", "backendState"]
                .iter()
                .any(|k| v[*k] != mon.scan[*k]);
            mon.scan = v.clone();
            if changed {
                self.core_event("TAILSCALE_STATE", v)
            }
            return;
        }
        self.initial = true;
        let mut out = msg("PEER_LIST_RESPONSE");
        match result {
            Ok(mut v) => {
                if let (Some(keys), Some(peers)) = (&self.identity, v["peers"].as_array_mut()) {
                    for peer in peers {
                        if let Some((fingerprint, pinned_at)) = keys.pin_info(text(peer, "id")) {
                            peer["pinned"] = json!(true);
                            peer["fingerprint"] = json!(fingerprint);
                            peer["pinnedAt"] = json!(pinned_at);
                        } else {
                            peer["pinned"] = json!(false);
                            peer["fingerprint"] = V::Null;
                            peer["pinnedAt"] = V::Null;
                        }
                    }
                }
                if self.main.scan.is_object() {
                    for p in v["peers"].as_array().into_iter().flatten() {
                        if self.known(text(p, "tailscaleIp")).is_none()
                            && !self.peer.as_ref().is_some_and(|(_, a)| a["id"] == p["id"])
                        {
                            self.publish(
                                json!({"type":"PEER_ONLINE_EVENT","peer":p,"timestamp":now()}),
                            )
                        }
                    }
                }
                self.main.scan = v;
            }
            Err(e) => {
                self.main.scan = V::Null;
                out["error"] = json!(e.to_string())
            }
        }
        out["self"] = self.main.scan["self"].clone();
        out["peers"] = self.main.scan.get("peers").cloned().unwrap_or(json!([]));
        self.publish(out);
    }
    async fn frame(&mut self, id: Uuid, v: V) -> Result<()> {
        let role = if id.is_nil() {
            Role::Ui
        } else if let Some((role, _)) = self.clients.get(&id) {
            *role
        } else {
            return Ok(());
        };
        let kind = text(&v, "type");
        if role == Role::Core {
            match kind {
                "PING" => self.direct(id, json!({"type":"PONG","timestamp":now(),"payload":null})),
                "POLL_TAILSCALE" => self.core.poll(true, &self.tx),
                "SET_POLL_INTERVAL" => {
                    if let Some(n) = v["intervalMs"]
                        .as_u64()
                        .filter(|n| (2000..=60000).contains(n))
                    {
                        self.core.interval = n
                    }
                }
                "WATCH_FOLDER" if !text(&v, "path").is_empty() => {
                    self.core.select(None, true)?;
                    if let Err(e) =
                        block_in_place(|| self.core.select(Some(text(&v, "path").into()), true))
                    {
                        self.core_event("ERROR", json!({"scope":"watcher","error":e.to_string()}))
                    }
                }
                "UNWATCH_FOLDER" => self.core.select(None, true)?,
                _ => {}
            }
            return Ok(());
        }
        if id.is_nil() && kind == "LOCAL_VOICE_ROOM" {
            let joined = v["joined"] == true;
            if let Some(keys) = &self.identity {
                let changed = keys.voice.send_if_modified(|state| {
                    if *state == joined {
                        false
                    } else {
                        *state = joined;
                        true
                    }
                });
                if changed {
                    self.peer_send(
                        json!({"type":"VOICE_PRESENCE","joined":joined,"timestamp":now()}),
                    );
                }
            }
            self.voice_watch = v["watch"] == true;
            self.refresh_voice_watch();
            return Ok(());
        }
        if kind == "VOICE_PRESENCE" {
            if role == Role::Peer
                && v["joined"].is_boolean()
                && self.peer.as_ref().is_some_and(|(active, _)| *active == id)
            {
                self.publish(json!({"type":"LOCAL_VOICE_PEER","joined":v["joined"]}));
            }
            return Ok(());
        }
        if id.is_nil() && kind == "LOCAL_PAIR_DECISION" {
            let requested = Uuid::parse_str(text(&v, "request")).ok();
            if self
                .pairing
                .as_ref()
                .is_some_and(|(id, _, _)| Some(*id) == requested)
            {
                self.finish_pairing(v["approve"] == true);
            }
            return Ok(());
        }
        if id.is_nil() && kind == "DIAGNOSTICS" {
            self.diagnostics = v["active"] == true;
            if self.diagnostics {
                self.diagnose()
            }
            return Ok(());
        }
        if !valid(&v) {
            if role == Role::Ui {
                self.direct(id, error("Invalid or rate-limited message."))
            }
            return Ok(());
        }
        match kind {
            "PING" => self.direct(id, msg("PONG")),
            "CHAT_MESSAGE" => {
                let mut chat = v;
                if let Some(fields) = chat.as_object_mut() {
                    fields.remove("local");
                    fields.remove("edited");
                    fields.remove("origin");
                }
                if role == Role::Ui {
                    self.peer_send(chat.clone());
                } else if role == Role::Peer
                    && let Some((active, peer)) = &self.peer
                    && *active == id
                    && let Some(fingerprint) = peer["fingerprint"].as_str()
                {
                    chat["origin"] = json!(fingerprint);
                }
                self.relay(chat, Some(id));
            }
            "BOARD_SYNC" | "VAULT_SYNC" | "WEBRTC_SIGNAL" => {
                if role == Role::Ui {
                    self.peer_send(v.clone())
                }
                self.relay(v, Some(id))
            }
            "SYNC_CONFLICT_EVENT" if role == Role::Peer => {
                let mut event = v;
                if let Some(fields) = event.as_object_mut() {
                    fields.remove("conflictPath");
                    fields.insert("resolutionAvailable".into(), json!(false));
                }
                self.publish(event);
            }
            "SYNC_READY" if role == Role::Peer => self.resume(false)?,
            "SYNC_ACK" if role == Role::Peer => {
                if let Some((_, peer)) = &self.peer {
                    block_in_place(|| {
                        self.disk.ack_with_hash(
                            text(peer, "id"),
                            text(&v, "syncId"),
                            v["hash"].as_str(),
                        )
                    })?
                }
            }
            "FILE_SYNC_EVENT" if role == Role::Peer => {
                let Some((_, peer)) = self.peer.as_ref().filter(|(active, _)| *active == id) else {
                    return Ok(());
                };
                match block_in_place(|| self.disk.apply(text(peer, "id"), &v)) {
                    Ok(Some(event)) if event["type"] == "SYNC_CONFLICT_EVENT" => {
                        self.publish_conflict(event)
                    }
                    Ok(Some(event)) if event["type"] == "PENDING_FILE_APPROVAL" => {
                        if !text(&v, "syncId").is_empty() {
                            self.peer_send(
                                json!({"type":"SYNC_ACK","syncId":v["syncId"],"timestamp":now()}),
                            )
                        }
                        self.publish(event)
                    }
                    Ok(Some(event)) => self.publish(error(format!(
                        "Unexpected file synchronization result: {}",
                        text(&event, "type")
                    ))),
                    Ok(None) => {
                        if !text(&v, "syncId").is_empty() {
                            self.peer_send(
                                json!({"type":"SYNC_ACK","syncId":v["syncId"],"timestamp":now()}),
                            )
                        }
                        self.activity(v, "inbound");
                    }
                    Err(failure) => self.publish(error(failure)),
                }
            }
            "FILE_CHUNK" if role == Role::Peer => {
                let Some((_, peer)) = self.peer.as_ref().filter(|(active, _)| *active == id) else {
                    return Ok(());
                };
                let peer = text(peer, "id");
                if v["phase"] == "abort" {
                    block_in_place(|| self.disk.abort_chunk(peer, text(&v, "transferId")))?;
                    return Ok(());
                }
                let result = match block_in_place(|| self.disk.apply_chunk(peer, &v)) {
                    Ok(result) => result,
                    Err(failure) => {
                        self.publish(error(failure));
                        return Ok(());
                    }
                };
                self.peer_send(result.acknowledgement);
                self.publish(result.progress);
                if let Some(conflict) = result.conflict {
                    self.publish_conflict(conflict);
                }
                if let Some(approval) = result.approval {
                    self.publish(approval);
                }
                if let Some(acknowledgement) = result.sync_acknowledgement {
                    self.peer_send(acknowledgement);
                }
            }
            _ if role != Role::Ui => {}
            "ENGINE_CONFIG" => {
                if let Some(n) = v["pollIntervalMs"].as_f64() {
                    self.main.interval = n.round() as u64;
                    self.main.next = Some(Instant::now() + ms(self.main.interval))
                }
            }
            "PEER_LIST_REQUEST" => self.main.poll(false, &self.tx),
            "CONNECT_PEER" => {
                let ip = text(&v, "peerIp").to_owned();
                let Some(peer) = self.known(&ip) else {
                    self.status("error", "מכשיר לא זמין");
                    return Ok(());
                };
                self.detach();
                self.retry = Some(Retry {
                    peer_id: text(&peer, "id").to_owned(),
                    ip,
                    name: text(&v, "localDisplayName").into(),
                    next: None,
                    failures: 0,
                });
                self.connect();
            }
            "DISCONNECT_PEER" => {
                self.retry = None;
                self.detach();
                self.status("disconnected", "")
            }
            "WATCH_FOLDER" | "UNWATCH_FOLDER" => {
                let path = (kind == "WATCH_FOLDER").then(|| PathBuf::from(text(&v, "folderPath")));
                if let Err(e) = block_in_place(|| self.main.select(path, false)) {
                    let cleanup = block_in_place(|| self.main.select(None, false));
                    if let Err(cleanup_error) = cleanup {
                        self.publish(error(format!(
                            "watch setup failed: {e}; watcher reset failed: {cleanup_error}"
                        )));
                    }
                    if let Err(reset_error) = block_in_place(|| self.disk.set(None)) {
                        self.publish(error(format!(
                            "watch setup failed: {e}; disk reset failed: {reset_error}"
                        )));
                    }
                    self.update_file_policy();
                    self.publish(json!({"type":"WATCH_STATUS","active":false,"folderPath":null,"error":e.to_string(),"timestamp":now()}));
                    return Ok(());
                }
                if let Err(e) = block_in_place(|| {
                    self.disk
                        .set(self.main.watch.as_ref().map(|w| w.root.clone()))
                }) {
                    let cleanup = block_in_place(|| self.main.select(None, false));
                    if let Err(cleanup_error) = cleanup {
                        self.publish(error(format!(
                            "watch state load failed: {e}; watcher reset failed: {cleanup_error}"
                        )));
                    }
                    if let Err(reset_error) = block_in_place(|| self.disk.set(None)) {
                        self.publish(error(format!(
                            "watch state load failed: {e}; disk reset failed: {reset_error}"
                        )));
                    }
                    self.update_file_policy();
                    self.publish(json!({"type":"WATCH_STATUS","active":false,"folderPath":null,"error":e.to_string(),"timestamp":now()}));
                    return Ok(());
                }
                self.publish(json!({"type":"WATCH_STATUS","active":self.disk.root.is_some(),"folderPath":self.disk.root,"receiveOnly":self.disk.receive_only(),"timestamp":now()}));
                self.publish(json!({"type":"PENDING_FILE_APPROVAL_LIST","items":self.disk.pending_approvals(),"timestamp":now()}));
                let skipped = self
                    .main
                    .watch
                    .as_ref()
                    .map(Watch::skipped_files)
                    .transpose()?
                    .unwrap_or_default();
                self.publish(
                    json!({"type":"SYNC_SKIPPED_FILES","items":skipped,"timestamp":now()}),
                );
                self.resume(true)?;
            }
            "SET_RECEIVE_ONLY" if role == Role::Ui => {
                let enabled = v["enabled"] == true;
                let changed = self.disk.receive_only() != enabled;
                match block_in_place(|| self.disk.set_receive_only(enabled)) {
                    Ok(()) => {
                        self.update_file_policy();
                        self.publish(json!({"type":"RECEIVE_ONLY_STATUS","enabled":enabled,"timestamp":now()}));
                        if changed && !enabled {
                            self.resume(false)?;
                        }
                    }
                    Err(failure) => self.publish(error(failure)),
                }
            }
            "APPROVE_PENDING_FILE" if role == Role::Ui => {
                let id = text(&v, "id");
                match block_in_place(|| self.disk.approve_pending(id)) {
                    Ok(()) => self.publish(
                        json!({"type":"PENDING_FILE_APPROVAL_REMOVED","id":id,"timestamp":now()}),
                    ),
                    Err(failure) => self.publish(error(failure)),
                }
            }
            "REJECT_PENDING_FILE" if role == Role::Ui => {
                let id = text(&v, "id");
                match block_in_place(|| self.disk.reject_pending(id)) {
                    Ok(()) => self.publish(
                        json!({"type":"PENDING_FILE_APPROVAL_REMOVED","id":id,"timestamp":now()}),
                    ),
                    Err(failure) => self.publish(error(failure)),
                }
            }
            "RESOLVE_CONFLICT" if role == Role::Ui => {
                let relative_path = text(&v, "relativePath").to_owned();
                let conflict_path = text(&v, "conflictPath").to_owned();
                let sync_id = text(&v, "syncId").to_owned();
                let local_hash = text(&v, "localHash").to_owned();
                let remote_hash = text(&v, "remoteHash").to_owned();
                let resolution = text(&v, "resolution").to_owned();
                let host = text(&self.main.scan["self"], "hostName").to_owned();
                match block_in_place(|| {
                    self.disk.resolve_conflict(
                        &relative_path,
                        &conflict_path,
                        &local_hash,
                        &remote_hash,
                        &resolution,
                        &host,
                    )
                }) {
                    Ok(outbound) => {
                        if !sync_id.is_empty() {
                            self.peer_send(json!({
                                "type":"SYNC_ACK",
                                "syncId":sync_id,
                                "hash":remote_hash,
                                "timestamp":now()
                            }));
                        }
                        if let Some(event) = outbound {
                            self.peer_send(event);
                        }
                        self.publish(json!({
                            "type":"SYNC_CONFLICT_RESOLVED",
                            "syncId":sync_id,
                            "relativePath":relative_path,
                            "timestamp":now()
                        }));
                    }
                    Err(failure) => self.publish(error(failure)),
                }
            }
            "FORGET_DEVICE" if role == Role::Ui => {
                let node = text(&v, "node").to_owned();
                let Some(keys) = self.identity.clone() else {
                    self.publish(error(crate::locale::message("device.identity_unavailable")));
                    return Ok(());
                };
                match keys.forget(&node) {
                    Ok(true) => {
                        if self
                            .retry
                            .as_ref()
                            .is_some_and(|retry| retry.peer_id == node)
                        {
                            self.retry = None;
                            self.attempt = None;
                        }
                        self.pairing_backoff.remove(&node);
                        self.cancel_pairing(&node);
                        if self
                            .peer
                            .as_ref()
                            .is_some_and(|(_, peer)| text(peer, "id") == node)
                        {
                            self.detach();
                            self.status("disconnected", "");
                        }
                        if let Some(peers) = self.main.scan["peers"].as_array_mut() {
                            for peer in peers.iter_mut().filter(|peer| text(peer, "id") == node) {
                                peer["pinned"] = json!(false);
                                peer["fingerprint"] = V::Null;
                                peer["pinnedAt"] = V::Null;
                            }
                        }
                        self.publish(
                            json!({"type":"DEVICE_FORGOTTEN","node":node,"timestamp":now()}),
                        );
                    }
                    Ok(false) => self.publish(error(crate::locale::message("device.not_pinned"))),
                    Err(failure) => self.publish(error(failure)),
                }
            }
            "SNAPSHOT_CREATE" => {
                let root = self.disk.root.clone();
                let key = self.identity.as_ref().and_then(|i| i.data_key.clone());
                let recovery_key = self
                    .identity
                    .as_ref()
                    .and_then(|identity| identity.recovery_key());
                let profile = self.identity.as_ref().map(|identity| identity.dir.clone());
                let retention_count =
                    v["retentionCount"].as_u64().unwrap_or(20).clamp(1, 100) as usize;
                let retention_bytes = v["retentionBytes"]
                    .as_u64()
                    .unwrap_or(1_073_741_824)
                    .clamp(16 * 1024 * 1024, 100 * 1024 * 1024 * 1024);
                let tx = self.tx.clone();
                tokio::spawn(async move {
                    let result = tokio::task::spawn_blocking(move || {
                        files::snapshot(
                            &root
                                .context("No repository folder is currently selected for sync.")?,
                            profile.as_deref(),
                            key,
                            recovery_key,
                            retention_count,
                            retention_bytes,
                        )
                    })
                    .await
                    .map_err(anyhow::Error::from)
                    .and_then(|r| r);
                    let v=result.unwrap_or_else(|e|json!({"type":"SNAPSHOT_RESULT","timestamp":now(),"success":false,"error":e.to_string()}));
                    let _ = tx.send(Event::Publish(v)).await;
                });
            }
            _ => {}
        }
        Ok(())
    }
    fn activity(&self, mut v: V, direction: &str) {
        if let Some(obj) = v.as_object_mut() {
            obj.remove("contentBase64");
            obj.remove("_sourceRoot");
            v["direction"] = json!(direction);
            self.publish(v)
        }
    }
    async fn handle(&mut self, e: Event) -> Result<()> {
        match e {
            Event::Join(id, role, ip, name, tx, attempt) => {
                if role == Role::Peer {
                    if tx.is_closed() || attempt.is_some() && self.attempt != attempt {
                        return Ok(());
                    }
                    let Some(mut p) = self.known(&ip) else {
                        if attempt.is_some() {
                            self.attempt = None;
                            self.schedule()
                        }
                        return Ok(());
                    };
                    if attempt.is_none() {
                        self.retry = None
                    } else if let Some(r) = &mut self.retry {
                        if p["id"] != r.peer_id {
                            self.attempt = None;
                            self.retry = None;
                            self.status("error", "זהות המכשיר השתנתה");
                            return Ok(());
                        }
                        r.failures = 0;
                    }
                    if !name.is_empty() {
                        p["displayName"] = json!(name.chars().take(80).collect::<String>())
                    }
                    self.detach();
                    if let Some(keys) = &self.identity {
                        let Some((fingerprint, pinned_at)) = keys.pin_info(text(&p, "id")) else {
                            return Ok(());
                        };
                        p["fingerprint"] = json!(fingerprint);
                        p["pinned"] = json!(true);
                        p["pinnedAt"] = json!(pinned_at);
                    }
                    self.peer = Some((id, p));
                }
                self.clients.insert(id, (role, tx));
                if role == Role::Peer {
                    self.status("connected", "");
                    if let Some(keys) = &self.identity {
                        self.peer_send(json!({"type":"VOICE_PRESENCE","joined":*keys.voice.borrow(),"timestamp":now()}));
                    }
                    self.refresh_voice_watch();
                    self.resume(true)?
                } else if role == Role::Ui {
                    self.direct(id,json!({"type":"ENGINE_HELLO","timestamp":now(),"version":VERSION,"port":self.port,"self":self.main.scan["self"],"connectedPeer":self.peer.as_ref().map(|p|&p.1),"watchedFolder":self.disk.root,"pollIntervalMs":self.main.interval}))
                }
            }
            Event::Gone(id) => {
                self.deferred
                    .retain(|e| !matches!(e,Event::Join(old,..) if *old==id));
                self.clients.remove(&id);
                if self.peer.as_ref().is_some_and(|p| p.0 == id) {
                    self.detach();
                    self.status("disconnected", "החיבור נותק");
                    self.schedule()
                }
            }
            Event::Failed(id, e) => {
                if self.attempt == Some(id) {
                    self.attempt = None;
                    let trust_changed = e.starts_with("peer trust changed during");
                    let pairing_declined = e == "peer approval declined or expired";
                    let reason = if e == "peer key changed" {
                        self.retry = None;
                        crate::locale::message("peer.key_changed")
                    } else if trust_changed {
                        self.retry = None;
                        crate::locale::message("peer.trust_changed")
                    } else if pairing_declined {
                        self.retry = None;
                        crate::locale::message("peer.pairing_declined")
                    } else {
                        &e
                    };
                    self.status("error", reason);
                    if e != "peer key changed" && !trust_changed && !pairing_declined {
                        self.schedule()
                    }
                }
            }
            Event::Health(reply) => {
                let _ = reply.send(self.health());
            }
            Event::Scan(core, r) => {
                self.scanned(core, r);
                if !core && self.voice_watch {
                    self.refresh_voice_watch();
                }
            }
            Event::VoiceSeen(ip, joined) => {
                if self.voice_jobs.contains_key(&ip) {
                    self.publish(json!({"type":"LOCAL_VOICE_SEEN","ip":ip,"joined":joined}));
                }
            }
            Event::PeerLatency(id, micros) => {
                if self.peer.as_ref().is_some_and(|(active, _)| *active == id) {
                    let _ = self
                        .ui
                        .try_send(json!({"type":"LOCAL_PEER_LATENCY","micros":micros}));
                }
            }
            Event::Frame(id, v) => self.frame(id, v).await?,
            Event::CoreBound(addr) => {
                self.core_addr = Some(addr);
                if self.diagnostics {
                    self.diagnose()
                }
            }
            Event::Pair(info, decision) => {
                let node = text(&info, "node").to_owned();
                if decision.is_closed() {
                    return Ok(());
                }
                if self.pairing_throttled(&node) {
                    let _ = decision.send(false);
                } else if self
                    .pairing
                    .as_ref()
                    .is_some_and(|(_, pending_node, _)| pending_node == &node)
                    || self
                        .pairing_queue
                        .iter()
                        .any(|(pending, _)| text(pending, "node") == node)
                {
                    let _ = decision.send(false);
                    self.record_pairing_failure(&node);
                } else if self.pairing.is_none() {
                    self.show_pairing(info, decision);
                } else if self.pairing_queue.len() < MAX_PAIRING_QUEUE {
                    self.pairing_queue.push_back((info, decision));
                } else {
                    let _ = decision.send(false);
                    self.record_pairing_failure(&node);
                }
            }
            Event::Publish(v) => self.publish(v),
            Event::Runtime(reply) => {
                let _ = reply.send(tokio::runtime::Handle::current());
            }
        }
        Ok(())
    }
    fn tick(&mut self) {
        let now = Instant::now();
        if self
            .disk
            .next_transfer_expiry()
            .is_some_and(|deadline| deadline <= now)
            && let Err(error) = block_in_place(|| self.disk.expire_transfers(now))
        {
            self.publish(self::error(error));
        }
        if self
            .pairing
            .as_ref()
            .is_some_and(|(_, _, decision)| decision.is_closed())
            && let Some((request, node, _)) = self.pairing.take()
        {
            self.record_pairing_failure(&node);
            self.publish(json!({"type":"PAIR_REQUEST_CANCELLED","request":request}));
            self.advance_pairing();
        }
        if let Err(e) = self.pump_replay() {
            self.publish(error(e));
        }
        if let Err(e) = self.disk.queue.flush_due() {
            self.publish(error(e));
        }
        if self
            .retry
            .as_ref()
            .and_then(|r| r.next)
            .is_some_and(|t| t <= Instant::now())
        {
            self.connect()
        }
        for (core, m) in [(false, &mut self.main), (true, &mut self.core)] {
            if m.next.is_some_and(|t| t <= Instant::now()) {
                m.poll(core, &self.tx)
            }
        }
        for (rel, a) in self.core.changes(120) {
            if let Some(w) = &self.core.watch
                && let Ok(v) = block_in_place(|| files::metadata(&w.root, &rel, a))
            {
                self.core_event("FILE_EVENT", v)
            }
        }
        self.collect_main_changes(160);
    }
    fn collect_main_changes(&mut self, delay: u64) {
        for (rel, a) in self.main.changes(delay) {
            match a {
                "refresh-skipped" => {
                    let skipped = self
                        .main
                        .watch
                        .as_ref()
                        .map(Watch::skipped_files)
                        .transpose();
                    match skipped {
                        Ok(Some(items)) => self.publish(
                            json!({"type":"SYNC_SKIPPED_FILES","items":items,"timestamp":now()}),
                        ),
                        Ok(None) => self.publish(
                            json!({"type":"SYNC_SKIPPED_FILES","items":[],"timestamp":now()}),
                        ),
                        Err(failure) => self.publish(error(failure)),
                    }
                    continue;
                }
                "skip-ignore" | "skip-size" => {
                    self.publish(json!({
                        "type":"SYNC_FILE_SKIPPED",
                        "relativePath":rel,
                        "reason":if a == "skip-size" {"size"} else {"ignore"},
                        "timestamp":now()
                    }));
                    continue;
                }
                "unskip" => {
                    self.publish(json!({
                        "type":"SYNC_FILE_UNSKIPPED",
                        "relativePath":rel,
                        "timestamp":now()
                    }));
                    continue;
                }
                "ignore-error" => {
                    self.publish(error(crate::locale::message("sync.ignore_invalid")));
                    continue;
                }
                _ => {}
            }
            match block_in_place(|| {
                self.disk
                    .local(&rel, a, text(&self.main.scan["self"], "hostName"))
            }) {
                Ok(Some(v)) => {
                    if self.peer.is_some() {
                        self.peer_send(v.clone())
                    }
                    self.activity(v, "outbound")
                }
                Err(e) => self.publish(error(e)),
                _ => {}
            }
        }
    }
}
fn memory() -> (f64, f64, Option<f64>) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::{
            ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX2},
            Threading::GetCurrentProcess,
        };
        // SAFETY: the current process pseudo-handle remains valid and the buffer is sized for the API.
        unsafe {
            let mut m: PROCESS_MEMORY_COUNTERS_EX2 = std::mem::zeroed();
            let n = std::mem::size_of_val(&m) as u32;
            if GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut m).cast(), n) != 0 {
                return (
                    m.WorkingSetSize as f64 / 1048576.,
                    m.PagefileUsage as f64 / 1048576.,
                    (m.PrivateWorkingSetSize > 0)
                        .then_some(m.PrivateWorkingSetSize as f64 / 1048576.),
                );
            }
        }
    }
    (0., 0., None)
}
fn launch(server: network::Server, addr: SocketAddr) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        for delay in [0, 1000, 2000, 4000] {
            tokio::time::sleep(ms(delay)).await;
            let task = tokio::spawn(network::serve(server.clone(), addr));
            let failure = match task.await {
                Ok(Ok(())) => Some("listener stopped unexpectedly".to_owned()),
                Ok(Err(error)) => Some(error.to_string()),
                Err(error) => Some(join_failure("Network listener", error).to_string()),
            };
            if let Some(failure) = failure {
                let _ = server
                    .tx
                    .send(Event::Publish(error(format!("{addr}: {failure}"))))
                    .await;
            }
        }
    })
}
fn legacy_core_addr(configured: Option<&str>) -> Option<SocketAddr> {
    if !cfg!(debug_assertions) {
        return None;
    }
    configured
        .unwrap_or("127.0.0.1:8766")
        .parse::<SocketAddr>()
        .ok()
        .filter(|addr| addr.ip().is_loopback())
}
async fn run(
    tx: Tx,
    mut rx: mpsc::Receiver<Event>,
    ui: async_channel::Sender<V>,
    interval: u64,
    identity: Arc<channel::Identity>,
    mut stop: tokio::sync::oneshot::Receiver<()>,
) {
    let port = std::env::var("ENGINE_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8765);
    let core_addr = legacy_core_addr(std::env::var("RA_CORE_ADDR").ok().as_deref());
    let mut key = zeroize::Zeroizing::new([0; 32]);
    if getrandom::fill(key.as_mut()).is_err() {
        let _ = ui.try_send(error("token"));
        return;
    }
    let server = network::Server {
        tx: tx.clone(),
        port,
        token: Arc::new(zeroize::Zeroizing::new(hex::encode(key.as_ref()))),
        identity: Some(identity.clone()),
        core: false,
    };
    drop(key);
    let mut listener: Option<(SocketAddr, tokio::task::JoinHandle<()>)> = None;
    if let Some(addr) = core_addr {
        launch(
            network::Server {
                core: true,
                ..server.clone()
            },
            addr,
        );
    } else {
        let _ = ui.try_send(error("RA_CORE_ADDR must be loopback"));
    }
    let mut h = Hub {
        voice_watch: false,
        voice_jobs: HashMap::new(),
        pairing: None,
        pairing_queue: VecDeque::new(),
        pairing_backoff: HashMap::new(),
        identity: Some(identity.clone()),
        tx,
        ui,
        port,
        started: Instant::now(),
        clients: HashMap::new(),
        peer: None,
        replay_pending: VecDeque::new(),
        retry: None,
        attempt: None,
        disk: Disk::default(),
        deferred: vec![],
        initial: false,
        diagnostics: false,
        core_addr,
        main: Monitor {
            interval: interval.clamp(5000, 60000),
            next: Some(Instant::now()),
            ..Default::default()
        },
        core: Monitor {
            interval: 4000,
            next: std::env::var("RA_CORE_TAILSCALE_POLL")
                .is_ok_and(|v| v != "off")
                .then(Instant::now),
            ..Default::default()
        },
    };
    match block_in_place(|| {
        Queue::load(
            crate::storage::outbox_path(&identity.dir),
            identity.data_key.clone(),
        )
    }) {
        Ok(q) => h.disk.queue = q,
        Err(e) => h.publish(error(e)),
    }
    let mut tick = tokio::time::interval(ms(40));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut health = tokio::time::interval(ms(1000));
    health.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    health.tick().await;
    loop {
        let watching = h.main.watch.is_some() || h.core.watch.is_some();
        let ticking = watching
            || h.disk.queue.save_pending()
            || (!h.disk.receive_only() && !h.replay_pending.is_empty());
        let deadline = [
            h.main.next.filter(|_| !h.main.scanning),
            h.core.next.filter(|_| !h.core.scanning),
            h.retry.as_ref().and_then(|r| r.next),
            h.disk.next_transfer_expiry(),
        ]
        .into_iter()
        .flatten()
        .min()
        .unwrap_or_else(|| Instant::now() + ms(60000));
        if stop.try_recv() != Err(tokio::sync::oneshot::error::TryRecvError::Empty) {
            break;
        }
        let event = tokio::select! {
        _=&mut stop=>break,
        _=tick.tick(),if ticking=>{h.tick();continue},
        _=tokio::time::sleep_until(deadline.into()),if !watching=>{h.tick();continue},
        _=health.tick(), if h.diagnostics=>{h.diagnose();continue},
        item=rx.recv()=>match item{None=>break,Some(e)=>e}
        };
        if let Event::Scan(false, result) = &event {
            let info = result
                .as_ref()
                .ok()
                .filter(|v| v["connected"] == true && v["self"]["online"] == true)
                .unwrap_or(&V::Null);
            identity.refresh(info);
            let address = text(&info["self"], "tailscaleIp")
                .parse::<std::net::Ipv4Addr>()
                .ok()
                .filter(|ip| ip.octets()[0] == 100 && (64..=127).contains(&ip.octets()[1]))
                .map(|ip| SocketAddr::new(ip.into(), port));
            if listener.as_ref().map(|p| p.0) != address {
                if let Some((_, job)) = listener.take() {
                    job.abort()
                }
                listener = address.map(|addr| (addr, launch(server.clone(), addr)));
            }
            if h.peer.as_ref().is_some_and(|(_, p)| {
                identity.node(text(p, "tailscaleIp")).ok().as_deref() != Some(text(p, "id"))
            }) {
                h.detach();
                h.status("disconnected", "Tailscale");
            }
        }
        if !h.initial && matches!(event, Event::Join(_, Role::Peer, ..)) {
            if h.deferred.len() < 32 {
                h.deferred.push(event)
            }
            continue;
        }
        if let Err(e) = h.handle(event).await {
            h.publish(error(e))
        }
        if h.initial && !h.deferred.is_empty() {
            for e in std::mem::take(&mut h.deferred) {
                if let Err(e) = h.handle(e).await {
                    h.publish(error(e))
                }
            }
        }
    }
    rx.close();
    if let Some(watch) = &mut h.main.watch {
        watch.rx.close();
    }
    h.detach();
    h.collect_main_changes(0);
    if let Err(e) = block_in_place(|| h.disk.shutdown_transfers()) {
        h.publish(error(e));
    }
    // The journal contains both outbox entries and baseline updates.
    if let Err(e) = block_in_place(|| h.disk.queue.flush()) {
        h.publish(error(e));
    }
}
