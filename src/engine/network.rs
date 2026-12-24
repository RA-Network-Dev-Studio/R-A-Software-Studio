use super::*;
use axum::{
    Json, Router,
    extract::{
        ConnectInfo, Query, State,
        ws::{CloseFrame, Message, WebSocketUpgrade},
    },
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use futures_util::{SinkExt, StreamExt};
use std::{
    collections::HashSet,
    fs,
    io::{Read, Seek, SeekFrom},
    net::{Ipv4Addr, SocketAddr},
    path::PathBuf,
    time::SystemTime,
};
use subtle::ConstantTimeEq;
use tokio::{net::TcpListener, time::timeout};
use tokio_tungstenite::tungstenite::{Message as Out, protocol::WebSocketConfig};

pub fn discovery(v: &V, core: bool) -> V {
    let convert = |p: &V, own: bool| -> Option<V> {
        let ip = p["TailscaleIPs"]
            .as_array()?
            .iter()
            .filter_map(V::as_str)
            .find(|ip| core || ip.parse::<Ipv4Addr>().is_ok())?;
        let dns = text(p, "DNSName");
        let dns = if core { dns } else { dns.trim_end_matches('.') };
        let host = [
            text(p, "HostName").trim(),
            dns.split('.').next().unwrap_or(""),
            ip,
        ]
        .into_iter()
        .find(|name| !name.is_empty())
        .unwrap_or(ip);
        let mut peer = json!({"id":text(p,"ID"),"hostName":host,"dnsName":dns,"tailscaleIp":ip,"os":text(p,"OS"),"online":p["Online"]==true,"active":own||p["Active"]==true});
        if !core && text(p, "ID").is_empty() {
            peer["id"] = json!(format!("peer-{ip}"))
        }
        if !core && p["LastSeen"].is_string() {
            peer["lastSeen"] = p["LastSeen"].clone()
        }
        Some(peer)
    };
    let own = convert(&v["Self"], true).unwrap_or_default();
    let mut ips = HashSet::new();
    let mut peers: Vec<_> = v["Peer"]
        .as_object()
        .into_iter()
        .flat_map(|p| p.values())
        .filter_map(|p| convert(p, false))
        .filter(|p| {
            p["online"] == true
                && (core
                    || (p["tailscaleIp"] != own["tailscaleIp"]
                        && ips.insert(p["tailscaleIp"].clone())))
        })
        .collect();
    if !core {
        peers.sort_by_key(|p| text(p, "hostName").to_lowercase())
    }
    json!({"connected":v["BackendState"]=="Running"&&!own.is_null(),"backendState":v["BackendState"].as_str().unwrap_or("Stopped"),"self":own,"peers":peers,"checkedAt":now()})
}
pub async fn scan(core: bool) -> Result<V> {
    use tokio::io::AsyncReadExt;
    // Normal operation uses the protected local Windows service pipe. An
    // explicit CLI override is retained for older installations and test rigs.
    #[cfg(any(debug_assertions, test))]
    let program = std::env::var_os("TAILSCALE_BIN");
    #[cfg(not(any(debug_assertions, test)))]
    let program: Option<std::ffi::OsString> = None;
    let Some(program) = program else {
        return timeout(ms(if core { 3000 } else { 5500 }), async {
            use http_body_util::{BodyExt, Empty, Limited};
            use hyper_util::rt::TokioIo;
            let pipe = tokio::net::windows::named_pipe::ClientOptions::new()
                .open(r"\\.\pipe\ProtectedPrefix\Administrators\Tailscale\tailscaled")
                .context("Tailscale אינו זמין")?;
            let (mut sender, connection) =
                hyper::client::conn::http1::handshake(TokioIo::new(pipe)).await?;
            let driver = tokio::spawn(connection);
            let abort = driver.abort_handle();
            struct Guard(tokio::task::AbortHandle);
            impl Drop for Guard {
                fn drop(&mut self) {
                    self.0.abort();
                }
            }
            let _guard = Guard(abort);
            let request = hyper::Request::get("/localapi/v0/status")
                .header("Host", "local-tailscaled.sock")
                .header("Connection", "close")
                .body(Empty::<bytes::Bytes>::new())?;
            let reply = sender.send_request(request).await?;
            ensure!(
                reply.status().is_success(),
                "Tailscale · {}",
                reply.status()
            );
            let buf = Limited::new(reply.into_body(), 4194304)
                .collect()
                .await
                .map_err(|e| anyhow::anyhow!("{e}"))?
                .to_bytes();
            let data: V = serde_json::from_slice(&buf)?;
            ensure!(data.is_object(), "Tailscale JSON");
            Ok(discovery(&data, core))
        })
        .await?;
    };
    let mut cmd = tokio::process::Command::new(program);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    let mut child = cmd
        .args(["status", "--json"])
        .kill_on_drop(true)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .context("Tailscale אינו זמין")?;
    let mut buf = Vec::new();
    timeout(ms(if core { 3000 } else { 5500 }), async {
        child
            .stdout
            .take()
            .context("stdout")?
            .take(4194305)
            .read_to_end(&mut buf)
            .await?;
        ensure!(
            buf.len() <= 4194304 && child.wait().await?.success(),
            "Tailscale offline"
        );
        let v: V = serde_json::from_slice(&buf)?;
        ensure!(v.is_object(), "Tailscale JSON");
        Ok(discovery(&v, core))
    })
    .await?
}

#[derive(Clone)]
pub struct Server {
    pub tx: Tx,
    pub port: u16,
    pub token: Arc<zeroize::Zeroizing<String>>,
    pub identity: Option<Arc<channel::Identity>>,
    pub core: bool,
}
fn reply(v: V) -> Response {
    (
        [
            ("cache-control", "no-store"),
            ("x-content-type-options", "nosniff"),
        ],
        Json(v),
    )
        .into_response()
}
async fn health(State(s): State<Server>, headers: HeaderMap) -> Response {
    if headers.contains_key("origin") {
        return StatusCode::FORBIDDEN.into_response();
    }
    if s.identity.is_some()
        && !headers
            .get("authorization")
            .is_some_and(|h| bool::from(h.as_bytes().ct_eq(s.token.as_bytes())))
    {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let (tx, rx) = tokio::sync::oneshot::channel();
    if s.tx.try_send(Event::Health(tx)).is_ok()
        && let Ok(Ok(v)) = timeout(ms(1400), rx).await
    {
        return reply(v);
    }
    StatusCode::SERVICE_UNAVAILABLE.into_response()
}
fn tailnet_ip(ip: std::net::IpAddr) -> bool {
    matches!(ip.to_canonical(), std::net::IpAddr::V4(v4) if u32::from(v4) & 0xffc00000 == 0x64400000)
}
async fn endpoint(
    State(s): State<Server>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
    upgrade: Result<WebSocketUpgrade, axum::extract::ws::rejection::WebSocketUpgradeRejection>,
) -> Response {
    if headers.contains_key("origin") {
        return StatusCode::FORBIDDEN.into_response();
    }
    let ip = addr.ip().to_canonical();
    let local = ip.is_loopback();
    let Ok(ws) = upgrade else {
        return if local && !s.core {
            reply(
                json!({"service":"ra-studio-engine","version":VERSION,"port":s.port,"status":"ok"}),
            )
        } else {
            StatusCode::NOT_FOUND.into_response()
        };
    };
    if !s.core && q.get("role").is_some_and(|r| r == "presence") {
        let Some(keys) = s.identity.as_ref() else {
            return StatusCode::FORBIDDEN.into_response();
        };
        if (!tailnet_ip(ip) && !(cfg!(test) && local))
            || keys
                .node(&ip.to_string())
                .ok()
                .and_then(|id| keys.fingerprint(&id))
                .is_none()
        {
            return StatusCode::FORBIDDEN.into_response();
        }
        return ws.max_frame_size(512).max_message_size(512).on_upgrade(
            move |mut sock| async move {
                let _ = serve_presence(&mut sock, &s, &ip.to_string()).await;
            },
        );
    }
    let role = if s.core {
        if !local {
            return StatusCode::FORBIDDEN.into_response();
        }
        Role::Core
    } else if local && q.get("role").is_some_and(|r| r == "ui") {
        Role::Ui
    } else if q.get("role").is_some_and(|r| r == "peer")
        && (tailnet_ip(ip) || (cfg!(test) && local))
    {
        Role::Peer
    } else {
        return StatusCode::FORBIDDEN.into_response();
    };
    if role == Role::Peer && !cfg!(test) && s.identity.is_none() {
        return StatusCode::FORBIDDEN.into_response();
    }
    let limit = if s.core {
        65536
    } else {
        21 * 1024 * 1024 + 8192
    };
    ws.max_frame_size(limit)
        .max_message_size(limit)
        .on_upgrade(move |sock| {
            session(
                sock,
                s,
                role,
                ip.to_string(),
                q.get("displayName").cloned().unwrap_or_default(),
            )
        })
}
#[derive(Debug, PartialEq)]
enum ChunkAckAction {
    Ignore,
    Send(V, u64),
    Finished(u64),
    Failed(String),
}
#[derive(Clone, Copy)]
enum ChunkWait {
    Begin,
    Data(u64),
    End,
}
enum ChunkSource {
    Base64,
    File {
        root: PathBuf,
        path: PathBuf,
        modified: SystemTime,
    },
}
pub(super) struct ChunkSender {
    message: Arc<V>,
    transfer_id: String,
    sync_id: String,
    total_bytes: u64,
    total_chunks: u64,
    offset: u64,
    waiting: ChunkWait,
    source: ChunkSource,
}
impl ChunkSender {
    pub(super) fn new(message: Arc<V>) -> Result<Option<Self>> {
        if text(&message, "type") != "FILE_SYNC_EVENT"
            || !matches!(text(&message, "action"), "add" | "change")
        {
            return Ok(None);
        }
        let mut message = (*message).clone();
        let (total_bytes, source) = if let Some(encoded) = message["contentBase64"].as_str() {
            (
                base64_len(encoded).context("invalid file payload encoding")?,
                ChunkSource::Base64,
            )
        } else {
            let root = PathBuf::from(text(&message, "_sourceRoot"));
            ensure!(root.is_absolute(), "invalid transfer source root");
            let relative_path = text(&message, "relativePath");
            let (path, total_bytes, sha256) = files::source_for_transfer(&root, relative_path)?;
            let modified = fs::metadata(&path)?.modified()?;
            message["hash"] = json!(sha256);
            (
                total_bytes,
                ChunkSource::File {
                    root,
                    path,
                    modified,
                },
            )
        };
        if total_bytes <= FILE_CHUNK_BYTES as u64 && matches!(&source, ChunkSource::Base64) {
            return Ok(None);
        }
        ensure!(total_bytes <= 15 * 1024 * 1024, "oversized file payload");
        let sync_id = text(&message, "syncId").to_owned();
        let transfer_id = Uuid::parse_str(&sync_id)?.to_string();
        ensure!(
            text(&message, "hash").len() == 64
                && text(&message, "hash")
                    .bytes()
                    .all(|byte| byte.is_ascii_hexdigit()),
            "invalid file transfer metadata"
        );
        Ok(Some(Self {
            message: Arc::new(message),
            transfer_id,
            sync_id,
            total_bytes,
            total_chunks: total_bytes.div_ceil(FILE_CHUNK_BYTES as u64),
            offset: 0,
            waiting: ChunkWait::Begin,
            source,
        }))
    }
    pub(super) fn begin(&self) -> V {
        json!({
            "type":"FILE_CHUNK",
            "phase":"begin",
            "timestamp":now(),
            "transferId":self.transfer_id,
            "syncId":self.sync_id,
            "relativePath":self.message["relativePath"],
            "action":self.message["action"],
            "originHost":self.message["originHost"],
            "totalBytes":self.total_bytes,
            "totalChunks":self.total_chunks,
            "sha256":self.message["hash"]
        })
    }
    fn abort(&self) -> V {
        json!({"type":"FILE_CHUNK","phase":"abort","transferId":self.transfer_id,"timestamp":now()})
    }
    fn next_message(&mut self) -> Result<V> {
        if self.offset == self.total_bytes {
            if let ChunkSource::File {
                root,
                path: _,
                modified: _,
            } = &self.source
            {
                let (_, size, sha256) =
                    files::source_for_transfer(root, text(&self.message, "relativePath"))?;
                ensure!(
                    size == self.total_bytes && sha256 == text(&self.message, "hash"),
                    "transfer source changed"
                );
            }
            self.waiting = ChunkWait::End;
            return Ok(json!({
                "type":"FILE_CHUNK",
                "phase":"end",
                "timestamp":now(),
                "transferId":self.transfer_id,
                "sha256":self.message["hash"]
            }));
        }
        let size = (self.total_bytes - self.offset).min(FILE_CHUNK_BYTES as u64) as usize;
        let offset = self.offset;
        let data = match &self.source {
            ChunkSource::Base64 => {
                decode_base64_range(text(&self.message, "contentBase64"), offset, size)?
            }
            ChunkSource::File { path, modified, .. } => {
                let mut file = fs::File::open(path)?;
                let before = file.metadata()?;
                ensure!(
                    before.len() == self.total_bytes && before.modified()? == *modified,
                    "transfer source changed"
                );
                file.seek(SeekFrom::Start(offset))?;
                let mut data = vec![0; size];
                file.read_exact(&mut data)?;
                let after = file.metadata()?;
                ensure!(
                    before.len() == after.len() && before.modified()? == after.modified()?,
                    "transfer source changed"
                );
                data
            }
        };
        let next_offset = offset + size as u64;
        self.waiting = ChunkWait::Data(next_offset);
        Ok(json!({
            "type":"FILE_CHUNK",
            "phase":"data",
            "timestamp":now(),
            "transferId":self.transfer_id,
            "chunkIndex":offset / FILE_CHUNK_BYTES as u64,
            "totalChunks":self.total_chunks,
            "offset":offset,
            "contentBase64":STANDARD.encode(data)
        }))
    }
    fn acknowledge(&mut self, message: &V) -> Result<ChunkAckAction> {
        if text(message, "type") != "FILE_CHUNK_ACK"
            || text(message, "transferId") != self.transfer_id
        {
            return Ok(ChunkAckAction::Ignore);
        }
        if let Some(error) = message["error"].as_str() {
            return Ok(ChunkAckAction::Failed(error.to_owned()));
        }
        let next_offset = message["nextOffset"]
            .as_u64()
            .context("missing acknowledged offset")?;
        match self.waiting {
            ChunkWait::Begin => {
                ensure!(
                    next_offset <= self.total_bytes
                        && (next_offset == self.total_bytes
                            || next_offset % FILE_CHUNK_BYTES as u64 == 0),
                    "invalid resume offset"
                );
                if message["complete"] == true {
                    ensure!(next_offset == self.total_bytes, "invalid completed offset");
                    return Ok(ChunkAckAction::Finished(self.total_bytes));
                }
                self.offset = next_offset;
                Ok(ChunkAckAction::Send(self.next_message()?, self.offset))
            }
            ChunkWait::Data(expected) => {
                ensure!(next_offset == expected, "invalid chunk acknowledgement");
                self.offset = expected;
                Ok(ChunkAckAction::Send(self.next_message()?, self.offset))
            }
            ChunkWait::End => {
                ensure!(
                    message["complete"] == true && next_offset == self.total_bytes,
                    "invalid completion acknowledgement"
                );
                Ok(ChunkAckAction::Finished(self.total_bytes))
            }
        }
    }
    fn progress(&self, bytes: u64) -> V {
        let progress_percent = if self.total_bytes == 0 {
            100.0
        } else {
            ((bytes as f64 / self.total_bytes as f64) * 100.0).round()
        };
        json!({
            "type":"FILE_TRANSFER_PROGRESS",
            "timestamp":now(),
            "transferId":self.transfer_id,
            "relativePath":self.message["relativePath"],
            "direction":"outbound",
            "bytesTransferred":bytes,
            "totalBytes":self.total_bytes,
            "progressPercent":progress_percent
        })
    }
}
fn base64_len(encoded: &str) -> Option<u64> {
    if encoded.is_empty() {
        return Some(0);
    }
    if !encoded.len().is_multiple_of(4) {
        return None;
    }
    let padding = encoded.ends_with("==") as u64 * 2
        + (encoded.ends_with('=') && !encoded.ends_with("==")) as u64;
    Some((encoded.len() as u64 / 4) * 3 - padding)
}
fn decode_base64_range(encoded: &str, offset: u64, size: usize) -> Result<Vec<u8>> {
    let group_offset = (offset / 3) * 4;
    let prefix = (offset % 3) as usize;
    let encoded_size = (prefix + size).div_ceil(3) * 4;
    let start = usize::try_from(group_offset)?;
    let end = start.saturating_add(encoded_size).min(encoded.len());
    let decoded = STANDARD.decode(encoded.get(start..end).context("invalid base64 range")?)?;
    ensure!(decoded.len() >= prefix + size, "truncated file payload");
    Ok(decoded[prefix..prefix + size].to_vec())
}
fn handle_chunk_ack(
    sender: &mut Option<ChunkSender>,
    pending: &mut Option<V>,
    message: &V,
    tx: &Tx,
) -> bool {
    if text(message, "type") != "FILE_CHUNK_ACK" {
        return false;
    }
    let Some(active) = sender.as_mut() else {
        return true;
    };
    match active.acknowledge(message) {
        Ok(ChunkAckAction::Ignore) => {}
        Ok(ChunkAckAction::Send(next, bytes)) => {
            *pending = Some(next);
            let _ = tx.try_send(Event::Publish(active.progress(bytes)));
        }
        Ok(ChunkAckAction::Finished(bytes)) => {
            let _ = tx.try_send(Event::Publish(active.progress(bytes)));
            *sender = None;
        }
        Ok(ChunkAckAction::Failed(reason)) => {
            let _ = tx.try_send(Event::Publish(error(format!(
                "File transfer was rejected: {reason}"
            ))));
            *pending = Some(active.abort());
            *sender = None;
        }
        Err(_) => {
            let _ = tx.try_send(Event::Publish(error(
                "The peer returned an invalid file-transfer acknowledgement.",
            )));
            *pending = Some(active.abort());
            *sender = None;
        }
    }
    true
}
fn chunk_timeout(message: &V, fallback: Duration) -> Duration {
    if text(message, "type") != "FILE_CHUNK" || text(message, "phase") != "data" {
        return fallback;
    }
    let bytes = text(message, "contentBase64").len() as u64;
    ms(2000 + (bytes / (128 * 1024) as u64) * 1000).min(ms(15000))
}
fn session_message(secure: &mut Option<snow::TransportState>, message: &V) -> Result<Message> {
    if let Some(transport) = secure.as_mut() {
        Ok(Message::Binary(channel::encode(transport, message)?))
    } else {
        Ok(Message::Text(message.to_string().into()))
    }
}
fn dial_message(secure: &mut Option<snow::TransportState>, message: &V) -> Result<Out> {
    if let Some(transport) = secure.as_mut() {
        Ok(Out::Binary(channel::encode(transport, message)?))
    } else {
        Ok(Out::Text(message.to_string().into()))
    }
}
async fn session(
    mut sock: axum::extract::ws::WebSocket,
    s: Server,
    role: Role,
    ip: String,
    mut display_name: String,
) {
    if role == Role::Ui || (role == Role::Core && s.identity.is_some()) {
        let auth = timeout(ms(5000), sock.recv()).await;
        let ok = if let Ok(Some(Ok(Message::Text(b)))) = auth
            && b.len() <= 1024
            && let Ok(v) = serde_json::from_str::<V>(&b)
        {
            v["type"] == "UI_AUTH"
                && !s.token.is_empty()
                && bool::from(text(&v, "token").as_bytes().ct_eq(s.token.as_bytes()))
        } else {
            false
        };
        if !ok {
            let _ = sock.send(policy()).await;
            return;
        }
    }
    let mut secure = if role == Role::Peer
        && let Some(keys) = &s.identity
    {
        let Ok(_slot) = keys.handshakes.try_acquire() else {
            return;
        };
        if keys.node(&ip).is_err() {
            let Ok(devices) = scan(false).await else {
                return;
            };
            keys.refresh(&devices);
            if keys.node(&ip).is_err() {
                return;
            }
            if s.tx.send(Event::Scan(false, Ok(devices))).await.is_err() {
                return;
            }
        }
        match timeout(
            ms(70000),
            keys.handshake(&mut sock, &ip, false, "", &s.tx, true),
        )
        .await
        {
            Ok(Ok((t, name))) => {
                display_name = name;
                Some(t)
            }
            Ok(Err(failure)) if failure.to_string() == "peer key changed" => {
                let _ =
                    s.tx.send(Event::Publish(json!({
                        "type":"PEER_KEY_CHANGED",
                        "ip":ip,
                        "timestamp":now()
                    })))
                    .await;
                return;
            }
            _ => return,
        }
    } else {
        None
    };
    let (
        send,
        ClientOutput {
            control: mut rx,
            files: mut file_rx,
            mut file_policy,
        },
    ) = Client::channel(8);
    let id = Uuid::new_v4();
    if s.tx
        .send(Event::Join(id, role, ip, display_name, send, None))
        .await
        .is_err()
    {
        return;
    }
    let mut rate = Limit::default();
    let mut ping = tokio::time::interval(ms(25000));
    ping.tick().await;
    let mut pong = Instant::now();
    let mut probe = None;
    let mut chunk_sender: Option<ChunkSender> = None;
    let mut pending_chunk = None;
    let mut ack_deadline = None;
    let mut active_generation = None;
    loop {
        if active_generation.is_some_and(|generation| !file_policy.borrow().allows(generation)) {
            // Retain the durable outbox entry so an interrupted transfer can be replayed.
            if let Some(sender) = chunk_sender.take() {
                pending_chunk = Some(sender.abort());
            }
            ack_deadline = None;
            active_generation = None;
        }
        let (out, send_timeout) = if let Some(message) = pending_chunk.take() {
            ack_deadline = chunk_sender.as_ref().map(|_| Instant::now() + ms(15000));
            let send_timeout = chunk_timeout(&message, ms(2000));
            let Ok(out) = session_message(&mut secure, &message) else {
                break;
            };
            (out, send_timeout)
        } else {
            tokio::select! {
                change=file_policy.changed()=>{
                    if change.is_err(){break}
                    continue
                },
                _=tokio::time::sleep_until(ack_deadline.unwrap_or_else(|| Instant::now()+ms(60000)).into()),if ack_deadline.is_some()=>break,
                item=rx.recv()=>match item {
                    Some(value) => {
                        let Ok(out) = session_message(&mut secure, &value) else { break };
                        (out, ms(2000))
                    }
                    None=>break
                },
                item=file_rx.recv(), if chunk_sender.is_none()=>match item {
                    Some(queued) if file_policy.borrow().allows(queued.generation) => {
                        let message = match ChunkSender::new(queued.message.clone()) {
                            Ok(Some(sender)) => {
                                let begin = sender.begin();
                                let _ = s.tx.try_send(Event::Publish(sender.progress(0)));
                                chunk_sender = Some(sender);
                                active_generation = Some(queued.generation);
                                ack_deadline = Some(Instant::now() + ms(15000));
                                begin
                            }
                            Ok(None) => (*queued.message).clone(),
                            Err(failure) => {
                                let _ = s.tx.try_send(Event::Publish(error(failure)));
                                break;
                            }
                        };
                        if !file_policy.borrow().allows(queued.generation) { continue; }
                        let send_timeout = chunk_timeout(&message, ms(2000));
                        let Ok(out) = session_message(&mut secure, &message) else {
                            break;
                        };
                        (out, send_timeout)
                    }
                    Some(_)=>continue,
                    None=>break
                },
                _=ping.tick()=>{
                    if pong.elapsed()>ms(60000){break}
                    probe=(role==Role::Peer).then(Instant::now);
                    (Message::Ping(Default::default()),ms(2000))
                },
                input=sock.recv()=>match input{
                    Some(Ok(Message::Binary(bytes))) if secure.is_some()=>{
                        if !rate.accept(){break}
                        let Some(transport)=secure.as_mut()else{break};
                        let Ok(message)=channel::decode(transport,&bytes)else{break};
                        let matches_transfer=chunk_sender.as_ref().is_some_and(|sender| text(&message,"transferId")==sender.transfer_id);
                        if handle_chunk_ack(&mut chunk_sender,&mut pending_chunk,&message,&s.tx){
                            if matches_transfer{ack_deadline=None}
                            continue
                        }
                        if s.tx.send(Event::Frame(id,message)).await.is_err(){break}
                        continue
                    },
                    Some(Ok(Message::Text(bytes))) if secure.is_none()=>{
                        if !rate.accept(){let _=sock.send(policy()).await;break}
                        match serde_json::from_str::<V>(&bytes) {
                            Ok(message) => {
                                let matches_transfer=chunk_sender.as_ref().is_some_and(|sender| text(&message,"transferId")==sender.transfer_id);
                                if handle_chunk_ack(&mut chunk_sender,&mut pending_chunk,&message,&s.tx){
                                    if matches_transfer{ack_deadline=None}
                                    continue
                                }
                                if s.tx.send(Event::Frame(id,message)).await.is_err(){break}
                                continue
                            }
                            Err(_) if role==Role::Ui =>
                                (Message::Text(error("Malformed JSON payload received from UI.").to_string().into()),ms(2000)),
                            Err(_) => continue,
                        }
                    },
                    Some(Ok(Message::Pong(_)))=>{
                        pong=Instant::now();
                        if let Some(elapsed)=probe.take(){
                            let _=s.tx.try_send(Event::PeerLatency(id,elapsed.elapsed().as_micros() as u64));
                        }
                        continue
                    },
                    Some(Ok(Message::Ping(bytes)))=>(Message::Pong(bytes),ms(2000)),
                    _=>break
                }
            }
        };
        if !matches!(timeout(send_timeout, sock.send(out)).await, Ok(Ok(()))) {
            break;
        }
    }
    let _ = s.tx.send(Event::Gone(id)).await;
}
fn policy() -> Message {
    Message::Close(Some(CloseFrame {
        code: 1008,
        reason: "policy".into(),
    }))
}
pub async fn serve(s: Server, addr: SocketAddr) -> Result<()> {
    ensure!(
        !s.core || addr.ip().is_loopback(),
        "diagnostics must use loopback"
    );
    let listener = TcpListener::bind(addr).await?;
    if s.core && addr.port() == 0 {
        let _ = s.tx.send(Event::CoreBound(listener.local_addr()?)).await;
    }
    serve_listener(s, listener).await
}
pub(super) async fn serve_listener(s: Server, listener: TcpListener) -> Result<()> {
    let routes = if s.core {
        Router::new()
            .route("/health", get(health))
            .route("/ws", get(endpoint))
    } else {
        Router::new().fallback(endpoint)
    };

    axum::serve(
        listener,
        routes
            .with_state(s)
            .into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}
pub async fn dial(
    tx: Tx,
    ip: String,
    port: u16,
    own: V,
    name: String,
    attempt: Uuid,
    identity: Option<Arc<channel::Identity>>,
) -> Result<()> {
    ensure!(
        cfg!(test) || identity.is_some(),
        "peer authentication required"
    );
    if let Some(keys) = &identity {
        keys.node(&ip)?;
    }
    let mut url = url::Url::parse(&format!("ws://{ip}:{port}"))?;
    url.query_pairs_mut()
        .append_pair("role", "peer")
        .append_pair("ip", text(&own, "tailscaleIp"));
    let opts = WebSocketConfig::default()
        .max_message_size(Some(21 * 1024 * 1024 + 8192))
        .max_frame_size(Some(21 * 1024 * 1024 + 8192));
    let (mut sock, _) = timeout(
        ms(6000),
        tokio_tungstenite::connect_async_with_config(url.as_str(), Some(opts), true),
    )
    .await??;
    let mut secure = if let Some(keys) = &identity {
        Some(
            timeout(
                ms(70000),
                keys.handshake(&mut sock, &ip, true, &name, &tx, true),
            )
            .await??
            .0,
        )
    } else {
        None
    };
    let (
        send,
        ClientOutput {
            control: mut rx,
            files: mut file_rx,
            mut file_policy,
        },
    ) = Client::channel(8);
    let id = Uuid::new_v4();
    tx.send(Event::Join(
        id,
        Role::Peer,
        ip,
        String::new(),
        send,
        Some(attempt),
    ))
    .await?;
    let mut rate = Limit::default();
    let mut tick = tokio::time::interval(ms(25000));
    let mut last = Instant::now();
    let mut probe = None;
    let mut chunk_sender: Option<ChunkSender> = None;
    let mut pending_chunk = None;
    let mut ack_deadline = None;
    let mut active_generation = None;
    loop {
        if active_generation.is_some_and(|generation| !file_policy.borrow().allows(generation)) {
            // Retain the durable outbox entry so an interrupted transfer can be replayed.
            if let Some(sender) = chunk_sender.take() {
                pending_chunk = Some(sender.abort());
            }
            ack_deadline = None;
            active_generation = None;
        }
        let (out, send_timeout) = if let Some(message) = pending_chunk.take() {
            ack_deadline = chunk_sender.as_ref().map(|_| Instant::now() + ms(15000));
            let send_timeout = chunk_timeout(&message, ms(6000));
            let Ok(out) = dial_message(&mut secure, &message) else {
                break;
            };
            (out, send_timeout)
        } else {
            tokio::select! {
                change=file_policy.changed()=>{
                    if change.is_err(){break}
                    continue
                },
                _=tokio::time::sleep_until(ack_deadline.unwrap_or_else(|| Instant::now()+ms(60000)).into()),if ack_deadline.is_some()=>break,
                message=rx.recv()=>match message {
                    Some(value) => {
                        let Ok(out) = dial_message(&mut secure, &value) else { break };
                        (out, ms(6000))
                    }
                    None=>break
                },
                message=file_rx.recv(), if chunk_sender.is_none()=>match message {
                    Some(queued) if file_policy.borrow().allows(queued.generation) => {
                        let message = match ChunkSender::new(queued.message.clone()) {
                            Ok(Some(sender)) => {
                                let begin = sender.begin();
                                let _ = tx.try_send(Event::Publish(sender.progress(0)));
                                chunk_sender = Some(sender);
                                active_generation = Some(queued.generation);
                                ack_deadline = Some(Instant::now() + ms(15000));
                                begin
                            }
                            Ok(None) => (*queued.message).clone(),
                            Err(failure) => {
                                let _ = tx.try_send(Event::Publish(error(failure)));
                                break;
                            }
                        };
                        if !file_policy.borrow().allows(queued.generation) { continue; }
                        let send_timeout = chunk_timeout(&message, ms(6000));
                        let Ok(out) = dial_message(&mut secure, &message) else {
                            break;
                        };
                        (out, send_timeout)
                    }
                    Some(_)=>continue,
                    None=>break
                },
                _=tick.tick()=>{
                    if last.elapsed()>ms(60000){break}
                    probe=Some(Instant::now());
                    (Out::Ping(Default::default()),ms(6000))
                },
                incoming=sock.next()=>match incoming{
                    Some(Ok(Out::Binary(bytes))) if secure.is_some()=>{
                        if !rate.accept(){break}
                        let Some(transport)=secure.as_mut()else{break};
                        let Ok(message)=channel::decode(transport,&bytes)else{break};
                        let matches_transfer=chunk_sender.as_ref().is_some_and(|sender| text(&message,"transferId")==sender.transfer_id);
                        if handle_chunk_ack(&mut chunk_sender,&mut pending_chunk,&message,&tx){
                            if matches_transfer{ack_deadline=None}
                            continue
                        }
                        if tx.send(Event::Frame(id,message)).await.is_err(){break}
                        continue
                    },
                    Some(Ok(Out::Text(bytes))) if secure.is_none()=>{
                        if !rate.accept(){break}
                        if let Ok(message)=serde_json::from_str::<V>(&bytes) {
                            let matches_transfer=chunk_sender.as_ref().is_some_and(|sender| text(&message,"transferId")==sender.transfer_id);
                            if handle_chunk_ack(&mut chunk_sender,&mut pending_chunk,&message,&tx){
                                if matches_transfer{ack_deadline=None}
                                continue
                            }
                            if tx.send(Event::Frame(id,message)).await.is_err(){break}
                        }
                        continue
                    },
                    Some(Ok(Out::Ping(bytes)))=>(Out::Pong(bytes),ms(6000)),
                    Some(Ok(Out::Pong(_)))=>{
                        last=Instant::now();
                        if let Some(elapsed)=probe.take(){
                            let _=tx.try_send(Event::PeerLatency(id,elapsed.elapsed().as_micros() as u64));
                        }
                        continue
                    },
                    _=>break
                }
            }
        };
        if !matches!(timeout(send_timeout, sock.send(out)).await, Ok(Ok(()))) {
            break;
        }
    }
    let _ = tx.send(Event::Gone(id)).await;
    Ok(())
}

#[cfg(test)]
#[tokio::test]
async fn native_status_when_service_is_available() -> Result<()> {
    if std::env::var_os("RA_TEST_SERVICE").is_some() {
        let status = scan(false).await?;
        assert!(status["peers"].is_array() && status["backendState"].is_string());
    }
    Ok(())
}

async fn serve_presence(
    sock: &mut axum::extract::ws::WebSocket,
    server: &Server,
    ip: &str,
) -> Result<()> {
    let keys = server.identity.as_ref().context("presence identity")?;
    let _listener = keys.listeners.try_acquire()?;
    let (mut transport, _) = timeout(
        ms(6000),
        keys.handshake(sock, ip, false, "", &server.tx, false),
    )
    .await??;
    let mut state = keys.voice.subscribe();
    let mut ping = tokio::time::interval(ms(25000));
    ping.tick().await;
    loop {
        let joined = *state.borrow_and_update();
        let mut data = [0; 17];
        let n = transport.write_message(&[u8::from(joined)], &mut data)?;
        timeout(
            ms(2500),
            sock.send(Message::Binary(data[..n].to_vec().into())),
        )
        .await??;
        tokio::select! {
            result = state.changed() => { result?; }
            _ = ping.tick() => {},
            input = sock.recv() => match input {
                Some(Ok(Message::Pong(_))) => {},
                _ => return Ok(()),
            },
        }
    }
}

pub(super) async fn observe_presence(
    tx: &Tx,
    ip: &str,
    port: u16,
    keys: &channel::Identity,
) -> Result<()> {
    let options = WebSocketConfig::default()
        .max_message_size(Some(512))
        .max_frame_size(Some(512));
    let (mut sock, _) = timeout(
        ms(4500),
        tokio_tungstenite::connect_async_with_config(
            format!("ws://{ip}:{port}/?role=presence"),
            Some(options),
            true,
        ),
    )
    .await??;
    let (mut state, _) =
        timeout(ms(6000), keys.handshake(&mut sock, ip, true, "", tx, false)).await??;
    let mut last = None;
    while let Some(packet) = timeout(ms(32000), sock.next()).await? {
        let Out::Binary(packet) = packet? else { break };
        ensure!(packet.len() == 17, "presence packet");
        let mut out = [0; 17];
        ensure!(
            state.read_message(&packet, &mut out)? == 1 && out[0] <= 1,
            "presence state"
        );
        let joined = out[0] == 1;
        if last != Some(joined) {
            last = Some(joined);
            tx.send(Event::VoiceSeen(ip.to_owned(), joined)).await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod chunk_tests {
    use super::*;
    use crate::engine::files::Disk;
    use sha2::{Digest, Sha256};
    use std::{fs, path::Path};
    use tempfile::TempDir;

    fn disk(temp: &TempDir) -> Result<Disk> {
        let root = temp.path().join("repo");
        fs::create_dir(&root)?;
        let mut disk = Disk::default();
        disk.set(Some(root))?;
        Ok(disk)
    }

    fn event(bytes: &[u8], name: &str, host: &str) -> V {
        json!({
            "type":"FILE_SYNC_EVENT",
            "timestamp":now(),
            "syncId":Uuid::new_v4().to_string(),
            "originHost":host,
            "relativePath":name,
            "action":"add",
            "hash":hex::encode(Sha256::digest(bytes)),
            "contentBase64":STANDARD.encode(bytes)
        })
    }

    async fn transfer(message: Arc<V>, receiver: &mut Disk, disconnect_after: u64) -> Result<()> {
        let mut sender = ChunkSender::new(message.clone())?.context("chunk sender")?;
        let begin = sender.begin();
        assert!(valid(&begin));
        let outcome = receiver.apply_chunk("peer", &begin)?;
        assert!(valid(&outcome.acknowledgement));
        assert!(valid(&outcome.progress));
        let ChunkAckAction::Send(mut next, _) = sender.acknowledge(&outcome.acknowledgement)?
        else {
            anyhow::bail!("receiver did not acknowledge transfer start");
        };
        let mut chunks = 0u64;
        let mut resumed = false;
        loop {
            assert!(valid(&next));
            if text(&next, "phase") == "end" {
                let outcome = receiver.apply_chunk("peer", &next)?;
                let sync_acknowledgement = outcome
                    .sync_acknowledgement
                    .context("missing commit acknowledgement")?;
                assert_eq!(sync_acknowledgement["hash"], message["hash"]);
                assert!(valid(&outcome.progress));
                assert_eq!(
                    sender.acknowledge(&outcome.acknowledgement)?,
                    ChunkAckAction::Finished(
                        message["contentBase64"]
                            .as_str()
                            .map_or(0, |data| { base64_len(data).unwrap_or_default() })
                    )
                );
                break;
            }
            let size = STANDARD.decode(text(&next, "contentBase64"))?.len() as u64;
            let outcome = receiver.apply_chunk("peer", &next)?;
            assert!(valid(&outcome.acknowledgement));
            assert!(valid(&outcome.progress));
            tokio::time::sleep(Duration::from_secs_f64(size as f64 * 8.0 / 5_000_000.0)).await;
            chunks += 1;
            let ChunkAckAction::Send(following, _) =
                sender.acknowledge(&outcome.acknowledgement)?
            else {
                anyhow::bail!("receiver did not acknowledge file chunk");
            };
            next = following;
            if chunks == disconnect_after && !resumed {
                sender = ChunkSender::new(message.clone())?.context("resumed chunk sender")?;
                let begin = sender.begin();
                let outcome = receiver.apply_chunk("peer", &begin)?;
                let next_offset = outcome.acknowledgement["nextOffset"]
                    .as_u64()
                    .context("missing resume offset")?;
                let ChunkAckAction::Send(resumed_chunk, _) =
                    sender.acknowledge(&outcome.acknowledgement)?
                else {
                    anyhow::bail!("receiver did not resume transfer");
                };
                assert_eq!(resumed_chunk["offset"].as_u64(), Some(next_offset));
                next = resumed_chunk;
                resumed = true;
            }
        }
        assert!(resumed, "test transfer did not exercise resume");
        Ok(())
    }

    #[test]
    fn sender_emits_256_kib_chunks_and_resumes_from_acknowledged_offset() -> Result<()> {
        let bytes = vec![b'x'; FILE_CHUNK_BYTES * 2 + 19];
        let message = Arc::new(event(&bytes, "large.bin", "host"));
        let mut sender = ChunkSender::new(message)?.context("chunk sender")?;
        assert_eq!(sender.begin()["totalChunks"], 3);
        let first = sender.acknowledge(&json!({
            "type":"FILE_CHUNK_ACK",
            "timestamp":now(),
            "transferId":sender.transfer_id,
            "nextOffset":FILE_CHUNK_BYTES
        }))?;
        let ChunkAckAction::Send(chunk, _) = first else {
            anyhow::bail!("missing first chunk");
        };
        assert_eq!(chunk["phase"], "data");
        assert_eq!(chunk["offset"], FILE_CHUNK_BYTES);
        assert_eq!(
            STANDARD.decode(text(&chunk, "contentBase64"))?.len(),
            FILE_CHUNK_BYTES
        );
        Ok(())
    }

    #[test]
    fn sender_reads_the_latest_large_file_only_when_transmission_starts() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let mut disk = disk(&temp)?;
        disk.queue = crate::engine::files::Queue::load(temp.path().join("queue"), None)?;
        disk.bind("peer")?;
        let root = disk.root.as_ref().context("workspace root")?;
        let path = root.join("large.bin");
        fs::write(&path, vec![b'a'; FILE_CHUNK_BYTES * 2])?;
        disk.local("large.bin", "add", "host")?
            .context("queued event")?;
        disk.queue.flush()?;
        assert!(
            disk.replay("peer")
                .next()
                .is_some_and(|event| event.get("contentBase64").is_none())
        );
        assert!(
            disk.replay("peer")
                .next()
                .is_some_and(|event| event.get("_sourceRoot").is_none())
        );
        disk.queue = crate::engine::files::Queue::load(temp.path().join("queue"), None)?;
        fs::write(&path, vec![b'b'; FILE_CHUNK_BYTES * 2])?;
        let queued = disk.replay_event("peer", 0)?.context("replayed event")?;
        let sender = ChunkSender::new(Arc::new(queued))?.context("chunk sender")?;
        let latest_hash = hex::encode(Sha256::digest(vec![b'b'; FILE_CHUNK_BYTES * 2]));
        assert_eq!(sender.begin()["sha256"], latest_hash);
        let transfer_id = sender.transfer_id.clone();
        let mut sender = sender;
        let ChunkAckAction::Send(chunk, _) = sender.acknowledge(&json!({
            "type":"FILE_CHUNK_ACK",
            "timestamp":now(),
            "transferId":transfer_id,
            "nextOffset":0
        }))?
        else {
            anyhow::bail!("missing first chunk");
        };
        assert_eq!(
            STANDARD.decode(text(&chunk, "contentBase64"))?,
            vec![b'b'; FILE_CHUNK_BYTES]
        );
        Ok(())
    }

    async fn joined(events: &mut mpsc::Receiver<Event>) -> Result<Client> {
        while let Some(event) = events.recv().await {
            if let Event::Join(_, Role::Peer, _, _, client, _) = event {
                return Ok(client);
            }
        }
        anyhow::bail!("transport closed before joining")
    }

    async fn chunk_frame(events: &mut mpsc::Receiver<Event>, phase: &str) -> Result<V> {
        while let Some(event) = events.recv().await {
            match event {
                Event::Frame(_, frame) if frame["type"] == "FILE_CHUNK" => {
                    assert!(valid(&frame));
                    assert_eq!(frame["phase"], phase);
                    return Ok(frame);
                }
                Event::Gone(_) => anyhow::bail!("transport disconnected"),
                _ => {}
            }
        }
        anyhow::bail!("transport closed before receiving chunk")
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn both_transports_cancel_partial_files_and_free_receiver_slots() -> Result<()> {
        timeout(ms(10000), async {
            let (server_tx, mut server_events) = mpsc::channel(32);
            let (dial_tx, mut dial_events) = mpsc::channel(32);
            let listener = TcpListener::bind("127.0.0.1:0").await?;
            let port = listener.local_addr()?.port();
            let server = tokio::spawn(serve_listener(
                Server {
                    tx: server_tx,
                    port,
                    token: Default::default(),
                    identity: None,
                    core: false,
                },
                listener,
            ));
            let dialer = tokio::spawn(dial(
                dial_tx,
                "127.0.0.1".into(),
                port,
                json!({"tailscaleIp":"127.0.0.1"}),
                "test".into(),
                Uuid::new_v4(),
                None,
            ));
            let server_client = joined(&mut server_events).await?;
            let dial_client = joined(&mut dial_events).await?;
            let temp = tempfile::tempdir()?;
            let mut receiver = disk(&temp)?;
            let bytes = vec![7; FILE_CHUNK_BYTES * 2 + 19];
            let transfers = temp.path().join("repo/.studio-snapshots/.transfers");

            for index in 0..5 {
                let (sender, receiving_client, events, peer) = if index % 2 == 0 {
                    (&dial_client, &server_client, &mut server_events, "dial")
                } else {
                    (&server_client, &dial_client, &mut dial_events, "session")
                };
                let name = format!("partial-{index}.bin");
                assert!(sender.try_send(Arc::new(event(&bytes, &name, peer))));
                let begin = chunk_frame(events, "begin").await?;
                let start = receiver.apply_chunk(peer, &begin)?;
                assert!(receiving_client.try_send(Arc::new(start.acknowledgement)));
                let data = chunk_frame(events, "data").await?;
                receiver.apply_chunk(peer, &data)?;
                assert_eq!(fs::read_dir(&transfers)?.count(), 1);

                sender.pause_files(true);
                let abort = chunk_frame(events, "abort").await?;
                assert_eq!(abort["transferId"], begin["transferId"]);
                let mut malformed = abort.clone();
                malformed["relativePath"] = json!("ignored.bin");
                assert!(!valid(&malformed));
                if index == 2 {
                    // Simulate an undelivered cancel. The later delete still clears the buffer.
                    receiver.apply(peer, &json!({"relativePath":name,"action":"unlink"}))?;
                } else {
                    receiver.abort_chunk("different-peer", text(&abort, "transferId"))?;
                    assert_eq!(fs::read_dir(&transfers)?.count(), 1);
                    receiver.abort_chunk(peer, text(&abort, "transferId"))?;
                    receiver.abort_chunk(peer, text(&abort, "transferId"))?;
                }
                assert_eq!(fs::read_dir(&transfers)?.count(), 0);
                sender.pause_files(false);
            }

            let abandoned = ChunkSender::new(Arc::new(event(&bytes, "idle.bin", "dial")))?
                .context("chunk sender")?;
            receiver.apply_chunk("dial", &abandoned.begin())?;
            let deadline = receiver.next_transfer_expiry().context("expiry")?;
            receiver.expire_transfers(deadline - ms(1))?;
            assert_eq!(fs::read_dir(&transfers)?.count(), 1);
            receiver.expire_transfers(deadline)?;
            assert_eq!(fs::read_dir(&transfers)?.count(), 0);

            transfer(
                Arc::new(event(&bytes, "complete.bin", "peer")),
                &mut receiver,
                1,
            )
            .await?;
            assert_eq!(fs::read(temp.path().join("repo/complete.bin"))?, bytes);
            assert_eq!(fs::read_dir(transfers)?.count(), 0);
            server.abort();
            dialer.abort();
            Ok::<_, anyhow::Error>(())
        })
        .await?
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn bidirectional_15_mib_transfer_resumes_over_rate_limited_link() -> Result<()> {
        // The simulated 5 Mbps link needs about 26 s. The rest absorbs slow CI disks.
        timeout(ms(120_000), async {
            let left_temp = tempfile::tempdir()?;
            let right_temp = tempfile::tempdir()?;
            let mut left = disk(&left_temp)?;
            let mut right = disk(&right_temp)?;
            let bytes = vec![b'z'; 15 * 1024 * 1024];
            let left_to_right = Arc::new(event(&bytes, "from-left.bin", "left"));
            let right_to_left = Arc::new(event(&bytes, "from-right.bin", "right"));
            let (left_result, right_result) = tokio::join!(
                transfer(left_to_right, &mut right, 16),
                transfer(right_to_left, &mut left, 20)
            );
            left_result?;
            right_result?;
            assert_eq!(
                fs::read(right_temp.path().join("repo/from-left.bin"))?,
                bytes
            );
            assert_eq!(
                fs::read(left_temp.path().join("repo/from-right.bin"))?,
                bytes
            );
            assert!(
                Path::new(&right_temp.path().join("repo/.studio-snapshots/.transfers")).is_dir()
            );
            Ok::<_, anyhow::Error>(())
        })
        .await?
    }
}
