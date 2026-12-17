use super::*;
use futures_util::{SinkExt, StreamExt};
use std::fs;
use tokio::time::timeout;
use tokio_tungstenite::{connect_async, tungstenite::Message};
fn folder() -> Result<(tempfile::TempDir, Disk)> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().join("repo");
    fs::create_dir(&root)?;
    let mut d = Disk::default();
    d.set(Some(root));
    d.queue = Queue::load(tmp.path().join("queue"))?;
    Ok((tmp, d))
}
#[test]
fn offline_queue_replay_scoped_ack_and_restart() -> Result<()> {
    let (tmp, mut d) = folder()?;
    let root = tmp.path().join("repo");
    fs::write(root.join("a"), "first")?;
    d.local("a", "add", "host")?;
    assert_eq!(d.replay("peer").count(), 0);
    d.bind("peer")?;
    fs::write(root.join("a"), "second")?;
    let m = d.local("a", "change", "host")?.context("event")?;
    assert!(d.local("a", "change", "host")?.is_none());
    let id = text(&m, "syncId");
    d.queue = Queue::load(tmp.path().join("queue"))?;
    assert_eq!(d.replay("peer").next(), Some(&m));
    d.ack("other", id)?;
    d.set(Some(tmp.path().into()));
    d.ack("peer", id)?;
    assert_eq!(d.replay("peer").count(), 0);
    d.set(Some(root));
    assert_eq!(d.replay("peer").count(), 1);
    d.ack("peer", id)?;
    d.queue = Queue::load(tmp.path().join("queue"))?;
    assert_eq!(d.replay("peer").count(), 0);
    Ok(())
}
#[test]
fn apply_conflict_tamper_and_traversal() -> Result<()> {
    let (a, mut from) = folder()?;
    let (b, mut to) = folder()?;
    let src = a.path().join("repo/test.txt");
    let dest = b.path().join("repo/test.txt");
    fs::write(&src, "שלום")?;
    let m = from.local("test.txt", "add", "host")?.context("event")?;
    for path in [
        "../outside",
        "nested/../outside",
        "..\\x",
        "a//b",
        "/abs",
        "C:/test",
        r"\\server\share",
        "a:stream",
        ".git/index",
        "node_modules/x",
        "NUL.txt",
        "dir./x",
    ] {
        let mut bad = m.clone();
        bad["relativePath"] = json!(path);
        assert!(to.apply(&bad).is_err(), "{path}");
    }
    let mut bad = m.clone();
    bad["contentBase64"] = json!("Zm9v");
    assert!(to.apply(&bad).is_err());
    assert!(!dest.exists());
    fs::write(&dest, "protected")?;
    assert!(to.apply(&m)?.is_some());
    assert_eq!(fs::read_to_string(&dest)?, "protected");
    fs::remove_file(&dest)?;
    assert!(to.apply(&m)?.is_none());
    assert!(to.apply(&m)?.is_none());
    assert_eq!(fs::read_to_string(&dest)?, "שלום");
    assert!(to.local("test.txt", "change", "client")?.is_none());
    fs::write(&src, "next")?;
    let next = from
        .local("test.txt", "change", "host")?
        .context("change")?;
    assert!(to.apply(&next)?.is_none());
    fs::write(&dest, "local edit")?;
    assert_eq!(
        to.apply(&m)?.context("conflict")?["type"],
        "SYNC_CONFLICT_EVENT"
    );
    assert_eq!(fs::read_to_string(&dest)?, "local edit");
    assert!(
        to.apply(&json!({"relativePath":"test.txt","action":"unlink"}))
            .is_err()
    );
    assert_eq!(fs::read_to_string(&dest)?, "local edit");
    Ok(())
}
#[test]
fn synced_file_reader_rejects_reparse_points() -> Result<()> {
    use std::os::windows::fs::symlink_file;
    let dir = tempfile::tempdir()?;
    let outside = dir.path().join("outside.txt");
    let link = dir.path().join("link.txt");
    fs::write(&outside, b"not inside the sync root")?;
    if symlink_file(&outside, &link).is_err() {
        return Ok(());
    }
    assert!(files::bytes(&link).is_err());
    Ok(())
}

#[test]
fn snapshot_budget_rejects_file_and_total_size_exhaustion() {
    let max = 2 * 1024 * 1024 * 1024;
    assert!(files::snapshot_budget(0, 0, max));
    assert!(!files::snapshot_budget(0, 0, max + 1));
    assert!(!files::snapshot_budget(1, max - 10, 11));
    assert!(!files::snapshot_budget(100_000, 0, 1));
    assert!(!files::snapshot_budget(0, u64::MAX, 1));
}

#[test]
fn archive_filters_and_metadata() -> Result<()> {
    let (t, _) = folder()?;
    let dir = t.path().join("repo");
    fs::create_dir(dir.join(".git"))?;
    fs::write(dir.join(".git/config"), "ignored")?;
    fs::write(dir.join(".env"), "abc")?;
    let m = files::metadata(&dir, ".env", "add")?;
    assert_eq!(
        m["sha256"],
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let r = files::snapshot(&dir)?;
    let dest = dir.join("export.zip");
    crate::archive::export(std::path::Path::new(text(&r, "filePath")), &dest)?;
    let zip = zip::ZipArchive::new(fs::File::open(dest)?)?;
    assert_eq!(
        zip.file_names().collect::<Result<Vec<_>, _>>()?,
        vec![".env"]
    );
    Ok(())
}
#[test]
fn validation_and_rate() {
    let mut r = Limit::default();
    assert!((0..120).all(|_| r.accept(1)));
    assert!(!r.accept(1));
    let mut v = msg("CHAT_MESSAGE");
    assert!(!valid(&v));
    v["id"] = json!("a");
    v["sender"] = json!("me");
    v["text"] = json!("😀".repeat(5000));
    assert!(valid(&v));
    v["text"] = json!("😀".repeat(5001));
    assert!(!valid(&v));
    assert!(!valid(&json!({"type":"SYNC_READY"})));
    assert!(!valid(
        &json!({"type":"WEBRTC_SIGNAL","mediaKind":"screen","signalType":"offer","cameraSupported":true,"timestamp":0})
    ));
    assert!(!valid(
        &json!({"type":"ENGINE_CONFIG","pollIntervalMs":4999,"timestamp":0})
    ));
}
#[test]
fn discovery_filters_offline_and_duplicates() {
    let p = |host: &str, ip: &str, online: bool| json!({"ID":ip,"HostName":host,"Online":online,"TailscaleIPs":["::1",ip]});
    let v = json!({"BackendState":"Running","Self":p("me","100.64.0.1",true),"Peer":{"a":p("PC","100.64.0.2",true),"b":p("pc","100.64.0.3",true),"c":p("off","100.64.0.4",false),"d":p("self","100.64.0.1",true)}});
    let d = network::discovery(&v, false);
    assert_eq!(d["connected"], true);
    assert_eq!(d["peers"].as_array().map(Vec::len), Some(1));
    assert_eq!(d["self"]["tailscaleIp"], "100.64.0.1");
}
fn hub(tx: Tx, ui: async_channel::Sender<V>) -> Hub {
    Hub {
        identity: None,
        tx,
        ui,
        port: 8765,
        started: Instant::now(),
        clients: HashMap::new(),
        peer: None,
        retry: None,
        attempt: None,
        disk: Disk::default(),
        deferred: vec![],
        initial: true,
        diagnostics: false,
        core_addr: None,
        main: Monitor {
            scan: json!({"peers":[{"id":"other","tailscaleIp":"127.0.0.1","hostName":"other"}]}),
            ..Default::default()
        },
        core: Monitor::default(),
    }
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_loopback_handshake_relay_ping_and_disconnect() -> Result<()> {
    timeout(ms(6000), async {
        let (tx, mut rx) = mpsc::channel(32);
        let (ui, gui) = async_channel::bounded(32);
        let mut h = hub(tx.clone(), ui);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;
        let server = network::Server {
            identity: None,
            tx,
            port: addr.port(),
            token: Arc::new(zeroize::Zeroizing::new("secret".into())),
            core: false,
        };
        let task = tokio::spawn(network::serve_listener(server, listener));
        let route = tokio::spawn(async move {
            while let Some(e) = rx.recv().await {
                h.handle(e).await?
            }
            Ok::<_, anyhow::Error>(())
        });
        let url = format!("ws://{addr}/?role=ui");
        let (mut bad, _) = connect_async(&url).await?;
        bad.send(Message::text(r#"{"type":"UI_AUTH","token":"wrong"}"#))
            .await?;
        assert!(matches!(bad.next().await, Some(Ok(Message::Close(_)))));
        let (mut client, _) = connect_async(&url).await?;
        client
            .send(Message::text(r#"{"type":"UI_AUTH","token":"secret"}"#))
            .await?;
        let read = |m: Message| -> Result<V> { Ok(serde_json::from_str(m.to_text()?)?) };
        assert_eq!(
            read(client.next().await.context("hello")??)?["type"],
            "ENGINE_HELLO"
        );
        client.send(Message::text("not json")).await?;
        assert_eq!(
            read(client.next().await.context("invalid")??)?["type"],
            "ENGINE_ERROR"
        );
        client.send(Message::text(msg("PING").to_string())).await?;
        assert_eq!(read(client.next().await.context("pong")??)?["type"], "PONG");
        let (mut peer, _) = connect_async(format!("ws://{addr}/?role=peer&ip=127.0.0.1")).await?;
        assert_eq!(gui.recv().await?["status"], "connected");
        assert_eq!(
            read(client.next().await.context("status")??)?["type"],
            "PEER_STATUS"
        );
        let chat =
            json!({"type":"CHAT_MESSAGE","timestamp":now(),"id":"1","sender":"Alice","text":"היי"});
        client.send(Message::text(chat.to_string())).await?;
        assert_eq!(read(peer.next().await.context("peer")??)?, chat);
        assert_eq!(gui.recv().await?, chat);
        peer.send(Message::text(chat.to_string())).await?;
        assert_eq!(read(client.next().await.context("client")??)?, chat);
        assert_eq!(gui.recv().await?, chat);
        peer.close(None).await?;
        assert_eq!(gui.recv().await?["status"], "disconnected");
        task.abort();
        route.abort();
        Ok::<_, anyhow::Error>(())
    })
    .await?
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn folder_events_ack_conflict_and_stale_socket() -> Result<()> {
    let (tmp, disk) = folder()?;
    let (tx, _) = mpsc::channel(32);
    let (ui, gui) = async_channel::bounded(32);
    let mut h = hub(tx, ui);
    h.disk = disk;
    let (send, mut peer) = mpsc::channel(32);
    let id = Uuid::new_v4();
    h.handle(Event::Join(
        id,
        Role::Peer,
        "127.0.0.1".into(),
        String::new(),
        send,
        None,
    ))
    .await?;
    assert_eq!(peer.try_recv()?["type"], "SYNC_READY");
    h.frame(
        Uuid::nil(),
        json!({"type":"WATCH_FOLDER","folderPath":tmp.path().join("repo"),"timestamp":now()}),
    )
    .await?;
    peer.try_recv()?;
    let p = tmp.path().join("repo/live.txt");
    fs::write(&p, "hello")?;
    let outbound = timeout(ms(4000), async {
        loop {
            tokio::time::sleep(ms(40)).await;
            h.tick();
            if let Ok(m) = peer.try_recv() {
                break m;
            }
        }
    })
    .await?;
    assert_eq!(outbound["contentBase64"], "aGVsbG8=");
    let feed = std::iter::from_fn(|| gui.try_recv().ok())
        .find(|m| m["type"] == "FILE_SYNC_EVENT")
        .context("feed")?;
    assert!(feed.get("contentBase64").is_none());
    h.frame(
        id,
        json!({"type":"SYNC_ACK","timestamp":now(),"syncId":outbound["syncId"]}),
    )
    .await?;
    assert_eq!(h.disk.replay("other").count(), 0);
    h.frame(id, (*outbound).clone()).await?;
    assert_eq!(peer.try_recv()?["type"], "SYNC_ACK");
    fs::write(&p, "local")?;
    h.frame(id, (*outbound).clone()).await?;
    assert_eq!(peer.try_recv()?["type"], "SYNC_CONFLICT_EVENT");
    assert!(peer.try_recv().is_err());
    h.handle(Event::Gone(id)).await?;
    h.frame(id,json!({"type":"FILE_SYNC_EVENT","timestamp":now(),"action":"unlink","relativePath":"live.txt","originHost":"x"})).await?;
    assert!(p.exists());
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn diagnostics_loopback_health_origin_and_watch_commands() -> Result<()> {
    timeout(ms(6000), async {
        let (tx, mut rx) = mpsc::channel(32);
        let (ui, gui) = async_channel::bounded(32);
        let mut h = hub(tx.clone(), ui);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;
        h.core_addr = Some(addr);
        let server = network::Server {
            identity: None,
            tx,
            port: addr.port(),
            token: Default::default(),
            core: true,
        };
        let task = tokio::spawn(network::serve_listener(server, listener));
        h.diagnose();
        let route = tokio::spawn(async move {
            while let Some(e) = rx.recv().await {
                h.handle(e).await?
            }
            Ok::<_, anyhow::Error>(())
        });
        let health = gui.recv().await?;
        assert_eq!(health["payload"]["service"], "ra-core");
        let url = format!("ws://{addr}/ws");
        use tokio_tungstenite::tungstenite::client::IntoClientRequest;
        let mut request = url.as_str().into_client_request()?;
        request
            .headers_mut()
            .insert("Origin", "https://invalid.example".parse()?);
        assert!(connect_async(request).await.is_err());
        let (mut client, _) = connect_async(&url).await?;
        let tmp = tempfile::tempdir()?;
        for v in [
            json!({"type":"WATCH_FOLDER","path":tmp.path()}),
            json!({"type":"SET_POLL_INTERVAL","intervalMs":2200}),
            json!({"type":"PING"}),
        ] {
            client.send(Message::text(v.to_string())).await?
        }
        let pong: V = serde_json::from_str(client.next().await.context("pong")??.to_text()?)?;
        assert_eq!(pong["type"], "PONG");
        client
            .send(Message::text(r#"{"type":"UNWATCH_FOLDER"}"#))
            .await?;
        route.abort();
        task.abort();
        Ok::<_, anyhow::Error>(())
    })
    .await?
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn outbound_dial_reconnect_and_explicit_stop() -> Result<()> {
    timeout(ms(6000), async {
        let (tx, mut rx) = mpsc::channel(32);
        let (ui, _) = async_channel::bounded(32);
        let mut h = hub(tx, ui);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        h.port = listener.local_addr()?.port();
        h.frame(
            Uuid::nil(),
            json!({"type":"CONNECT_PEER","peerIp":"127.0.0.1","timestamp":0}),
        )
        .await?;
        let (tcp, _) = listener.accept().await?;
        let mut first = tokio_tungstenite::accept_async(tcp).await?;
        h.handle(rx.recv().await.context("attach")?).await?;
        assert!(h.peer.is_some());
        first.close(None).await?;
        h.handle(rx.recv().await.context("lost")?).await?;
        assert!(h.peer.is_none());
        tokio::time::sleep(ms(180)).await;
        h.tick();
        let (tcp, _) = listener.accept().await?;
        let _next = tokio_tungstenite::accept_async(tcp).await?;
        h.handle(rx.recv().await.context("reattach")?).await?;
        assert!(h.peer.is_some());
        h.frame(Uuid::nil(), msg("DISCONNECT_PEER")).await?;
        assert!(h.peer.is_none() && h.retry.is_none());
        Ok::<_, anyhow::Error>(())
    })
    .await?
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_engines_transfer_file_and_commit_receipt() -> Result<()> {
    timeout(ms(8000), async {
        let (a, source) = folder()?;
        let (b, target) = folder()?;
        let (tx1, mut rx1) = mpsc::channel(32);
        let (tx2, mut rx2) = mpsc::channel(32);
        let (ui1, _) = async_channel::bounded(32);
        let (ui2, _) = async_channel::bounded(32);
        let mut left = hub(tx1, ui1);
        let mut right = hub(tx2.clone(), ui2);
        let secure = |dir: &std::path::Path, key: u8| -> Result<_> {
            let i = Arc::new(channel::Identity::new(
                zeroize::Zeroizing::new([key; 32]),
                dir.into(),
            )?);
            i.refresh(&json!({"peers":[{"id":"other","tailscaleIp":"127.0.0.1","online":true}]}));
            Ok(i)
        };
        left.identity = Some(secure(a.path(), 1)?);
        right.identity = Some(secure(b.path(), 2)?);
        left.disk = source;
        right.disk = target;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        left.port = listener.local_addr()?.port();
        let server = network::Server {
            identity: right.identity.clone(),
            tx: tx2,
            port: left.port,
            core: false,
            token: Arc::new(zeroize::Zeroizing::new("test".into())),
        };
        let task = tokio::spawn(network::serve_listener(server, listener));
        left.frame(
            Uuid::nil(),
            json!({"type":"WATCH_FOLDER","folderPath":a.path().join("repo"),"timestamp":now()}),
        )
        .await?;
        left.frame(
            Uuid::nil(),
            json!({"type":"CONNECT_PEER","peerIp":"127.0.0.1","timestamp":now()}),
        )
        .await?;
        let path = a.path().join("repo/actual.txt");
        let dest = b.path().join("repo/actual.txt");
        let mut sent = false;
        let mut tick = tokio::time::interval(ms(40));
        loop {
            tokio::select! {
                Some(e)=rx1.recv()=>left.handle(e).await?,
                Some(e)=rx2.recv()=>right.handle(e).await?,
                _=tick.tick()=>left.tick(),
            }
            if !sent && left.peer.is_some() && right.peer.is_some() {
                fs::write(&path, "בדיקת קצה לקצה")?;
                sent = true;
            }
            if sent && dest.exists() && left.disk.replay("other").count() == 0 {
                break;
            }
        }
        assert_eq!(fs::read(&path)?, fs::read(&dest)?);
        assert!(left.peer.as_ref().is_some_and(|(_, peer)| {
            peer["fingerprint"]
                .as_str()
                .is_some_and(|fp| fp.len() == 64)
        }));
        left.disk.queue = Queue::load(a.path().join("queue"))?;
        assert_eq!(left.disk.replay("other").count(), 0);
        task.abort();
        Ok::<_, anyhow::Error>(())
    })
    .await?
}

#[test]
fn previews_are_local_bounded_and_read_only() -> Result<()> {
    let (tmp, _) = folder()?;
    let root = tmp.path().join("repo");
    fs::write(root.join("a.txt"), "שלום")?;
    fs::write(root.join("binary"), [0, 1, 255])?;
    fs::write(root.join("big"), vec![b'a'; 262145])?;
    assert_eq!(files::preview(&root, "a.txt")?, "שלום".as_bytes());
    for name in ["../other", "binary", "big", "C:/a.txt", ".git/HEAD"] {
        assert!(files::preview(&root, name).is_err())
    }
    Ok(())
}

#[test]
fn media_signal_rejects_malformed_sdp_and_ice_payloads() {
    let base = json!({
        "type":"WEBRTC_SIGNAL",
        "mediaKind":"voice",
        "signalType":"offer",
        "timestamp":now(),
        "sdp":{"type":"offer","sdp":"v=0"}
    });
    assert!(valid(&base));

    let mut bad_sdp = base.clone();
    bad_sdp["sdp"]["type"] = json!("pranswer");
    assert!(!valid(&bad_sdp));

    let mut bad_body = base.clone();
    bad_body["sdp"]["sdp"] = json!({"nested":"not a string"});
    assert!(!valid(&bad_body));

    let mut oversized_sdp = base;
    oversized_sdp["sdp"]["sdp"] = json!("v".repeat(65537));
    assert!(!valid(&oversized_sdp));

    let valid_ice = json!({
        "type":"WEBRTC_SIGNAL",
        "mediaKind":"screen",
        "signalType":"ice-candidate",
        "timestamp":now(),
        "candidate":{"candidate":"candidate:1","sdpMid":"0","sdpMLineIndex":0}
    });
    assert!(valid(&valid_ice));

    let mut bad_ice = valid_ice.clone();
    bad_ice["candidate"]["candidate"] = json!({"nested":"not a string"});
    assert!(!valid(&bad_ice));

    let mut bad_index = valid_ice;
    bad_index["candidate"]["sdpMLineIndex"] = json!(70000);
    assert!(!valid(&bad_index));
}

#[test]
fn media_signal_validation() {
    let mut v = json!({"type":"WEBRTC_SIGNAL","mediaKind":"voice","cameraSupported":true,"signalType":"offer","timestamp":now(),"cameraId":Uuid::new_v4().to_string(),"sdp":{"type":"offer","sdp":"v=0"}});
    assert!(valid(&v));
    v["cameraId"] = json!("invalid");
    assert!(!valid(&v));
    v["mediaKind"] = json!("screen");
    assert!(!valid(&v));
    let mut ice = json!({"type":"WEBRTC_SIGNAL","mediaKind":"screen","signalType":"ice-candidate","timestamp":1,"candidate":{"candidate":"a"}});
    assert!(valid(&ice));
    ice["candidate"]["candidate"] = json!("x".repeat(10001));
    assert!(!valid(&ice));
}

#[tokio::test]
async fn ephemeral_diagnostics_port_reaches_dashboard() -> Result<()> {
    timeout(ms(5000), async {
        let (tx, mut rx) = mpsc::channel(8);
        let (ui, gui) = async_channel::bounded(8);
        let mut h = hub(tx.clone(), ui);
        h.diagnostics = true;
        let server = network::Server {
            identity: None,
            tx,
            port: 0,
            token: Default::default(),
            core: true,
        };
        let task = tokio::spawn(network::serve(server, "127.0.0.1:0".parse()?));
        h.handle(rx.recv().await.context("bound")?).await?;
        assert!(
            h.core_addr
                .is_some_and(|a| a.ip().is_loopback() && a.port() != 0)
        );
        h.handle(rx.recv().await.context("health")?).await?;
        h.handle(rx.recv().await.context("published health")?)
            .await?;
        let response = gui.recv().await?;
        task.abort();
        assert_eq!(response["payload"]["service"], "ra-core");
        Ok::<_, anyhow::Error>(())
    })
    .await?
}

#[tokio::test]
async fn latency_only_tracks_current_peer() -> Result<()> {
    let (tx, _) = mpsc::channel(4);
    let (ui, gui) = async_channel::bounded(4);
    let mut h = hub(tx, ui);
    let active = Uuid::new_v4();
    h.peer = Some((active, json!({"id":"active"})));
    h.handle(Event::PeerLatency(Uuid::new_v4(), 123)).await?;
    assert!(gui.is_empty());
    h.handle(Event::PeerLatency(active, 1520)).await?;
    assert_eq!(gui.try_recv()?["micros"], 1520);
    h.peer = None;
    h.handle(Event::PeerLatency(active, 1521)).await?;
    assert!(gui.is_empty());
    Ok(())
}

#[test]
fn suspended_engine_rejects_commands() {
    let suspended = Engine::stopped();
    assert!(suspended.send(msg("PEER_LIST_REQUEST")).is_err());
    assert!(suspended.send(msg("SNAPSHOT_CREATE")).is_err());
}

#[test]
fn transient_tailscale_scan_error_keeps_the_last_online_snapshot() {
    let previous = json!({
        "connected": true,
        "self": { "online": true, "tailscaleIp": "100.100.100.1" },
        "peers": []
    });
    let failed: Result<serde_json::Value> = Err(anyhow::anyhow!("temporary timeout"));
    let retained = super::scan_for_network(&failed, &previous).expect("keep known-good scan");
    assert!(std::ptr::eq(retained, &previous));

    let disconnected: Result<serde_json::Value> = Ok(json!({
        "connected": false,
        "self": { "online": false },
        "peers": []
    }));
    assert!(super::scan_for_network(&disconnected, &previous).is_none());
}
