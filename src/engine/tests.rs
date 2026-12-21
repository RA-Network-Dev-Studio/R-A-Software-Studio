use super::*;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use futures_util::{SinkExt, StreamExt};
use sha2::{Digest, Sha256};
use std::fs;
use tokio::time::timeout;
use tokio_tungstenite::{connect_async, tungstenite::Message};
fn folder() -> Result<(tempfile::TempDir, Disk)> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().join("repo");
    fs::create_dir(&root)?;
    let mut d = Disk::default();
    d.queue = Queue::load(tmp.path().join("queue"), None)?;
    d.set(Some(root))?;
    Ok((tmp, d))
}
fn incoming_file(relative_path: &str, content: &[u8], sync_id: &str) -> V {
    json!({
        "type":"FILE_SYNC_EVENT",
        "timestamp":now(),
        "syncId":sync_id,
        "action":"add",
        "relativePath":relative_path,
        "originHost":"remote-peer",
        "hash":hex::encode(Sha256::digest(content)),
        "contentBase64":STANDARD.encode(content)
    })
}
#[test]
fn workspace_ignore_files_and_size_limit_report_skipped_reasons() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().join("repo");
    fs::create_dir_all(root.join("logs"))?;
    fs::create_dir_all(root.join("secrets"))?;
    fs::create_dir_all(root.join("bin"))?;
    fs::write(root.join(".gitignore"), "logs/\n*.tmp\n")?;
    fs::write(root.join(".rastudioignore"), "secrets/\n")?;
    fs::write(root.join("logs/app.log"), "ignored by gitignore")?;
    fs::write(root.join("secrets/key.txt"), "ignored by studio rules")?;
    fs::write(root.join("cache.tmp"), "ignored by pattern")?;
    fs::write(root.join("bin/output"), "ignored by default")?;
    let large = fs::File::create(root.join("large.bin"))?;
    large.set_len(15 * 1024 * 1024 + 1)?;

    let (_, skipped) = files::IgnoreRules::load(&root, false)?;
    assert_eq!(skipped.get("logs"), Some(&files::SkipReason::IgnoreRule));
    assert_eq!(skipped.get("secrets"), Some(&files::SkipReason::IgnoreRule));
    assert_eq!(
        skipped.get("cache.tmp"),
        Some(&files::SkipReason::IgnoreRule)
    );
    assert_eq!(skipped.get("bin"), Some(&files::SkipReason::IgnoreRule));
    assert_eq!(
        skipped.get("large.bin"),
        Some(&files::SkipReason::SizeLimit)
    );
    let watcher = files::Watch::start(root.clone(), false)?;
    let listed = watcher.skipped_files()?;
    assert!(
        listed.iter().any(|item| {
            text(item, "relativePath") == "logs" && text(item, "reason") == "ignore"
        })
    );
    assert!(listed.iter().any(|item| {
        text(item, "relativePath") == "large.bin" && text(item, "reason") == "size"
    }));

    fs::write(root.join(".gitignore"), "logs/\n")?;
    let (rules, refreshed) = files::IgnoreRules::load(&root, false)?;
    assert!(!refreshed.contains_key("cache.tmp"));
    assert!(rules.reason(&root.join("cache.tmp"), false).is_none());
    Ok(())
}
#[test]
fn sensitive_remote_file_is_quarantined_until_approved() -> Result<()> {
    let (tmp, mut disk) = folder()?;
    let root = disk.root.clone().context("workspace root")?;
    let content = br#"{"version":"2","tasks":[]}"#;
    let event = incoming_file(".vscode/tasks.json", content, "sensitive-task-file");
    let approval = disk.apply("peer", &event)?.context("approval event")?;
    assert_eq!(text(&approval, "type"), "PENDING_FILE_APPROVAL");
    assert!(!root.join(".vscode/tasks.json").exists());
    assert!(!root.join(".studio-snapshots").exists());
    assert!(tmp.path().join(".ra-studio-quarantine").is_dir());
    assert_eq!(disk.pending_approvals().len(), 1);
    disk.approve_pending(text(&approval, "id"))?;
    assert_eq!(fs::read(root.join(".vscode/tasks.json"))?, content);
    assert!(disk.pending_approvals().is_empty());
    Ok(())
}
#[test]
fn receive_only_is_workspace_scoped_and_holds_incoming_files() -> Result<()> {
    let (_tmp, mut disk) = folder()?;
    let root = disk.root.clone().context("workspace root")?;
    disk.set_receive_only(true)?;
    assert!(disk.receive_only());
    fs::write(root.join("local.txt"), "local-only")?;
    assert!(disk.local("local.txt", "add", "local-host")?.is_none());
    let event = incoming_file("incoming.txt", b"remote", "receive-only-file");
    let approval = disk.apply("peer", &event)?.context("approval event")?;
    assert!(!root.join("incoming.txt").exists());
    let mut reopened = Disk::default();
    reopened.queue = Queue::load(_tmp.path().join("queue"), None)?;
    reopened.set(Some(root.clone()))?;
    assert!(reopened.receive_only());
    assert_eq!(reopened.pending_approvals().len(), 1);
    reopened.approve_pending(text(&approval, "id"))?;
    assert_eq!(fs::read(root.join("incoming.txt"))?, b"remote");
    let second_root = _tmp.path().join("other-workspace");
    fs::create_dir(&second_root)?;
    reopened.set(Some(second_root))?;
    assert!(!reopened.receive_only());
    Ok(())
}
#[tokio::test]
async fn join_failure_does_not_expose_panic_payload() {
    let task = tokio::spawn(async { panic!("fixture panic payload") });
    let failure = join_failure("Network listener", task.await.unwrap_err());
    assert_eq!(failure.to_string(), "Network listener task panicked");
}
#[test]
fn legacy_loopback_listener_is_debug_only() {
    assert_eq!(
        legacy_core_addr(Some("127.0.0.1:8766")).is_some(),
        cfg!(debug_assertions)
    );
    assert!(legacy_core_addr(Some("192.0.2.1:8766")).is_none());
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
    let id = text(&m, "syncId").to_owned();
    d.queue.flush()?;
    d.queue = Queue::load(tmp.path().join("queue"), None)?;
    assert_eq!(d.replay_event("peer", 0)?, Some(m));
    d.ack_with_hash("other", &id, None)?;
    d.set(Some(tmp.path().into()))?;
    d.ack_with_hash("peer", &id, None)?;
    assert_eq!(d.replay("peer").count(), 0);
    d.set(Some(root))?;
    assert_eq!(d.replay("peer").count(), 1);
    d.ack_with_hash("peer", &id, None)?;
    d.queue.flush()?;
    d.queue = Queue::load(tmp.path().join("queue"), None)?;
    assert_eq!(d.replay("peer").count(), 0);
    Ok(())
}
#[test]
fn outbox_coalesces_repeated_changes_for_one_path() -> Result<()> {
    let (tmp, mut disk) = folder()?;
    disk.bind("peer")?;
    let path = tmp.path().join("repo/large.bin");
    fs::write(&path, vec![b'a'; 1024 * 1024])?;
    let first = disk
        .local("large.bin", "add", "host")?
        .context("first event")?;
    assert!(first.get("contentBase64").is_none());
    assert!(first["_sourceRoot"].is_string());
    fs::write(&path, vec![b'b'; 1024 * 1024])?;
    disk.local("large.bin", "change", "host")?;
    assert_eq!(disk.replay("peer").count(), 1);
    let queued = disk.replay("peer").next().context("queued event")?;
    assert!(queued.get("contentBase64").is_none());
    assert!(queued.get("_sourceRoot").is_none());
    Ok(())
}
#[test]
fn outbox_replay_reads_latest_file_contents() -> Result<()> {
    let (tmp, mut disk) = folder()?;
    disk.bind("peer")?;
    let path = tmp.path().join("repo/large.bin");
    fs::write(&path, vec![b'a'; 1024 * 1024])?;
    disk.local("large.bin", "add", "host")?;
    fs::write(&path, b"latest")?;
    disk.queue.flush()?;
    disk.queue = Queue::load(tmp.path().join("queue"), None)?;
    let queued = disk.replay_event("peer", 0)?.context("queued event")?;
    use base64::Engine as _;
    let payload = base64::engine::general_purpose::STANDARD
        .decode(queued["contentBase64"].as_str().context("content")?)?;
    assert!(
        payload == b"latest",
        "replay did not read the latest file state"
    );
    let sync_id = text(&queued, "syncId").to_owned();
    disk.ack_with_hash("peer", &sync_id, None)?;
    let (_remote_tmp, mut remote) = folder()?;
    fs::write(
        remote
            .root
            .as_ref()
            .context("remote root")?
            .join("large.bin"),
        b"remote",
    )?;
    let remote_edit = remote
        .local("large.bin", "add", "peer")?
        .context("remote edit")?;
    assert!(disk.apply("peer", &remote_edit)?.is_none());
    assert_eq!(fs::read(path)?, b"remote");
    Ok(())
}
#[test]
fn outbox_replay_converts_a_deleted_file_to_unlink() -> Result<()> {
    let (tmp, mut disk) = folder()?;
    disk.bind("peer")?;
    let path = tmp.path().join("repo/large.bin");
    fs::write(&path, "queued")?;
    disk.local("large.bin", "add", "host")?;
    fs::remove_file(&path)?;
    let event = disk.replay_event("peer", 0)?.context("queued event")?;
    assert_eq!(event["action"], "unlink");
    assert!(event.get("contentBase64").is_none());
    disk.ack_with_hash("peer", text(&event, "syncId"), None)?;
    let (_remote_tmp, mut remote) = folder()?;
    fs::write(
        remote
            .root
            .as_ref()
            .context("remote root")?
            .join("large.bin"),
        b"restored",
    )?;
    let remote_add = remote
        .local("large.bin", "add", "peer")?
        .context("remote add")?;
    assert!(disk.apply("peer", &remote_add)?.is_none());
    assert_eq!(fs::read(path)?, b"restored");
    Ok(())
}
#[test]
fn outbox_metadata_stays_small_for_many_large_files() -> Result<()> {
    let (tmp, mut disk) = folder()?;
    disk.bind("peer")?;
    for index in 0..32 {
        let name = format!("large-{index}.bin");
        fs::write(tmp.path().join("repo").join(&name), vec![b'x'; 1024 * 1024])?;
        disk.local(&name, "add", "host")?;
    }
    let metadata_bytes: usize = disk
        .replay("peer")
        .map(|event| serde_json::to_vec(event).map(|event| event.len()))
        .collect::<std::result::Result<Vec<_>, _>>()?
        .into_iter()
        .sum();
    assert_eq!(disk.replay("peer").count(), 32);
    assert!(
        metadata_bytes < 1_000_000,
        "metadata outbox used {metadata_bytes} bytes"
    );
    disk.queue.flush()?;
    let journal = tmp.path().join("queue").with_extension("journal");
    assert!(fs::metadata(journal)?.len() < 1_000_000);
    disk.queue = Queue::load(tmp.path().join("queue"), None)?;
    assert_eq!(disk.replay("peer").count(), 32);
    Ok(())
}
#[test]
fn outbox_persistence_is_debounced() -> Result<()> {
    let (tmp, mut disk) = folder()?;
    let outbox = tmp.path().join("queue");
    let journal = outbox.with_extension("journal");
    disk.bind("peer")?;
    fs::write(tmp.path().join("repo/a"), "queued")?;
    disk.local("a", "add", "host")?;
    assert!(!outbox.exists());
    assert!(!journal.exists());
    std::thread::sleep(Duration::from_millis(400));
    disk.queue.flush_due()?;
    assert!(journal.exists());
    let restored = Queue::load(outbox, None)?;
    let mut reopened = Disk::default();
    reopened.queue = restored;
    reopened.set(Some(tmp.path().join("repo")))?;
    assert_eq!(reopened.replay("peer").count(), 1);
    Ok(())
}
#[test]
fn legacy_outbox_payloads_migrate_to_metadata_only_storage() -> Result<()> {
    let (tmp, _) = folder()?;
    let outbox = tmp.path().join("queue");
    let workspace = tmp.path().join("repo");
    let legacy = json!({
        "workspaces": [[workspace.to_string_lossy(), "peer"]],
        "events": [{
            "workspace": workspace,
            "peerId": "peer",
            "message": {
                "type": "FILE_SYNC_EVENT",
                "timestamp": now(),
                "syncId": "legacy-sync",
                "originHost": "host",
                "relativePath": "a",
                "action": "add",
                "hash": "0".repeat(64),
                "contentBase64": "bGVnYWN5"
            }
        }],
        "baselines": {}
    });
    crate::vault::save_with(
        &outbox,
        crate::vault::QUEUE,
        serde_json::to_vec(&legacy)?,
        None,
    )?;
    let _ = Queue::load(outbox.clone(), None)?;
    let migrated: serde_json::Value =
        serde_json::from_slice(&crate::vault::read(&outbox, crate::vault::QUEUE, false)?)?;
    assert!(
        migrated["events"][0]["message"]
            .get("contentBase64")
            .is_none()
    );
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
        assert!(to.apply("peer", &bad).is_err(), "{path}");
    }
    let mut bad = m.clone();
    bad["contentBase64"] = json!("Zm9v");
    assert!(to.apply("peer", &bad).is_err());
    assert!(!dest.exists());
    fs::write(&dest, "protected")?;
    assert!(to.apply("peer", &m)?.is_some());
    assert_eq!(fs::read_to_string(&dest)?, "protected");
    fs::remove_file(&dest)?;
    assert!(to.apply("peer", &m)?.is_none());
    assert!(to.apply("peer", &m)?.is_none());
    assert_eq!(fs::read_to_string(&dest)?, "שלום");
    assert!(to.local("test.txt", "change", "client")?.is_none());
    fs::write(&src, "next")?;
    let next = from
        .local("test.txt", "change", "host")?
        .context("change")?;
    assert!(to.apply("peer", &next)?.is_none());
    fs::write(&dest, "local edit")?;
    assert_eq!(
        to.apply("peer", &m)?.context("conflict")?["type"],
        "SYNC_CONFLICT_EVENT"
    );
    assert_eq!(fs::read_to_string(&dest)?, "local edit");
    assert!(
        to.apply(
            "peer",
            &json!({"relativePath":"test.txt","action":"unlink"})
        )
        .is_err()
    );
    assert_eq!(fs::read_to_string(&dest)?, "local edit");
    Ok(())
}
#[test]
fn conflict_copies_are_preserved_and_resolutions_are_explicit() -> Result<()> {
    let (_sender_temp, mut sender) = folder()?;
    let (_receiver_temp, mut receiver) = folder()?;
    let sender_root = sender.root.clone().context("sender root")?;
    let receiver_root = receiver.root.clone().context("receiver root")?;
    let source = sender_root.join("shared.txt");
    let destination = receiver_root.join("shared.txt");
    sender.bind("receiver")?;
    receiver.bind("sender")?;

    fs::write(&source, "baseline")?;
    let baseline = sender
        .local("shared.txt", "add", "sender")?
        .context("baseline event")?;
    assert!(receiver.apply("peer", &baseline)?.is_none());

    fs::write(&destination, "local edit")?;
    fs::write(&source, "remote edit")?;
    let remote = sender
        .local("shared.txt", "change", "sender")?
        .context("remote event")?;
    let conflict = receiver.apply("peer", &remote)?.context("conflict event")?;
    assert_eq!(conflict["type"], "SYNC_CONFLICT_EVENT");
    assert_eq!(fs::read_to_string(&destination)?, "local edit");
    let conflict_path = text(&conflict, "conflictPath");
    assert!(conflict_path.contains(".conflict-sender-"));
    assert_eq!(fs::read(receiver_root.join(conflict_path))?, b"remote edit");
    assert!(receiver.local(conflict_path, "add", "receiver")?.is_none());

    receiver.resolve_conflict(
        text(&conflict, "relativePath"),
        conflict_path,
        text(&conflict, "localHash"),
        text(&conflict, "remoteHash"),
        "accept-remote",
        "receiver",
    )?;
    assert_eq!(fs::read(&destination)?, b"remote edit");

    fs::write(&source, "next remote edit")?;
    let next = sender
        .local("shared.txt", "change", "sender")?
        .context("next remote event")?;
    assert!(receiver.apply("peer", &next)?.is_none());
    assert_eq!(fs::read(&destination)?, b"next remote edit");

    fs::write(&destination, "keep this edit")?;
    fs::write(&source, "conflicting remote edit")?;
    let remote = sender
        .local("shared.txt", "change", "sender")?
        .context("second conflict event")?;
    let conflict = receiver
        .apply("peer", &remote)?
        .context("second conflict")?;
    let outbound = receiver
        .resolve_conflict(
            text(&conflict, "relativePath"),
            text(&conflict, "conflictPath"),
            text(&conflict, "localHash"),
            text(&conflict, "remoteHash"),
            "keep-local",
            "receiver",
        )?
        .context("outbound local version")?;
    assert_eq!(fs::read(&destination)?, b"keep this edit");
    let outbound_content = STANDARD.decode(text(&outbound, "contentBase64"))?;
    assert_eq!(outbound_content, b"keep this edit");

    let mut stale = conflict.clone();
    stale["localHash"] = json!(hex::encode(Sha256::digest(b"stale")));
    assert!(
        receiver
            .resolve_conflict(
                text(&stale, "relativePath"),
                text(&stale, "conflictPath"),
                text(&stale, "localHash"),
                text(&stale, "remoteHash"),
                "accept-remote",
                "receiver",
            )
            .is_err()
    );

    fs::remove_file(&destination)?;
    fs::write(&source, "remote after local deletion")?;
    let remote = sender
        .local("shared.txt", "change", "sender")?
        .context("remote event after local deletion")?;
    let conflict = receiver
        .apply("peer", &remote)?
        .context("conflict after local deletion")?;
    assert!(text(&conflict, "localHash").is_empty());
    let outbound = receiver
        .resolve_conflict(
            text(&conflict, "relativePath"),
            text(&conflict, "conflictPath"),
            text(&conflict, "localHash"),
            text(&conflict, "remoteHash"),
            "keep-local",
            "receiver",
        )?
        .context("outbound unlink")?;
    assert_eq!(outbound["action"], "unlink");
    assert!(!destination.exists());
    Ok(())
}
#[test]
fn chunked_conflict_receives_and_preserves_remote_content() -> Result<()> {
    let (_sender_temp, mut sender) = folder()?;
    let (_receiver_temp, mut receiver) = folder()?;
    let sender_root = sender.root.clone().context("sender root")?;
    let receiver_root = receiver.root.clone().context("receiver root")?;
    let source = sender_root.join("chunked.txt");
    let destination = receiver_root.join("chunked.txt");

    fs::write(&source, "baseline")?;
    let baseline = sender
        .local("chunked.txt", "add", "sender")?
        .context("baseline event")?;
    assert!(receiver.apply("peer", &baseline)?.is_none());
    fs::write(&destination, "local edit")?;

    let content = b"remote chunked version";
    let transfer_id = Uuid::new_v4().to_string();
    let sync_id = Uuid::new_v4().to_string();
    let sha256 = hex::encode(Sha256::digest(content));
    let begin = json!({
        "type":"FILE_CHUNK",
        "phase":"begin",
        "timestamp":now(),
        "transferId":transfer_id,
        "syncId":sync_id,
        "relativePath":"chunked.txt",
        "action":"change",
        "originHost":"chunk-peer",
        "totalBytes":content.len(),
        "totalChunks":1,
        "sha256":sha256
    });
    assert_eq!(
        receiver.apply_chunk("peer", &begin)?.acknowledgement["nextOffset"],
        0
    );
    receiver.apply_chunk(
        "peer",
        &json!({
            "type":"FILE_CHUNK",
            "phase":"data",
            "timestamp":now(),
            "transferId":transfer_id,
            "chunkIndex":0,
            "totalChunks":1,
            "offset":0,
            "contentBase64":STANDARD.encode(content)
        }),
    )?;
    let outcome = receiver.apply_chunk(
        "peer",
        &json!({
            "type":"FILE_CHUNK",
            "phase":"end",
            "timestamp":now(),
            "transferId":transfer_id,
            "sha256":sha256
        }),
    )?;
    let conflict = outcome.conflict.context("chunk conflict")?;
    assert_eq!(outcome.acknowledgement["complete"], true);
    assert!(outcome.sync_acknowledgement.is_none());
    let conflict_path = text(&conflict, "conflictPath");
    assert_eq!(fs::read(receiver_root.join(conflict_path))?, content);
    assert_eq!(fs::read(&destination)?, b"local edit");
    Ok(())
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
    let first = files::snapshot(&dir, None, None, None, 1, 1_073_741_824)?;
    let r = files::snapshot(&dir, None, None, None, 1, 1_073_741_824)?;
    assert!(!std::path::Path::new(text(&first, "filePath")).exists());
    assert!(std::path::Path::new(text(&r, "filePath")).exists());
    assert!(!dir.join(".studio-snapshots").exists());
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
    assert!((0..120).all(|_| r.accept()));
    assert!(!r.accept());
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
    assert_eq!(d["peers"].as_array().map(Vec::len), Some(2));
    assert_eq!(d["self"]["tailscaleIp"], "100.64.0.1");
}
fn hub(tx: Tx, ui: async_channel::Sender<V>) -> Hub {
    Hub {
        voice_watch: false,
        voice_jobs: HashMap::new(),
        pairing: None,
        pairing_queue: VecDeque::new(),
        pairing_backoff: HashMap::new(),
        identity: None,
        tx,
        ui,
        port: 8765,
        started: Instant::now(),
        clients: HashMap::new(),
        peer: None,
        replay_pending: VecDeque::new(),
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
    let (send, mut peer) = Client::channel(32);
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
    assert_eq!(peer.control.try_recv()?["type"], "SYNC_READY");
    h.frame(
        Uuid::nil(),
        json!({"type":"WATCH_FOLDER","folderPath":tmp.path().join("repo"),"timestamp":now()}),
    )
    .await?;
    peer.control.try_recv()?;
    let p = tmp.path().join("repo/live.txt");
    fs::write(&p, "hello")?;
    let outbound = timeout(ms(4000), async {
        loop {
            tokio::time::sleep(ms(40)).await;
            h.tick();
            if let Ok(m) = peer.files.try_recv() {
                break m.message;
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
    assert_eq!(peer.control.try_recv()?["type"], "SYNC_ACK");
    fs::write(&p, "local")?;
    h.frame(id, (*outbound).clone()).await?;
    assert_eq!(peer.control.try_recv()?["type"], "SYNC_CONFLICT_EVENT");
    assert!(peer.control.try_recv().is_err());
    assert!(peer.files.try_recv().is_err());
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
            .insert("Origin", "http://localhost:5173".parse()?);
        assert!(connect_async(request).await.is_err());
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let mut health_request = tokio::net::TcpStream::connect(addr).await?;
        health_request
            .write_all(
                format!(
                    "GET /health HTTP/1.1\r\nHost: {addr}\r\nOrigin: http://localhost:5173\r\nConnection: close\r\n\r\n"
                )
                .as_bytes(),
            )
            .await?;
        let mut health_response = Vec::new();
        health_request.read_to_end(&mut health_response).await?;
        assert!(String::from_utf8_lossy(&health_response).starts_with("HTTP/1.1 403"));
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
async fn two_engines_transfer_files_simultaneously_and_commit_receipts() -> Result<()> {
    timeout(ms(30000), async {
        let (a, source) = folder()?;
        let (b, target) = folder()?;
        let (tx1, mut rx1) = mpsc::channel(32);
        let (tx2, mut rx2) = mpsc::channel(32);
        let (ui1, messages_left) = async_channel::bounded(32);
        let (ui2, messages_right) = async_channel::bounded(32);
        let mut left = hub(tx1, ui1);
        let mut right = hub(tx2.clone(), ui2);
        let secure = |dir: &std::path::Path, key: u8| -> Result<_> {
            let i = Arc::new(channel::Identity::new(
                zeroize::Zeroizing::new([key; 32]),
                dir.into(),
                None,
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
        let reverse = b.path().join("repo/reverse.txt");
        let reverse_dest = a.path().join("repo/reverse.txt");
        let mut sent = false;
        let mut saw_progress = false;
        let mut sas_left = None;
        let mut sas_right = None;
        let mut tick = tokio::time::interval(ms(40));
        loop {
            tokio::select! {
                Some(e)=rx1.recv()=>left.handle(e).await?,
                Some(e)=rx2.recv()=>right.handle(e).await?,
                Ok(v)=messages_left.recv()=>{
                    if v["type"] == "LOCAL_PAIR_REQUEST" {
                        let sas = text(&v, "sas");
                        assert_eq!(sas.len(), 6);
                        assert!(sas.bytes().all(|byte| byte.is_ascii_digit()));
                        sas_left = Some(sas.to_owned());
                        if let Some(other) = &sas_right {
                            assert_eq!(sas, other);
                        }
                        left.frame(Uuid::nil(),json!({"type":"LOCAL_PAIR_DECISION","request":v["request"],"approve":true})).await?;
                    }
                    if v["type"] == "FILE_TRANSFER_PROGRESS" {
                        saw_progress = true;
                        assert!(v.get("contentBase64").is_none());
                        assert!(v.get("_sourceRoot").is_none());
                        assert!(v["progressPercent"].as_f64().is_some());
                    }
                    if v["type"] == "FILE_SYNC_EVENT" {
                        assert!(v.get("contentBase64").is_none());
                        assert!(v.get("_sourceRoot").is_none());
                    }
                },
                Ok(v)=messages_right.recv()=>{
                    if v["type"] == "LOCAL_PAIR_REQUEST" {
                        let sas = text(&v, "sas");
                        assert_eq!(sas.len(), 6);
                        assert!(sas.bytes().all(|byte| byte.is_ascii_digit()));
                        sas_right = Some(sas.to_owned());
                        if let Some(other) = &sas_left {
                            assert_eq!(sas, other);
                        }
                        right.frame(Uuid::nil(),json!({"type":"LOCAL_PAIR_DECISION","request":v["request"],"approve":true})).await?;
                    }
                },
                _=tick.tick()=>left.tick(),
            }
            if !sent && left.peer.is_some() && right.peer.is_some() {
                fs::write(&path, vec![b'x'; 15 * 1024 * 1024])?;
                fs::write(&reverse, vec![b'y'; 768 * 1024])?;
                let outgoing = left.disk.local("actual.txt", "add", "left")?.context("left file")?;
                let returning = right.disk.local("reverse.txt", "add", "right")?.context("right file")?;
                left.peer_send(outgoing);
                right.peer_send(returning);
                sent = true;
            }
            if sent && dest.exists() && reverse_dest.exists()
                && left.disk.replay("other").count() == 0
                && right.disk.replay("other").count() == 0 {
                break;
            }
        }
        assert_eq!(fs::read(&path)?, fs::read(&dest)?);
        assert_eq!(fs::read(&reverse)?, fs::read(&reverse_dest)?);
        assert!(saw_progress, "UI did not receive transfer progress");
        assert!(sas_left.is_some() && sas_left == sas_right);
        assert!(left.peer.as_ref().is_some_and(|(_, peer)| {
            peer["fingerprint"]
                .as_str()
                .is_some_and(|fp| fp.len() == 64)
        }));
        left.disk.queue.flush()?;
        left.disk.queue = Queue::load(a.path().join("queue"), None)?;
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

#[tokio::test]
async fn peer_approval_only_accepts_local_decisions() -> Result<()> {
    let (tx, _) = mpsc::channel(8);
    let (ui, rx) = async_channel::bounded(8);
    let mut h = hub(tx, ui);
    let (approve, pending) = tokio::sync::oneshot::channel();
    h.handle(Event::Pair(
        json!({"type":"LOCAL_PAIR_REQUEST","ip":"100.64.0.1"}),
        approve,
    ))
    .await?;
    let request = rx.recv().await?;
    let decision =
        json!({"type":"LOCAL_PAIR_DECISION","request":request["request"],"approve":true});
    let peer = Uuid::new_v4();
    h.clients.insert(peer, (Role::Peer, Client::channel(1).0));
    h.frame(peer, decision.clone()).await?;
    assert!(h.pairing.is_some());
    h.frame(Uuid::nil(), decision).await?;
    assert!(pending.await?);
    Ok(())
}

#[tokio::test]
async fn pairing_floods_are_deduplicated_and_other_nodes_remain_queued() -> Result<()> {
    let (tx, _) = mpsc::channel(8);
    let (ui, requests) = async_channel::bounded(8);
    let mut hub = hub(tx, ui);
    let (first_tx, first_rx) = tokio::sync::oneshot::channel();
    hub.handle(Event::Pair(
        json!({"type":"LOCAL_PAIR_REQUEST","node":"node-a"}),
        first_tx,
    ))
    .await?;
    let first = requests.recv().await?;
    assert_eq!(text(&first, "node"), "node-a");

    let (duplicate_tx, duplicate_rx) = tokio::sync::oneshot::channel();
    hub.handle(Event::Pair(
        json!({"type":"LOCAL_PAIR_REQUEST","node":"node-a"}),
        duplicate_tx,
    ))
    .await?;
    assert!(!duplicate_rx.await?);
    assert!(requests.try_recv().is_err());

    let (second_tx, second_rx) = tokio::sync::oneshot::channel();
    hub.handle(Event::Pair(
        json!({"type":"LOCAL_PAIR_REQUEST","node":"node-b"}),
        second_tx,
    ))
    .await?;
    assert!(requests.try_recv().is_err());

    hub.frame(
        Uuid::nil(),
        json!({
            "type":"LOCAL_PAIR_DECISION",
            "request":first["request"],
            "approve":false
        }),
    )
    .await?;
    assert!(!first_rx.await?);
    let second = requests.recv().await?;
    assert_eq!(text(&second, "node"), "node-b");

    hub.frame(
        Uuid::nil(),
        json!({
            "type":"LOCAL_PAIR_DECISION",
            "request":second["request"],
            "approve":true
        }),
    )
    .await?;
    assert!(second_rx.await?);

    let (retry_tx, retry_rx) = tokio::sync::oneshot::channel();
    hub.handle(Event::Pair(
        json!({"type":"LOCAL_PAIR_REQUEST","node":"node-a"}),
        retry_tx,
    ))
    .await?;
    assert!(!retry_rx.await?);
    assert!(requests.try_recv().is_err());
    Ok(())
}

#[tokio::test]
async fn presence_updates_over_pinned_noise_without_joining_the_peer_link() -> Result<()> {
    use sha2::{Digest, Sha256};

    let params = "Noise_XX_25519_ChaChaPoly_SHA256".parse()?;
    let a = snow::Builder::new(params).generate_keypair()?;
    let b = snow::Builder::new("Noise_XX_25519_ChaChaPoly_SHA256".parse()?).generate_keypair()?;
    let left = tempfile::tempdir()?;
    let right = tempfile::tempdir()?;
    let identity = |pair: snow::Keypair, pin: &[u8], dir: &std::path::Path| -> Result<_> {
        let security = dir.join("security");
        std::fs::create_dir_all(&security)?;
        crate::vault::save(
            &security.join("peer-pins.enc"),
            b"RA-Studio/peer-pins/v1",
            serde_json::to_vec(&json!({"peer":hex::encode(Sha256::digest(pin))}))?,
        )?;
        let key: [u8; 32] = pair.private.as_slice().try_into()?;
        let identity = Arc::new(channel::Identity::new(
            zeroize::Zeroizing::new(key),
            dir.into(),
            None,
        )?);
        identity.refresh(&json!({"peers":[{"id":"peer","tailscaleIp":"127.0.0.1","online":true}]}));
        Ok(identity)
    };
    let a_pub = a.public.clone();
    let left = identity(a, &b.public, left.path())?;
    let right = identity(b, &a_pub, right.path())?;
    let (tx, mut rx) = mpsc::channel(8);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();
    let server = tokio::spawn(network::serve_listener(
        network::Server {
            tx: tx.clone(),
            port,
            token: Arc::new(zeroize::Zeroizing::new(String::new())),
            identity: Some(right.clone()),
            core: false,
        },
        listener,
    ));
    let watch =
        tokio::spawn(async move { network::observe_presence(&tx, "127.0.0.1", port, &left).await });
    for expected in [false, true, false] {
        right.voice.send_replace(expected);
        assert!(
            matches!(timeout(ms(2000),rx.recv()).await?,Some(Event::VoiceSeen(ip,value)) if ip=="127.0.0.1" && value==expected)
        );
    }
    watch.abort();
    server.abort();
    Ok(())
}

#[test]
fn immediate_edit_after_remote_write_and_baseline_after_reopen() -> Result<()> {
    let (sender, mut from) = folder()?;
    let (receiver, mut to) = folder()?;
    let root = receiver.path().join("repo");
    let source = sender.path().join("repo/a");
    let destination = root.join("a");
    to.bind("first-peer")?;
    fs::write(&source, "remote")?;
    let first = from.local("a", "add", "host")?.context("first event")?;
    assert!(to.apply("peer", &first)?.is_none());
    to.queue.flush()?;
    assert!(to.local("a", "change", "receiver")?.is_none());
    fs::write(&destination, "immediate local edit")?;
    assert!(to.local("a", "change", "receiver")?.is_some());
    fs::write(&destination, "remote")?;
    let mut reopened = Disk::default();
    reopened.queue = Queue::load(receiver.path().join("queue"), None)?;
    reopened.set(Some(root.clone()))?;
    reopened.bind("second-peer")?;
    assert!(
        reopened
            .apply("peer", &json!({"relativePath":"a","action":"unlink"}))
            .is_err()
    );
    reopened.bind("first-peer")?;
    reopened.apply("peer", &json!({"relativePath":"a","action":"unlink"}))?;
    assert!(!destination.exists());
    assert!(reopened.local("a", "unlink", "receiver")?.is_none());
    fs::write(&destination, "recreated locally")?;
    assert!(reopened.local("a", "add", "receiver")?.is_some());
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn file_approval_commands_validate_and_dispatch() -> Result<()> {
    let (tmp, mut disk) = folder()?;
    let (tx, _) = mpsc::channel(8);
    let (ui, messages) = async_channel::bounded(8);
    let send_command = |kind: &str, id: &V| json!({"type":kind,"id":id,"timestamp":now()});
    let mut h = hub(tx, ui);
    for name in ["approved.exe", "rejected.exe"] {
        disk.apply(
            "peer",
            &incoming_file(name, b"test content", &Uuid::new_v4().to_string()),
        )?
        .context("sensitive file was not quarantined")?;
    }
    h.disk = disk;
    let approvals = h.disk.pending_approvals();
    let approval_id = |name: &str| -> Result<&V> {
        Ok(&approvals
            .iter()
            .find(|item| item["relativePath"] == name)
            .context("approval")?["id"])
    };
    for command in [
        json!({"type":"SET_RECEIVE_ONLY","enabled":"true","timestamp":now()}),
        send_command("APPROVE_PENDING_FILE", &json!("not a UUID")),
        send_command("REJECT_PENDING_FILE", &V::Null),
    ] {
        assert!(!valid(&command));
    }
    h.frame(
        Uuid::nil(),
        json!({"type":"SET_RECEIVE_ONLY","enabled":true,"timestamp":now()}),
    )
    .await?;
    assert_eq!(messages.try_recv()?["type"], "RECEIVE_ONLY_STATUS");
    assert!(h.disk.receive_only());
    h.frame(
        Uuid::nil(),
        send_command("APPROVE_PENDING_FILE", approval_id("approved.exe")?),
    )
    .await?;
    assert_eq!(
        messages.try_recv()?["type"],
        "PENDING_FILE_APPROVAL_REMOVED"
    );
    h.frame(
        Uuid::nil(),
        send_command("REJECT_PENDING_FILE", approval_id("rejected.exe")?),
    )
    .await?;
    assert_eq!(
        messages.try_recv()?["type"],
        "PENDING_FILE_APPROVAL_REMOVED"
    );
    assert_eq!(
        fs::read(tmp.path().join("repo/approved.exe"))?,
        b"test content"
    );
    assert!(!tmp.path().join("repo/rejected.exe").exists());
    assert!(h.disk.pending_approvals().is_empty());
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn reconnect_skips_an_oversized_outbox_entry_and_keeps_replaying() -> Result<()> {
    let (local, mut source) = folder()?;
    let (remote, mut target) = folder()?;
    source.bind("other")?;
    let root = local.path().join("repo");
    for path in ["grown.txt", "queued.txt"] {
        fs::write(root.join(path), b"offline edit")?;
        assert!(source.local(path, "add", "local")?.is_some());
    }
    fs::OpenOptions::new()
        .write(true)
        .open(root.join("grown.txt"))?
        .set_len(15 * 1024 * 1024 + 1)?;
    let (tx, _) = mpsc::channel(8);
    let (ui, _) = async_channel::bounded(8);
    let (send, mut peer) = Client::channel(8);
    let mut h = hub(tx, ui);
    h.disk = source;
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
    assert_eq!(peer.control.try_recv()?["type"], "SYNC_READY");
    let message = peer.files.try_recv()?.message;
    assert_eq!(message["relativePath"], "queued.txt");
    assert!(target.apply("peer", &message)?.is_none());
    assert_eq!(
        fs::read(remote.path().join("repo/queued.txt"))?,
        b"offline edit"
    );
    assert!(peer.control.try_recv().is_err());
    assert!(peer.files.try_recv().is_err());
    h.disk.queue.flush()?;
    h.disk.queue = Queue::load(local.path().join("queue"), None)?;
    let queued: Vec<_> = h
        .disk
        .replay("other")
        .map(|v| text(v, "relativePath"))
        .collect();
    assert_eq!(queued, ["queued.txt"]);
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn running_engine_uses_new_recovery_key_for_immediate_snapshot() -> Result<()> {
    let (tmp, _) = folder()?;
    let root = tmp.path().join("repo");
    fs::write(root.join("fixture.txt"), b"snapshot fixture")?;
    let mut auth = crate::auth::Auth::open(tmp.path())?;
    auth.run(
        crate::auth::Action::Register("Snapshot".into()),
        "fixture-password",
    )?;
    auth.protect_workspace("fixture-password")?;
    let session = auth.session.as_ref().context("session")?;
    let identity = Arc::new(channel::Identity::new(
        session.peer_key()?,
        tmp.path().into(),
        session.data_key(),
    )?);
    let (engine, ui) = Engine::start(identity, 60000);
    engine.send(json!({"type":"WATCH_FOLDER","folderPath":root}))?;
    let code = zeroize::Zeroizing::new(auth.enable_recovery()?);
    engine.set_recovery_key(
        auth.session
            .as_ref()
            .and_then(|session| session.recovery_key())
            .cloned(),
    );
    engine.send(msg("SNAPSHOT_CREATE"))?;
    let result = timeout(ms(10000), async {
        loop {
            let message = ui.recv().await?;
            if message["type"] == "SNAPSHOT_RESULT" {
                return Ok::<_, anyhow::Error>(message);
            }
        }
    })
    .await??;
    assert_eq!(result["success"], true, "{result}");
    let archive = std::path::PathBuf::from(text(&result, "filePath"));
    let restored = tmp.path().join("restored.zip");
    let key = crate::recovery::decode(&code)?;
    let export = crate::archive::export_with_recovery(&archive, &restored, None, Some(&key));
    fs::remove_file(&archive)?;
    if let Some(parent) = archive.parent() {
        fs::remove_dir(parent)?;
    }
    export?;
    let mut zip = zip::ZipArchive::new(fs::File::open(restored)?)?;
    let mut restored_text = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("fixture.txt")?, &mut restored_text)?;
    assert_eq!(restored_text, "snapshot fixture");
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn dropping_engine_flushes_debounced_outbox_and_baseline() -> Result<()> {
    let (tmp, _) = folder()?;
    let root = tmp.path().join("repo");
    let identity = Arc::new(channel::Identity::new(
        zeroize::Zeroizing::new([41; 32]),
        tmp.path().into(),
        None,
    )?);
    identity.trust("other", &[42; 32])?;
    let (engine, ui) = Engine::start(identity, 60000);
    engine.send(json!({"type":"WATCH_FOLDER","folderPath":root}))?;
    timeout(ms(8000), async {
        let mut watch_ready = false;
        let mut initial_scan_done = false;
        while !watch_ready || !initial_scan_done {
            let event = ui.recv().await?;
            watch_ready |= event["type"] == "WATCH_STATUS" && event["active"] == true;
            initial_scan_done |= event["type"] == "PEER_LIST_RESPONSE";
        }
        Ok::<_, anyhow::Error>(())
    })
    .await
    .context("watch setup and initial scan")??;
    engine
        .tx
        .send(Event::Scan(
            false,
            Ok(json!({"connected":true,"self":{"online":true},
        "peers":[{"id":"other","tailscaleIp":"127.0.0.1","online":true}]})),
        ))
        .await?;
    let (client, mut incoming) = Client::channel(16);
    let id = Uuid::new_v4();
    engine
        .tx
        .send(Event::Join(
            id,
            Role::Peer,
            "127.0.0.1".into(),
            String::new(),
            client,
            None,
        ))
        .await?;
    timeout(ms(5000), async {
        while let Some(frame) = incoming.control.recv().await {
            if frame["type"] == "SYNC_READY" {
                return Ok::<_, anyhow::Error>(());
            }
        }
        anyhow::bail!("peer disconnected")
    })
    .await
    .context("join readiness")??;
    fs::write(root.join("quick.txt"), b"local edit")?;
    timeout(ms(5000), async {
        loop {
            let event = ui.recv().await?;
            if event["type"] == "FILE_SYNC_EVENT" && event["relativePath"] == "quick.txt" {
                return Ok::<_, anyhow::Error>(());
            }
        }
    })
    .await
    .context("local watcher event")??;
    let sync = Uuid::new_v4().to_string();
    engine
        .tx
        .send(Event::Frame(
            id,
            incoming_file("baseline.txt", b"remote version", &sync),
        ))
        .await?;
    timeout(ms(5000), async {
        while let Some(frame) = incoming.control.recv().await {
            if frame["type"] == "SYNC_ACK" && frame["syncId"] == sync {
                return Ok::<_, anyhow::Error>(());
            }
        }
        anyhow::bail!("peer disconnected")
    })
    .await
    .context("remote baseline ACK")??;
    // No extra wait for the 350 ms journal timer after the ACK.
    drop(engine);
    let mut restored = Disk::default();
    restored.queue = Queue::load(crate::storage::outbox_path(tmp.path()), None)?;
    restored.set(Some(root.clone()))?;
    assert_eq!(
        restored.replay("other").next().context("outbox")?["relativePath"],
        "quick.txt"
    );
    let mut update = incoming_file(
        "baseline.txt",
        b"later version",
        &Uuid::new_v4().to_string(),
    );
    update["action"] = json!("change");
    assert!(
        restored.apply("peer", &update)?.is_none(),
        "baseline was lost"
    );
    assert_eq!(fs::read(root.join("baseline.txt"))?, b"later version");
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn peer_role_cannot_change_or_authorize_receive_only() -> Result<()> {
    let (tmp, mut disk) = folder()?;
    disk.set_receive_only(true)?;
    let pending = disk
        .apply(
            "peer",
            &incoming_file("pending.txt", b"held", &Uuid::new_v4().to_string()),
        )?
        .context("quarantined file")?;
    let (tx, _) = mpsc::channel(8);
    let (ui, observed) = async_channel::bounded(8);
    let mut h = hub(tx, ui);
    h.disk = disk;
    let peer = Uuid::new_v4();
    let (client, _output) = Client::channel(8);
    h.clients.insert(peer, (Role::Peer, client));
    h.peer = Some((peer, json!({"id":"other"})));

    for command in [
        json!({"type":"SET_RECEIVE_ONLY","enabled":false,"timestamp":now()}),
        json!({"type":"APPROVE_PENDING_FILE","id":pending["id"],"timestamp":now()}),
        json!({"type":"REJECT_PENDING_FILE","id":pending["id"],"timestamp":now()}),
    ] {
        assert!(valid(&command));
        h.frame(peer, command).await?;
        assert!(h.disk.receive_only());
        assert_eq!(h.disk.pending_approvals().len(), 1);
        assert!(!tmp.path().join("repo/pending.txt").exists());
        assert!(observed.try_recv().is_err());
    }
    Ok(())
}

#[cfg(windows)]
#[test]
fn aliases_are_rejected_and_resolved_protected_paths_keep_their_policy() -> Result<()> {
    let (tmp, mut disk) = folder()?;
    let root = tmp.path().join("repo");
    for dir in [".vscode", ".git", ".cargo"] {
        fs::create_dir(root.join(dir))?;
    }
    for path in ["VSCOD~1/tasks.json", "GIT~1/config", "CARGO~1/config.toml"] {
        assert!(files::preview(&root, path).is_err());
        assert!(disk.local(path, "add", "local").is_err());
        assert!(
            disk.apply(
                "peer",
                &incoming_file(path, b"fixture", &Uuid::new_v4().to_string())
            )
            .is_err()
        );
    }
    let vscode = incoming_file(
        ".VSCODE/tasks.json",
        b"fixture",
        &Uuid::new_v4().to_string(),
    );
    let decision = disk
        .apply("peer", &vscode)?
        .context("editor task must be quarantined")?;
    assert_eq!(decision["type"], "PENDING_FILE_APPROVAL");
    assert!(!root.join(".vscode/tasks.json").exists());
    let git = incoming_file(".GIT/config", b"fixture", &Uuid::new_v4().to_string());
    assert!(disk.apply("peer", &git).is_err());
    assert!(!root.join(".git/config").exists());
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn receive_only_holds_replay_and_invalidates_buffered_file_frames() -> Result<()> {
    let (tmp, mut disk) = folder()?;
    let file = tmp.path().join("repo/offline.txt");
    disk.bind("other")?;
    fs::write(&file, b"offline edit")?;
    let outbound = disk
        .local("offline.txt", "add", "local")?
        .context("outbox entry")?;
    let (tx, _) = mpsc::channel(8);
    let (ui, _) = async_channel::bounded(8);
    let mut h = hub(tx, ui);
    h.disk = disk;
    let set_mode = |enabled| json!({"type":"SET_RECEIVE_ONLY","enabled":enabled,"timestamp":now()});
    h.frame(Uuid::nil(), set_mode(true)).await?;
    fs::write(&file, b"latest local bytes")?;
    let (client, mut output) = Client::channel(8);
    let peer = Uuid::new_v4();
    h.handle(Event::Join(
        peer,
        Role::Peer,
        "127.0.0.1".into(),
        String::new(),
        client,
        None,
    ))
    .await?;
    assert_eq!(output.control.try_recv()?["type"], "SYNC_READY");
    h.frame(peer, msg("SYNC_READY")).await?;
    h.peer_send(outbound);
    h.pump_replay()?;
    assert!(output.files.try_recv().is_err());
    assert_eq!(h.disk.replay("other").count(), 1);

    h.frame(Uuid::nil(), set_mode(false)).await?;
    let buffered = output.files.try_recv()?;
    assert!(output.file_policy.borrow().allows(buffered.generation));
    assert_eq!(
        text(&buffered.message, "contentBase64"),
        STANDARD.encode(b"latest local bytes")
    );

    h.frame(Uuid::nil(), set_mode(true)).await?;
    assert!(!output.file_policy.borrow().allows(buffered.generation));
    h.frame(Uuid::nil(), set_mode(false)).await?;
    let resumed = output.files.try_recv()?;
    assert!(!output.file_policy.borrow().allows(buffered.generation));
    assert!(output.file_policy.borrow().allows(resumed.generation));
    assert_eq!(resumed.message["syncId"], buffered.message["syncId"]);
    Ok(())
}

#[cfg(windows)]
#[test]
fn trailing_tilde_backups_are_regular_sync_files() -> Result<()> {
    let (tmp, mut disk) = folder()?;
    for name in ["README~", "notes.txt~"] {
        fs::write(tmp.path().join("repo").join(name), b"backup")?;
        assert!(disk.local(name, "add", "local")?.is_some());
    }
    for name in ["VSCOD~1", "GIT~1"] {
        assert!(disk.local(name, "add", "local").is_err());
    }
    Ok(())
}
