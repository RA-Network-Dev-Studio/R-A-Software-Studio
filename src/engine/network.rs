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
use futures_util::{SinkExt, StreamExt};
use std::{
    collections::HashSet,
    net::{Ipv4Addr, SocketAddr},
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
            || headers.contains_key("origin")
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
        let origin = headers
            .get("origin")
            .map_or("", |h| h.to_str().unwrap_or("invalid"))
            .trim()
            .to_lowercase();
        if !local
            || !matches!(
                origin.as_str(),
                "" | "null" | "file://" | "http://127.0.0.1:5173" | "http://localhost:5173"
            )
        {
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
    if role == Role::Peer
        && (headers.contains_key("origin") || (!cfg!(test) && s.identity.is_none()))
    {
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
            _ => return,
        }
    } else {
        None
    };
    let (send, mut rx) = mpsc::channel(8);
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
    loop {
        let out = tokio::select! {
                item=rx.recv()=>match item{Some(v)=>if let Some(t)=secure.as_mut(){match channel::encode(t,&v){Ok(data)=>Message::Binary(data),Err(_)=>break}}else{Message::Text(v.to_string().into())},None=>break},
                _=ping.tick()=>{
                    if pong.elapsed()>ms(60000){break}
                    probe=(role==Role::Peer).then(Instant::now);
                    Message::Ping(Default::default())
                },
                input=sock.recv()=>match input{
                Some(Ok(Message::Binary(b))) if secure.is_some()=>{
        if !rate.accept(){break}
        let Some(t)=secure.as_mut()else{break};
        let Ok(m)=channel::decode(t,&b)else{break};
        if s.tx.send(Event::Frame(id,m)).await.is_err(){break}continue
        },
        Some(Ok(Message::Text(b))) if secure.is_none()=>{
                if !rate.accept(){let _=sock.send(policy()).await;break}
                match serde_json::from_str::<V>(&b){Ok(m)=>{if s.tx.send(Event::Frame(id,m)).await.is_err(){break}continue},Err(_)if role==Role::Ui=>Message::Text(error("Malformed JSON payload received from UI.").to_string().into()),_=>continue}
                },
                Some(Ok(Message::Pong(_)))=>{pong=Instant::now();
                    if let Some(t)=probe.take(){
                        let _=s.tx.try_send(Event::PeerLatency(id,t.elapsed().as_micros() as u64));
                    }
                    continue},
                Some(Ok(Message::Ping(b)))=>Message::Pong(b),
                _=>break}
                };
        if !matches!(timeout(ms(2000), sock.send(out)).await, Ok(Ok(()))) {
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
    let (send, mut rx) = mpsc::channel(8);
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
    loop {
        let out = tokio::select! {
                       m=rx.recv()=>match m{Some(m)=>if let Some(t)=secure.as_mut(){match channel::encode(t,&m){Ok(data)=>Out::Binary(data),Err(_)=>break}}else{Out::Text(m.to_string().into())},None=>break},
                       _=tick.tick()=>{if last.elapsed()>ms(60000){break}probe=Some(Instant::now());Out::Ping(Default::default())},
                       incoming=sock.next()=>match incoming{
                       Some(Ok(Out::Binary(b))) if secure.is_some()=>{
        if !rate.accept(){break}
        let Some(t)=secure.as_mut()else{break};
        let Ok(m)=channel::decode(t,&b)else{break};
        if tx.send(Event::Frame(id,m)).await.is_err(){break}continue
        },
        Some(Ok(Out::Text(b))) if secure.is_none()=>{if !rate.accept(){break}
                if let Ok(m)=serde_json::from_str(&b)&&tx.send(Event::Frame(id,m)).await.is_err(){break}continue},
                       Some(Ok(Out::Ping(b)))=>Out::Pong(b),
                       Some(Ok(Out::Pong(_)))=>{last=Instant::now();
                        if let Some(t)=probe.take(){
                            let _=tx.try_send(Event::PeerLatency(id,t.elapsed().as_micros() as u64));
                        }
                        continue},_=>break}
                       };
        if !matches!(timeout(ms(6000), sock.send(out)).await, Ok(Ok(()))) {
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
