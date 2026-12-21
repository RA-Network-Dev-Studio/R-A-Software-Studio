use crate::{
    engine::{Engine, protocol::*},
    screens::group,
    shell::{PAGES, Page, Studio},
    storage::*,
    ui::*,
};
use anyhow::{Context as _, Result, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use gpui::{prelude::*, *};
use serde_json::{Value as V, json};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;
#[derive(Default)]
pub struct Live {
    pub preview: Option<(String, Vec<u8>)>,
    pub conflict_compare: Option<(String, Vec<u8>, Vec<u8>)>,
    pub preview_id: u64,
    pub own: V,
    peer_latency: Option<u64>,
    pub peers: Vec<V>,
    pub peer: V,
    pub status: String,
    pub issue: String,
    pub folder: String,
    pub diag: crate::diagnostics::Diagnostics,
    pub activity: Vec<V>,
    pub conflicts: Vec<V>,
    pub pending_approvals: Vec<V>,
    pub skipped_files: Vec<V>,
    pub receive_only: bool,
    pub chat: Vec<V>,
    chat_edit: Option<String>,
    chat_deleting: Option<(String, V, bool)>,
    pub health: V,
    pub pending: Option<String>,
    pub editing: Option<String>,
    pub fields: HashMap<&'static str, String>,
    pub focus: Option<&'static str>,
    pub output: [String; 3],
    pub tool_tab: usize,
    pub spin: Option<std::time::Instant>,
    pub length_drag: bool,
    hex_mode: bool,
    pub vault_editor: bool,
    pub edits: HashMap<&'static str, crate::editor::Editor>,
    pub filter: String,
    pub kind: usize,
    pub lang: usize,
    pub note: Option<String>,
    pub alerts: Vec<crate::desktop::Notice>,
    pub suggested: Option<V>,
    pub pairing: Option<V>,
    pub forget_confirmation: Option<V>,
    pub voice_peers: HashSet<String>,
    pub voice_peer: bool,
    pub pulse: Option<std::time::Instant>,
}
struct RefreshTip;
impl Render for RefreshTip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        popover().px(px(10.)).child(label("צור מחדש", 12., TEXT))
    }
}
impl Live {
    pub fn connected(&self) -> bool {
        self.peer.is_object()
    }
    pub fn display(&self) -> String {
        if self.connected() {
            return self.peer["displayName"]
                .as_str()
                .unwrap_or(text(&self.peer, "hostName"))
                .into();
        }
        if self.status == "connecting" {
            "מתחבר…".into()
        } else if self.own["online"] == true && self.issue.is_empty() {
            "Tailscale".into()
        } else {
            "מנותק".into()
        }
    }
    fn format_json(&mut self, op: &str) {
        match tool(op, self.field("tool"), "") {
            Ok(text) => {
                self.fields.insert("tool", text);
                self.output[0].clear();
                self.edits.remove("tool");
            }
            Err(e) => self.output[0] = e.to_string(),
        }
    }
    pub(crate) fn field(&self, k: &str) -> &str {
        self.fields.get(k).map_or("", String::as_str)
    }
}
const KINDS: [&str; 3] = ["command", "code", "template"];
const LANG: [&str; 8] = [
    "powershell",
    "ts",
    "js",
    "bash",
    "json",
    "sql",
    "css",
    "python",
];
fn prepend<T>(list: &mut Vec<T>, v: T, n: usize) {
    list.insert(0, v);
    list.truncate(n)
}
pub fn merge(store: &mut Store, v: &V) -> Result<()> {
    let (key, item, id) = if v["type"] == "BOARD_SYNC" {
        (BOARD, "card", "cardId")
    } else {
        (VAULT, "snippet", "snippetId")
    };
    ensure!(valid(v), "invalid record");
    let mut list: Vec<V> = serde_json::from_str(store.get(key, "[]"))?;
    match text(v, "action") {
        "full-sync" => list = serde_json::from_value(v["cards"].clone())?,
        "delete" => list.retain(|e| e["id"] != v[id]),
        "upsert" => {
            if let Some(old) = list.iter_mut().find(|e| e["id"] == v[item]["id"]) {
                *old = v[item].clone()
            } else {
                list.insert(0, v[item].clone())
            }
        }
        _ => anyhow::bail!("action"),
    }
    store.put(key, &serde_json::to_string(&list)?)
}
fn guide(vault: bool) -> Div {
    let en = crate::locale::english();
    let [intro, a, b, c, d, note] = match (vault, en) {
        (false, false) => [
            "איך זה עובד? בחר תיקייה מקומית, התחבר לעמית מהימן ברשת Tailscale ועקוב אחר השינויים בקבצים.",
            "לחץ על ״בחר תיקייה״ ובחר את תיקיית הפרויקט במחשב שלך.",
            "השאר את הסטודיו פתוח בזמן העריכה. שינויים בקבצים יופיעו ברשימת הפעילות למטה.",
            "לפני שינוי משמעותי, לחץ על ״שמור תמונת מצב״ כדי לגבות את התיקייה בקובץ דחוס.",
            "בדוק את נתיב הקובץ ואת שם המחשב ברשימת הפעילות כדי לדעת מי ביצע את השינוי.",
            "הסנכרון חל על התיקייה במחשב הזה. חשוב להמשיך לשמור גרסאות במערכת ניהול הקוד ולגבות את הפרויקט גם מחוץ למחשב.",
        ],
        (false, true) => [
            "How it works. Connect a trusted Tailscale peer to monitor file activity.",
            "Choose Mount Folder and select your local project folder.",
            "Keep Studio open as you edit. File activity appears below.",
            "Use Save Snapshot to create a ZIP backup before a risky change.",
            "Check the path and host to identify the source of each change.",
            "Live Sync monitors the local folder. Keep using source control and remote backups.",
        ],
        (true, false) => [
            "מדריך קצר. שמור פקודות, קוד ותבניות לשימוש חוזר. פריטים משותפים נשלחים לעמית המחובר, לכן אין לשמור כאן סודות.",
            "לחץ על ״פריט חדש״ כדי לשמור פקודה, קטע קוד או תבנית.",
            "תן לפריט כותרת ברורה, בחר סוג ושפה, הדבק את התוכן ושמור.",
            "חפש לפי שם או שפה וסנן לפי סוג. לחץ על ״העתקה״ כדי להעתיק את התוכן המלא.",
            "מחק פריט רק כשאין בו עוד צורך.",
            "בדוק כל פקודה לפני ההרצה, במיוחד אם קיבלת אותה מחבר צוות.",
        ],
        (true, true) => [
            "Quick guide. Shared items are sent to the connected peer. Keep secrets out of the vault.",
            "Select New Item to save a command, snippet or template.",
            "Give it a title, choose a type and language, then paste the content and save.",
            "Search or filter by type. Choose Copy to copy the full content.",
            "Delete an item only when you no longer need it.",
            "Review commands before running them, especially commands shared by teammates.",
        ],
    };
    let line = |s: &'static str, sz, c| {
        label(s, sz, c)
            .whitespace_normal()
            .when(!en, |r| r.text_right())
    };
    col()
        .flex_shrink_0()
        .rounded(px(12.))
        .border_1()
        .border_color(glass(BLUE, 0.25))
        .bg(glass(BLUE, 0.05))
        .py(px(12.))
        .px(px(16.))
        .gap(px(4.))
        .items_end()
        .when(en, |r| r.items_start())
        .child(line(intro, 12., MUTED).mb(px(4.)))
        .children([a, b, c, d].into_iter().enumerate().map(|(i, t)| {
            row()
                .items_start()
                .gap(px(5.))
                .child(line(t, 11.5, MUTED).line_height(px(19.)).min_w_0())
                .child(mono(format!("{}.", i + 1), 11.5, MUTED).flex_shrink_0())
        }))
        .child(line(note, 11., SUBTLE).mt(px(4.)))
}
fn unix_readouts(value: &str) -> Result<[String; 2]> {
    let n = value.trim().parse::<f64>()?;
    ensure!(n.is_finite(), "Unix");
    let ms = if n.abs() < 1e12 { n * 1000. } else { n };
    let t = chrono::DateTime::from_timestamp_millis(ms as i64).context("Unix")?;
    Ok([
        t.with_timezone(&chrono::Local)
            .format("%d.%m.%Y, %H:%M:%S")
            .to_string(),
        t.to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
    ])
}
fn tool(op: &str, s: &str, len: &str) -> Result<String> {
    Ok(match op {
        "JSON" => serde_json::to_string_pretty(&serde_json::from_str::<V>(s)?)?,
        "Minify" => serde_json::to_string(&serde_json::from_str::<V>(s)?)?,
        "Base64" => STANDARD.encode(s.as_bytes()),
        "Decode" => String::from_utf8_lossy(&STANDARD.decode(s.trim())?).into_owned(),
        _ => {
            let n = if len.is_empty() {
                24
            } else {
                len.parse::<usize>()?
            };
            ensure!((8..=64).contains(&n), "8–64");
            let alphabet: &[u8] = if op == "Hex" {
                b"0123456789abcdef"
            } else {
                b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%^&*-_"
            };
            let mut bytes = zeroize::Zeroizing::new([0u8; 64]);
            let mut out = String::with_capacity(n);
            let limit = 256 / alphabet.len() * alphabet.len();
            while out.len() < n {
                getrandom::fill(bytes.as_mut()).map_err(|_| anyhow::anyhow!("random"))?;
                for byte in bytes.iter().map(|b| *b as usize).filter(|b| *b < limit) {
                    out.push(alphabet[byte % alphabet.len()] as char);
                    if out.len() == n {
                        break;
                    }
                }
            }
            out
        }
    })
}
#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub page: Page,
    pub(crate) action: &'static str,
    tab: usize,
}
impl Studio {
    pub fn stop_session(&mut self) {
        self.auto_lock = None;
        self.update_state = crate::updater::UpdateState::Idle;
        self.state.store.park();
        self.engine = Engine::stopped();
        self.media.reset();
        self.feedback = None;
        self.scan = None;
        self.chat = false;
        self.composer = false;
        zeroize::Zeroize::zeroize(&mut self.live.output[1]);
        for value in self.live.fields.values_mut() {
            zeroize::Zeroize::zeroize(value);
        }
        self.live = Default::default();
        self.close_search();
    }
    pub fn start_engine(state: &crate::account::Account, cx: &mut Context<Self>) -> Engine {
        let store = &state.store;
        let Some(session) = state.auth.as_ref().and_then(|a| a.session.as_ref()) else {
            return Engine::stopped();
        };
        let Ok(identity) = session.peer_key().and_then(|k| {
            crate::engine::channel::Identity::new(k, store.dir.clone(), session.data_key())
        }) else {
            return Engine::stopped();
        };
        identity.set_recovery_key(session.recovery_key().cloned());
        let (engine, rx) = Engine::start(
            std::sync::Arc::new(identity),
            store
                .get("pollIntervalMs", "10000")
                .parse()
                .unwrap_or(10000),
        );
        let generation = engine.generation;
        cx.spawn(async move |this, cx| {
            while let Ok(v) = rx.recv().await {
                if this
                    .update(cx, |s, cx| {
                        if s.engine.generation != generation || s.state.locked() {
                            return;
                        }
                        if v["type"] == "PEER_LIST_RESPONSE"
                            && v["self"] == s.live.own
                            && v["peers"].as_array() == Some(&s.live.peers)
                            && text(&v, "error") == s.live.issue
                        {
                            return;
                        }
                        if let Err(e) = s.receive(v, cx) {
                            s.state.status = e.to_string()
                        }
                        cx.notify()
                    })
                    .is_err()
                {
                    break;
                }
            }
            let _ = this.update(cx, |s, cx| {
                if s.engine.generation != generation || s.state.locked() {
                    return;
                }
                for event in [
                    serde_json::json!({
                        "type":"ENGINE_ERROR",
                        "message":"The engine event stream stopped unexpectedly."
                    }),
                    serde_json::json!({
                        "type":"PEER_STATUS",
                        "status":"disconnected",
                        "reason":"The engine task stopped."
                    }),
                ] {
                    if let Err(error) = s.receive(event, cx) {
                        s.state.status = error.to_string();
                    }
                }
                cx.notify();
            });
        })
        .detach();
        engine
    }
    pub fn send(&mut self, v: V) {
        if let Err(e) = self.engine.send(v) {
            self.state.status = e.to_string()
        }
    }
    pub fn preview_notice(&mut self, cx: &mut Context<Self>) {
        self.alert("התראת שולחן עבודה חיה".into(), cx)
    }
    pub fn alert(&mut self, title: String, cx: &mut Context<Self>) {
        if self.state.locked() {
            return;
        }
        let id = now().max(
            self.live
                .alerts
                .first()
                .map_or(0, |a| a.id.saturating_add(1)),
        );
        prepend(
            &mut self.live.alerts,
            crate::desktop::Notice::new(id, title.clone()),
            3,
        );
        self.desktop.notify(&title, &self.state.store.notice, cx);
        cx.notify();
    }
    fn receive(&mut self, v: V, cx: &mut Context<Self>) -> Result<()> {
        let kind = text(&v, "type");
        if kind == "LOCAL_PAIR_REQUEST" {
            let request = text(&v, "request").to_owned();
            self.live.pairing = Some(v);
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(60))
                    .await;
                let _ = this.update(cx, |s, cx| {
                    if s.live
                        .pairing
                        .as_ref()
                        .is_some_and(|p| p["request"] == request)
                    {
                        s.live.pairing = None;
                        cx.notify();
                    }
                });
            })
            .detach();
            return Ok(());
        }
        if kind == "PAIR_REQUEST_CANCELLED" {
            if self
                .live
                .pairing
                .as_ref()
                .is_some_and(|pairing| pairing["request"] == v["request"])
            {
                self.live.pairing = None;
                cx.notify();
            }
            return Ok(());
        }
        if kind == "LOCAL_PEER_LATENCY" {
            if self.live.connected() {
                self.live.peer_latency = v["micros"].as_u64();
            }
            return Ok(());
        }
        let mut alert = None;
        let l = &mut self.live;
        let detail = [
            "error",
            "message",
            "relativePath",
            "reason",
            "status",
            "fileName",
        ]
        .iter()
        .find_map(|k| v[*k].as_str().filter(|s| !s.is_empty()))
        .unwrap_or("");
        l.diag.record(
            kind,
            v["success"] == false || v["error"].as_str().is_some_and(|e| !e.is_empty()),
        );
        match kind {
            "PEER_LIST_RESPONSE" => {
                l.own = v["self"].clone();
                l.peers = v["peers"].as_array().cloned().unwrap_or_default();
                l.issue = text(&v, "error").into();
            }
            "LOCAL_VOICE_SEEN" => {
                let ip = text(&v, "ip");
                if v["joined"] == true {
                    l.voice_peers.insert(ip.to_owned());
                } else {
                    l.voice_peers.remove(ip);
                }
            }
            "LOCAL_VOICE_PEER" => l.voice_peer = v["joined"] == true,
            "WEBRTC_SIGNAL" if !self.state.locked() => {
                if v["mediaKind"] == "voice" && v.get("cameraId").is_none() && !self.media.room() {
                    return Ok(());
                }
                let peer = text(&l.peer, "tailscaleIp");
                if v["signalType"] == "offer" && v.get("cameraId").is_none() {
                    alert = Some(format!("{} · שיחה נכנסת", l.display()))
                }
                self.media.signal(peer, v)
            }
            "PEER_STATUS" => {
                if l.peer != v["peer"] {
                    l.peer_latency = None;
                    l.voice_peer = false;
                    self.media.rebind()
                }
                l.peer = v["peer"].clone();
                if let Some(peer) = v["peer"].as_object() {
                    let node = text(&v["peer"], "id");
                    if let Some(existing) = l.peers.iter_mut().find(|item| text(item, "id") == node)
                    {
                        *existing = V::Object(peer.clone());
                    }
                }
                if l.connected() {
                    l.suggested = None;
                }
                l.status = text(&v, "status").into();
                alert = Some(format!("{}  {}", l.display(), detail))
            }
            "PEER_KEY_CHANGED" => {
                let warning = crate::locale::message("peer.key_changed").to_owned();
                l.issue = warning.clone();
                alert = Some(warning);
            }
            "DEVICE_FORGOTTEN" => {
                let node = text(&v, "node");
                for peer in &mut l.peers {
                    if text(peer, "id") == node {
                        peer["pinned"] = json!(false);
                        peer["fingerprint"] = V::Null;
                        peer["pinnedAt"] = V::Null;
                    }
                }
                l.issue.clear();
                l.forget_confirmation = None;
                alert = Some(crate::locale::message("device.forgotten").to_owned());
            }
            "PEER_ONLINE_EVENT" => {
                if !l.connected() && !self.state.locked() && v["peer"]["tailscaleIp"].is_string() {
                    l.suggested = Some(v["peer"].clone())
                }
                alert = Some(format!(
                    "{} · {}",
                    text(&v["peer"], "hostName"),
                    crate::locale::translate("מכשיר זמין")
                ))
            }
            "ENGINE_ERROR" => alert = Some(detail.into()),
            "HEALTH" => l.health = v["payload"].clone(),
            "WATCH_STATUS" => {
                l.preview = None;
                l.conflict_compare = None;
                l.preview_id += 1;
                if v["error"].is_string() {
                    l.folder.clear();
                    l.receive_only = false;
                    l.pending_approvals.clear();
                    l.skipped_files.clear();
                    alert = Some(detail.into())
                } else {
                    l.folder = text(&v, "folderPath").into();
                    l.receive_only = v["receiveOnly"] == true;
                }
            }
            "SYNC_SKIPPED_FILES" => {
                l.skipped_files = v["items"].as_array().cloned().unwrap_or_default()
            }
            "SYNC_FILE_SKIPPED" => {
                let path = text(&v, "relativePath");
                l.skipped_files
                    .retain(|item| text(item, "relativePath") != path);
                prepend(&mut l.skipped_files, v, 500);
            }
            "SYNC_FILE_UNSKIPPED" => {
                let path = text(&v, "relativePath");
                l.skipped_files
                    .retain(|item| text(item, "relativePath") != path);
            }
            "RECEIVE_ONLY_STATUS" => l.receive_only = v["enabled"] == true,
            "PENDING_FILE_APPROVAL_LIST" => {
                l.pending_approvals = v["items"].as_array().cloned().unwrap_or_default()
            }
            "PENDING_FILE_APPROVAL" => {
                let id = text(&v, "id");
                if !l
                    .pending_approvals
                    .iter()
                    .any(|pending| text(pending, "id") == id)
                {
                    prepend(&mut l.pending_approvals, v, 100)
                }
            }
            "PENDING_FILE_APPROVAL_REMOVED" => {
                let id = text(&v, "id");
                l.pending_approvals
                    .retain(|pending| text(pending, "id") != id);
            }
            "SYNC_CONFLICT_EVENT" => {
                alert = Some(format!("הקובץ המקומי נשמר · {detail}"));
                prepend(&mut l.conflicts, v, 50)
            }
            "SYNC_CONFLICT_RESOLVED" => {
                let sync_id = text(&v, "syncId");
                l.conflicts
                    .retain(|conflict| text(conflict, "syncId") != sync_id);
                l.conflict_compare = None;
                l.preview_id += 1;
            }
            "FILE_SYNC_EVENT" => prepend(&mut l.activity, v, 50),
            "CHAT_MESSAGE" => {
                let mut received = v;
                if let Some(message) = received.as_object_mut() {
                    message.remove("local");
                }
                let existing = l.chat.iter().position(|m| {
                    m["local"] != true
                        && m["origin"] == received["origin"]
                        && m["id"] == received["id"]
                });
                match (text(&received, "action"), existing) {
                    ("edit", Some(i)) if received["origin"].is_string() => {
                        l.chat[i]["text"] = received["text"].clone();
                        l.chat[i]["edited"] = json!(true);
                    }
                    ("delete", Some(i)) if received["origin"].is_string() => {
                        l.chat.remove(i);
                    }
                    ("", None) => prepend(&mut l.chat, received, 80),
                    _ => {}
                }
            }
            "BOARD_SYNC" | "VAULT_SYNC" => merge(&mut self.state.store, &v)?,
            "SNAPSHOT_RESULT" => {
                let note = l.pending.take().unwrap_or_default();
                if v["success"] == true && v["fileName"].is_string() {
                    let mut list = self.state.store.snapshots.clone();
                    let pruned = v["prunedFiles"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(V::as_str)
                        .collect::<HashSet<_>>();
                    list.retain(|snapshot| {
                        snapshot
                            .file_path
                            .as_deref()
                            .is_none_or(|path| !pruned.contains(path))
                    });
                    prepend(
                        &mut list,
                        Snapshot {
                            id: Uuid::new_v4().to_string(),
                            file_name: text(&v, "fileName").into(),
                            file_path: v["filePath"].as_str().map(str::to_owned),
                            size_bytes: v["sizeBytes"].as_u64(),
                            author: self.state.name(),
                            note,
                            timestamp: v["timestamp"].as_i64().unwrap_or_else(now),
                        },
                        50,
                    );
                    self.state
                        .store
                        .put(TIMELINE, &serde_json::to_string(&list)?)?;
                    l.fields.remove("snapshot");
                    l.edits.remove("snapshot");
                    l.pulse = Some(std::time::Instant::now());
                    cx.spawn(async move |this, cx| {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(1200))
                            .await;
                        let _ = this.update(cx, |s, cx| {
                            if s.live
                                .pulse
                                .is_some_and(|at| at.elapsed().as_millis() >= 1200)
                            {
                                s.live.pulse = None;
                                cx.notify()
                            }
                        });
                    })
                    .detach();
                }
                alert = Some(detail.into())
            }
            _ => {}
        }
        if let Some(a) = alert {
            self.alert(a, cx)
        }
        Ok(())
    }
    pub fn results(&self) -> Vec<Hit> {
        let mut out = vec![];
        let q = self.query.trim().to_lowercase();
        let mut add = |page: Page, title: &str, action, tab, extra: &str| {
            let t = crate::locale::translate(title);
            if format!("{title} {t} {extra} {}", PAGES[page as usize].1)
                .to_lowercase()
                .contains(&q)
            {
                out.push(Hit {
                    page,
                    title: t.into(),
                    action,
                    tab,
                })
            }
        };
        for (title, act, tab, alias) in [
            ("יצירת גרסה", "snapshot", 0, "snapshot zip"),
            ("השתק מיקרופון", "mic", 0, "mute microphone"),
            ("שפה", "lang", 0, "language"),
            ("ערכת נושא", "theme", 0, "theme"),
            (
                "הפעל מחדש",
                "restart",
                0,
                "restart reload ctrl+shift+r הפעלה מחדש",
            ),
            ("כללי ושפה", "", 0, "general settings"),
            ("פרופיל ואבטחה", "", 2, "security"),
            ("רשת ו־Tailscale", "", 3, "network peers"),
            ("ביצועים", "", 4, "performance"),
            ("נעילה", "lock", 0, "lock"),
        ] {
            add(Page::Settings, title, act, tab, alias)
        }
        add(
            Page::Welcome,
            "מסך פתיחה",
            "",
            0,
            "welcome velocity onboarding",
        );
        for &(page, title, _) in &PAGES[..9] {
            add(page, title, "", 0, "")
        }
        for c in &self.state.store.cards {
            add(
                Page::Board,
                &c.title,
                "",
                0,
                &format!("{} {} card", c.author, c.body),
            )
        }
        let mut paths = HashSet::new();
        for e in &self.live.activity {
            let p = text(e, "relativePath");
            if paths.insert(p) {
                add(Page::Sync, p, "", 0, "file")
            }
        }
        out.truncate(if q.is_empty() { 7 } else { 9 });
        out
    }
    pub fn hit(&mut self, h: &Hit, cx: &mut Context<Self>) {
        self.close_search();
        if h.action == "restart" {
            self.exit_studio(true, cx);
            return;
        }
        match h.action {
            "snapshot" => self.snapshot(),
            "mic" => {
                if self.media.voice {
                    self.media.command("mute")
                } else {
                    self.navigate(Page::Voice)
                }
            }
            "lock" => self.navigate(Page::Login),
            "lang" | "theme" => {
                let store = &mut self.state.store;
                let (k, v) = if h.action == "lang" {
                    (
                        LANGUAGE,
                        if store.get(LANGUAGE, "he") == "en" {
                            "he"
                        } else {
                            "en"
                        },
                    )
                } else {
                    (
                        THEME,
                        match store.get(THEME, "dark") {
                            "dark" => "light",
                            "light" => "system",
                            _ => "dark",
                        },
                    )
                };
                if let Err(e) = store.put(k, v) {
                    self.state.status = e.to_string()
                }
            }
            _ => {
                self.navigate(h.page);
                self.tab = h.tab
            }
        }
    }
    pub fn snapshot(&mut self) {
        if self.live.pending.is_some() {
            return;
        }
        let mut request = msg("SNAPSHOT_CREATE");
        request["retentionCount"] = json!(
            self.state
                .store
                .get("snapshotRetentionCount", "20")
                .parse::<usize>()
                .unwrap_or(20)
                .clamp(1, 100)
        );
        request["retentionBytes"] = json!(
            self.state
                .store
                .get("snapshotRetentionBytes", "1073741824")
                .parse::<u64>()
                .unwrap_or(1_073_741_824)
                .clamp(16 * 1024 * 1024, 100 * 1024 * 1024 * 1024)
        );
        if let Err(e) = self.engine.send(request) {
            self.state.status = e.to_string()
        } else {
            self.live.pending = Some(self.live.field("snapshot").trim().into())
        }
    }
    pub fn live_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let Some(f) = self.live.focus else {
            return false;
        };
        let k = &event.keystroke;
        if k.modifiers.control && k.key == "k" {
            self.live.focus = None;
            return false;
        }
        match k.key.as_str() {
            "escape" if f == "chat-edit" => self.finish_chat_edit(),
            "escape" => self.live.focus = None,

            "enter" if !k.modifiers.shift && !matches!(f, "tool" | "base64" | "base64-result") => {
                match f {
                    "chat" => self.post(),
                    "chat-edit" => self.save_chat_edit(),
                    "snapshot" => self.snapshot(),
                    "vault-title" | "vault-content" => self.save_snippet(),
                    _ => self.live.focus = None,
                }
            }
            _ => {
                let text = self.live.fields.entry(f).or_default();
                let edit = self.live.edits.entry(f).or_insert_with(|| {
                    let mut e = crate::editor::Editor::default();
                    e.place_end(text.len());
                    e
                });
                edit.external(text, |e| {
                    let _ = e.key(
                        k,
                        if f == "log-query" { 128 } else { 100000 },
                        matches!(
                            f,
                            "tool"
                                | "vault-content"
                                | "base64"
                                | "base64-result"
                                | "chat"
                                | "edit-note"
                        ),
                        cx,
                    );
                });
            }
        }
        true
    }
    fn post(&mut self) {
        let s = self.live.field("chat").trim();
        if s.is_empty() {
            return;
        }
        let v = json!({"type":"CHAT_MESSAGE","sender":self.state.name(),"text":s,"timestamp":now(),"id":Uuid::new_v4().to_string()});
        if !valid(&v) {
            self.state.status = "ההודעה ארוכה מדי".into();
            return;
        }
        let mut local = v.clone();
        local["local"] = json!(true);
        prepend(&mut self.live.chat, local, 80);
        self.send(v);
        self.live.fields.remove("chat");
        self.live.edits.remove("chat");
    }
    pub(crate) fn finish_chat_edit(&mut self) {
        self.live.chat_edit = None;
        self.live.fields.remove("chat-edit");
        self.live.edits.remove("chat-edit");
        self.live.focus = Some("chat");
    }

    fn save_chat_edit(&mut self) {
        let value = self.live.field("chat-edit").trim().to_owned();
        if value.is_empty() || value.encode_utf16().count() > 10000 {
            return;
        }
        if let Some(id) = &self.live.chat_edit
            && let Some(m) = self
                .live
                .chat
                .iter_mut()
                .find(|m| m["local"] == true && m["id"] == *id)
        {
            m["text"] = json!(value);
            m["edited"] = json!(true);
            self.send(json!({"type":"CHAT_MESSAGE","action":"edit","id":id,"sender":self.state.name(),"timestamp":now(),"text":value}));
        }
        self.finish_chat_edit();
    }

    fn save_snippet(&mut self) {
        let l = &self.live;
        let title = l.field("vault-title").trim();
        let content = l.field("vault-content").trim();
        if title.is_empty() || content.is_empty() {
            self.state.status = "נדרשים כותרת ותוכן".into();
            return;
        }
        let v = json!({"type":"VAULT_SYNC","action":"upsert","timestamp":now(),"snippet":{"id":Uuid::new_v4().to_string(),"title":title,"content":content,"kind":KINDS[l.kind],"language":LANG[l.lang],"author":self.state.name(),"updatedAt":now()}});
        if self.record(v) {
            self.live.vault_editor = false;
            self.live.fields.remove("vault-title");
            self.live.fields.remove("vault-content");
            self.live.focus = None
        }
    }
    pub fn record(&mut self, v: V) -> bool {
        if let Err(e) = merge(&mut self.state.store, &v) {
            self.state.report_error(&e);
            return false;
        }
        self.send(v);
        true
    }
    pub(crate) fn edit_line(
        &self,
        key: &'static str,
        placeholder: &'static str,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let active = self.live.focus == Some(key);
        let value = self.live.field(key);
        let multiline = matches!(key, "tool" | "vault-content" | "base64" | "base64-result");
        row()
            .id(key)
            .when(
                matches!(
                    key,
                    "tool" | "base64" | "base64-result" | "timestamp" | "chat"
                ),
                |d| d.flex_row_reverse(),
            )
            .cursor_text()
            .w_full()
            .min_w_0()
            .h(px(if multiline {
                if key == "tool" { 240. } else { 108. }
            } else {
                36.
            }))
            .when(multiline, |r| r.items_start().py(px(8.)))
            .px(px(10.))
            .rounded(px(8.))
            .border_1()
            .border_color(paint(if active { BLUE } else { LINE }))
            .bg(paint(if multiline { CANVAS } else { FIELD }))
            .child(crate::editor::Target::Live(key).surface(
                value,
                &crate::locale::localized(placeholder.into()),
                self.live.edits.get(key),
                active,
                crate::editor::Style {
                    multi: multiline,
                    code: multiline && key != "base64",
                    right: !crate::locale::english()
                        && !matches!(key, "tool" | "base64-result" | "timestamp"),
                    ..Default::default()
                },
                cx,
            ))
    }
    pub fn action(
        &self,
        id: impl Into<ElementId>,
        title: &'static str,
        cx: &Context<Self>,
        f: impl Fn(&mut Studio, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        self.styled_action(id, title, false, cx, f)
    }
    fn styled_action(
        &self,
        id: impl Into<ElementId>,
        title: &'static str,
        primary: bool,
        cx: &Context<Self>,
        f: impl Fn(&mut Studio, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        center()
            .id(id)
            .keyboard_control()
            .cursor_pointer()
            .bg(paint(if primary { BLUE } else { FIELD }))
            .rounded(px(8.))
            .px(px(12.))
            .h(px(32.))
            .hover(move |s| s.bg(paint(if primary { 0x7bb3e8 } else { BORDER })))
            .active(|s| s.opacity(0.74))
            .child(bold(title, 12., if primary { 0x081529 } else { BLUE }))
            .on_click(cx.listener(move |s, _, _, cx| {
                s.live.focus = None;
                f(s, cx);
                cx.notify()
            }))
    }
    pub fn copy(
        &self,
        id: impl Into<ElementId>,
        value: String,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        self.action(id, "העתקה", cx, move |s, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(value.clone()));
            s.alert("הועתק".into(), cx)
        })
    }
    fn copy_sensitive(
        &self,
        id: &'static str,
        title: &'static str,
        value: &str,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let value = zeroize::Zeroizing::new(value.to_owned());
        self.action(id, title, cx, move |studio, cx| {
            if let Err(error) = studio.desktop.copy_sensitive(&value, cx) {
                studio.state.report_error(&error.into());
            } else {
                studio.alert(
                    crate::locale::typed(crate::locale::Message::SecretCopied).into(),
                    cx,
                );
            }
        })
    }
    pub fn devices(&self, cx: &Context<Self>) -> Div {
        let en = crate::locale::english();
        let online = self.live.own["online"] == true && self.live.issue.is_empty();
        let ip = text(&self.live.own, "tailscaleIp");
        let host = text(&self.live.own, "hostName");
        let color = if online { GREEN } else { SUBTLE };
        let status = if online { "מחובר" } else { "מנותק" };
        let mut g = group()
            .w_full()
            .flex_shrink_0()
            .p(px(20.))
            .gap(px(16.))
            .child(
                row()
                    .w_full()
                    .gap(px(10.))
                    .child(self.action("refresh", "רענן", cx, |s, _| {
                        s.send(msg("PEER_LIST_REQUEST"))
                    }))
                    .when(
                        self.live.connected() || self.live.status == "connecting",
                        |r| {
                            r.child(self.action("disconnect", "ניתוק", cx, |s, _| {
                                s.send(msg("DISCONNECT_PEER"))
                            }))
                        },
                    )
                    .child(div().flex_1())
                    .child(
                        row()
                            .gap(px(6.))
                            .px(px(10.))
                            .py(px(4.))
                            .rounded_full()
                            .bg(glass(color, 0.1))
                            .child(label(status, 12., color))
                            .child(dot(color, 7.)),
                    )
                    .child(bold("Tailscale", 15., TEXT))
                    .child(icon(glyph!("radio"), 18., BLUE)),
            )
            .child(
                row().w_full().gap(px(12.)).children(
                    [
                        (
                            if en {
                                "Peer latency"
                            } else {
                                "השהיה מול העמית"
                            },
                            self.live
                                .peer_latency
                                .filter(|_| self.live.connected())
                                .map_or_else(
                                    || "—".into(),
                                    |us| format!("{:.1} ms", us as f64 / 1000.),
                                ),
                        ),
                        (
                            if en {
                                "Virtual IP"
                            } else {
                                "כתובת IP וירטואלית"
                            },
                            if ip.is_empty() { "—" } else { ip }.into(),
                        ),
                        (
                            if en {
                                "Local node"
                            } else {
                                "מכשיר מקומי"
                            },
                            if host.is_empty() { "—" } else { host }.into(),
                        ),
                    ]
                    .map(|(title, value)| {
                        col()
                            .flex_1()
                            .min_w_0()
                            .p(px(12.))
                            .gap(px(6.))
                            .rounded(px(10.))
                            .border_1()
                            .border_color(paint(LINE))
                            .bg(glass(FIELD, 0.62))
                            .when(!en, |d| d.text_right())
                            .child(label(title, 12., MUTED))
                            .child(mono(value, 13., TEXT).truncate())
                    }),
                ),
            )
            .when(!ip.is_empty(), |g| {
                g.child(
                    row()
                        .w_full()
                        .justify_between()
                        .child(self.copy("copy-ip", ip.into(), cx))
                        .child(label(
                            if en {
                                "Virtual IP"
                            } else {
                                "כתובת IP וירטואלית"
                            },
                            12.,
                            MUTED,
                        )),
                )
            })
            .child(rule())
            .child(
                row()
                    .gap(px(8.))
                    .child(label(
                        if self.live.connected() || self.live.status == "connecting" {
                            self.live.display()
                        } else {
                            "אין חיבור פעיל".to_owned()
                        },
                        13.,
                        BLUE,
                    ))
                    .child(bold(
                        if en {
                            "Active connection"
                        } else {
                            "חיבור פעיל"
                        },
                        13.,
                        TEXT,
                    )),
            );
        if let Some(fingerprint) = self.live.peer["fingerprint"].as_str() {
            g = g.child(
                mono(
                    format!("SHA-256  {}", crate::locale::isolate(fingerprint)),
                    11.,
                    MUTED,
                )
                .whitespace_normal(),
            );
        }
        if !self.live.issue.is_empty() {
            g = g.child(label(self.live.issue.clone(), 12., AMBER).whitespace_normal())
        }
        if self.live.peers.is_empty() && !self.live.connected() {
            g = g.child(label("אין כרגע חברים מחוברים", 13., MUTED))
        }
        for (i, p) in self.live.peers.iter().enumerate() {
            let ip = text(p, "tailscaleIp").to_owned();
            let node = text(p, "id").to_owned();
            let name = text(p, "hostName").to_owned();
            let pinned = p["pinned"] == true;
            let pin_date = p["pinnedAt"]
                .as_i64()
                .and_then(chrono::DateTime::from_timestamp_millis)
                .map(|date| {
                    date.with_timezone(&chrono::Local)
                        .format("%d/%m/%Y")
                        .to_string()
                })
                .unwrap_or_else(|| crate::locale::message("device.date_unknown").to_owned());
            let mut device = row().gap(px(12.)).child(label(
                format!(
                    "{}  ·  {}",
                    crate::locale::isolate(&name),
                    crate::locale::isolate(&ip)
                ),
                13.,
                TEXT,
            ));
            if pinned {
                device = device
                    .child(label(
                        format!("{}: {pin_date}", crate::locale::message("device.pinned_on")),
                        11.,
                        MUTED,
                    ))
                    .child(self.action(
                        ("forget-device", i),
                        crate::locale::message("device.forget"),
                        cx,
                        move |s, _| {
                            s.live.forget_confirmation = Some(json!({"id":node,"hostName":name}));
                        },
                    ));
            } else {
                device = device.child(label(
                    crate::locale::message("device.unpinned"),
                    11.,
                    SUBTLE,
                ));
            }
            if self.live.peer["id"] != p["id"] {
                device = device.child(self.action(
                    ("connect", i),
                    crate::locale::message("device.connect"),
                    cx,
                    move |s, _| {
                        s.send(json!({
                            "type":"CONNECT_PEER",
                            "peerIp":ip,
                            "localDisplayName":s.state.name()
                        }))
                    },
                ));
            }
            g = g.child(device);
        }
        g
    }
    pub fn chat_view(&self, cx: &Context<Self>) -> Div {
        let mut list = col()
            .id("chat-feed")
            .min_h_0()
            .flex_1()
            .gap(px(8.))
            .overflow_y_scroll();
        if self.live.chat.is_empty() {
            list = list.child(
                center()
                    .p(px(16.))
                    .child(label("עדיין אין הודעות", 12., SUBTLE)),
            )
        }
        let en = crate::locale::english();
        for (i, m) in self.live.chat.iter().enumerate() {
            let id = text(m, "id").to_owned();
            let value = text(m, "text").to_owned();
            let editing = m["local"] == true && self.live.chat_edit.as_ref() == Some(&id);
            let action = |key, image| {
                center()
                    .id((key, i))
                    .size(px(23.))
                    .rounded(px(5.))
                    .cursor_pointer()
                    .hover(|d| d.bg(paint(BORDER)))
                    .child(icon(image, 13., MUTED))
            };
            let copy = value.clone();
            let edit = id.clone();
            let draft = value.clone();
            let own = m["local"] == true;
            let identity = m["origin"].clone();
            let deleting = self
                .live
                .chat_deleting
                .as_ref()
                .is_some_and(|(key, origin, local)| {
                    *key == id && *origin == identity && *local == own
                });
            let message = group()
                    .flex_shrink_0()
                    .min_w_0()
                    .id(("message", i))
                    .group("chat-message")
                    .child(
                        row()
                            .w_full()
                            .justify_between()
                            .child(
                                row()
                                    .gap(px(3.))
                                    .invisible()
                                    .group_hover("chat-message", |d| d.visible())
                                    .child(action("chat-copy", glyph!("copy")).on_click(
                                        cx.listener(move |s, _, _, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                copy.clone(),
                                            ));
                                            s.alert(if en { "Copied" } else { "הועתק" }.into(), cx);
                                        }),
                                    ))
                                    .when(own, |d| {
                                        d.child(
                                            action("chat-edit-button", glyph!("square-pen")).on_click(
                                                cx.listener(move |s, _, _, cx| {
                                                    s.live.chat_edit = Some(edit.clone());
                                                    s.live
                                                        .fields
                                                        .insert("chat-edit", draft.clone());
                                                    s.live.edits.remove("chat-edit");
                                                    s.live.focus = Some("chat-edit");
                                                    cx.notify();
                                                }),
                                            ),
                                        )
                                    })
                                    .child(action("chat-delete", glyph!("trash-2")).on_click(
                                        cx.listener(move |s, _, _, cx| {
                                            if s.live.chat_deleting.is_some() { return }
                                            s.live.chat_deleting = Some((id.clone(), identity.clone(), own));
                                            cx.spawn(async move |this, cx| {
                                                cx.background_executor().timer(std::time::Duration::from_millis(140)).await;
                                                let _ = this.update(cx, |s, cx| {
                                                    let Some((id, identity, own)) = s.live.chat_deleting.take() else { return };
                                                    s.live.chat.retain(|m| m["id"] != id || m["origin"] != identity || (m["local"] == true) != own);
                                                    if own {
                                                        s.send(json!({"type":"CHAT_MESSAGE","action":"delete","id":id,"sender":s.state.name(),"timestamp":now()}));
                                                    }
                                                    if own && s.live.chat_edit.as_ref() == Some(&id) { s.finish_chat_edit(); }
                                                    cx.notify();
                                                });
                                            }).detach();
                                            cx.notify();
                                        }),
                                    )),
                            )
                            .child(bold(text(m, "sender").to_owned(), 12., BLUE).truncate()),
                    )
                    .when(editing, |d| d.child(self.edit_line("chat-edit", "", cx)))
                    .when(!editing, |d| {
                        d.child(
                            label(value, 13., TEXT)
                                .whitespace_normal()
                                .w_full()
                                .when(!en, |d| d.text_right()),
                        )
                    })
                    .when(m["edited"] == true, |d| {
                        d.child(label(if en { "Edited" } else { "נערך" }, 10., SUBTLE))
                    })
                    .when(m["codeSnippet"].is_string(), |d| {
                        d.child(
                            div()
                                .font_family("Consolas")
                                .text_size(px(12.))
                                .child(text(m, "codeSnippet").to_owned()),
                        )
                        .child(self.copy(
                            ("code", i),
                            text(m, "codeSnippet").into(),
                            cx,
                        ))
                    });
            list = if deleting {
                list.child(message.with_animation(
                    ("remove-chat", i),
                    Animation::new(std::time::Duration::from_millis(140)),
                    |d, t| d.opacity(1. - ease_out(t)),
                ))
            } else {
                list.child(message)
            };
        }
        col()
            .w(px(300.))
            .flex_shrink_0()
            .h_full()
            .border_r_1()
            .border_color(paint(LINE))
            .bg(glass(PANEL, 0.95))
            .child(
                row()
                    .h(px(48.))
                    .px(px(16.))
                    .justify_end()
                    .child(bold("צ׳אט מהיר", 13., TEXT)),
            )
            .child(rule())
            .child(list.p(px(12.)))
            .child(rule())
            .child(
                row()
                    .flex_row()
                    .gap(px(6.))
                    .p(px(10.))
                    .child(
                        center()
                            .id("chat-send")
                            .size(px(32.))
                            .rounded(px(8.))
                            .bg(paint(BLUE))
                            .cursor_pointer()
                            .hover(|d| d.bg(paint(HOVER)))
                            .active(|d| d.opacity(0.75))
                            .child(icon(glyph!("send"), 15., CANVAS))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.post();
                                s.live.focus = Some("chat");
                                cx.notify()
                            })),
                    )
                    .child(
                        div().flex_1().min_w_0().child(
                            self.edit_line("chat", "כתוב הודעה או הדבק קוד...", cx)
                                .h(px(32.)),
                        ),
                    ),
            )
    }
}

impl Studio {
    fn choose_folder(&mut self, cx: &mut Context<Self>) {
        let job = cx
            .background_executor()
            .spawn(async { rfd::FileDialog::new().pick_folder() });
        cx.spawn(async move |this, cx| {
            if let Some(path) = job.await {
                let _ = this.update(cx, |s, cx| {
                    if !s.state.locked() {
                        s.send(json!({"type":"WATCH_FOLDER","folderPath":path}));
                        cx.notify()
                    }
                });
            }
        })
        .detach()
    }

    fn preview_file(&mut self, path: String, cx: &mut Context<Self>) {
        let root = std::path::PathBuf::from(&self.live.folder);
        self.live.preview_id += 1;
        let id = self.live.preview_id;
        let job = cx.background_spawn(async move {
            let bytes = crate::engine::files::preview(&root, &path);
            (path, bytes)
        });
        cx.spawn(async move |this, cx| {
            let (name, data) = job.await;
            let _ = this.update(cx, |s, cx| {
                if s.live.preview_id != id || s.state.locked() {
                    return;
                }
                match data {
                    Ok(bytes) => s.live.preview = Some((name, bytes)),
                    Err(e) => s.state.status = e.to_string(),
                }
                cx.notify();
            });
        })
        .detach()
    }
    fn compare_conflict(&mut self, path: String, conflict_path: String, cx: &mut Context<Self>) {
        let root = std::path::PathBuf::from(&self.live.folder);
        self.live.preview_id += 1;
        let id = self.live.preview_id;
        let job = cx.background_spawn(async move {
            let local = crate::engine::files::preview(&root, &path)?;
            let remote = crate::engine::files::preview(&root, &conflict_path)?;
            anyhow::ensure!(
                std::str::from_utf8(&local).is_ok() && std::str::from_utf8(&remote).is_ok(),
                "{}",
                crate::locale::message("sync.compare_text_only")
            );
            Ok::<_, anyhow::Error>((path, local, remote))
        });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |s, cx| {
                if s.live.preview_id != id || s.state.locked() {
                    return;
                }
                match result {
                    Ok((name, local, remote)) => {
                        s.live.conflict_compare = Some((name, local, remote))
                    }
                    Err(error) => s.state.status = error.to_string(),
                }
                cx.notify();
            });
        })
        .detach()
    }
    fn resolve_conflict(&mut self, event: V, resolution: &'static str) {
        self.send(json!({
            "type":"RESOLVE_CONFLICT",
            "relativePath":event["relativePath"],
            "conflictPath":event["conflictPath"],
            "syncId":event["syncId"],
            "localHash":event["localHash"],
            "remoteHash":event["remoteHash"],
            "resolution":resolution
        }));
    }
    fn snapshot_row(&self, cx: &Context<Self>) -> Div {
        row()
            .w_full()
            .gap(px(8.))
            .child(self.action(
                "make",
                if self.live.pending.is_some() {
                    "יוצר גרסה…"
                } else {
                    "צור גרסה"
                },
                cx,
                |s, _| s.snapshot(),
            ))
            .child(
                div()
                    .flex_1()
                    .child(self.edit_line("snapshot", "הערה לגרסה", cx)),
            )
    }
    pub fn pair_prompt(&self, peer: &V, cx: &Context<Self>) -> Div {
        let ip = text(peer, "ip");
        let name = self
            .live
            .peers
            .iter()
            .find(|p| p["tailscaleIp"] == ip)
            .map_or_else(|| text(peer, "name"), |p| text(p, "hostName"));
        panel().absolute().bottom(px(20.)).left(px(20.)).w(px(450.))
            .p(px(16.)).gap(px(10.)).border_color(paint(BLUE)).shadow_lg().occlude()
            .child(bold(crate::locale::message("pair.new_device"), 16., TEXT))
            .child(label(format!("{} · {}", crate::locale::isolate(name), crate::locale::isolate(ip)), 13., MUTED).whitespace_normal())
            .child(label(crate::locale::message("pair.compare_codes"), 12., AMBER).whitespace_normal())
            .child(center().w_full().py(px(8.)).child(mono(text(peer, "sas").to_owned(), 30., BLUE)))
            .child(label(crate::locale::message("pair.fingerprint"), 11., MUTED))
            .child(mono(text(peer, "fingerprint").to_owned(), 10., TEXT).text_left().whitespace_normal())
            .child(self.copy_sensitive("pair-copy", crate::locale::typed(crate::locale::Message::CopyFingerprint), text(peer, "fingerprint"), cx))
            .child(row().gap(px(8.)).children([false,true].map(|approve| {
                let request = text(peer, "request").to_owned();
                let title = crate::locale::message(if approve {
                    "pair.approve"
                } else {
                    "pair.reject"
                });
                self.styled_action(("pair", usize::from(approve)), title, approve, cx, move |s,_| {
                    s.live.pairing = None;
                    s.send(json!({"type":"LOCAL_PAIR_DECISION","request":request,"approve":approve}));
                })
            })))
    }
    pub fn forget_device_prompt(&self, peer: &V, cx: &Context<Self>) -> Div {
        let node = text(peer, "id").to_owned();
        let name = text(peer, "hostName").to_owned();
        panel()
            .absolute()
            .bottom(px(20.))
            .left(px(20.))
            .w(px(420.))
            .p(px(16.))
            .gap(px(12.))
            .border_color(paint(AMBER))
            .shadow_lg()
            .occlude()
            .child(bold(crate::locale::message("device.forget_title"), 16., TEXT))
            .child(label(
                format!("{} · {}", crate::locale::message("device.forget_confirm"), name),
                13.,
                MUTED,
            ))
            .child(
                row()
                    .gap(px(8.))
                    .child(self.action(
                        "forget-cancel",
                        crate::locale::message("device.cancel"),
                        cx,
                        |s, _| s.live.forget_confirmation = None,
                    ))
                    .child(self.styled_action(
                        "forget-confirm",
                        crate::locale::message("device.forget"),
                        true,
                        cx,
                        move |s, _| {
                            s.live.forget_confirmation = None;
                            s.send(json!({"type":"FORGET_DEVICE","node":node,"timestamp":crate::engine::protocol::now()}));
                        },
                    )),
            )
    }
    pub fn peer_prompt(&self, peer: &V, cx: &Context<Self>) -> Div {
        let ip = text(peer, "tailscaleIp").to_string();
        panel().absolute().bottom(px(16.)).when(crate::locale::english(),|s|s.right(px(16.))).when(!crate::locale::english(),|s|s.left(px(16.))).w(px(320.)).p(px(14.)).gap(px(10.)).border_color(paint(BLUE))
 .child(row().gap(px(8.)).child(self.action("dismiss-peer","×",cx,|s,_|s.live.suggested=None)).child(div().flex_1().min_w_0().child(bold(text(peer,"hostName").to_owned(),14.,TEXT).truncate())).child(icon(glyph!("radio"),18.,BLUE)))
 .child(row().justify_between().child(self.action("join-peer","חיבור",cx,move|s,_|{s.live.suggested=None;s.send(json!({"type":"CONNECT_PEER","peerIp":ip,"localDisplayName":s.state.name()}))})).child(label("מכשיר זמין",13.,MUTED)))
    }
    pub(crate) fn generate_secret(&mut self, hex: bool) {
        self.live.hex_mode = hex;
        zeroize::Zeroize::zeroize(&mut self.live.output[1]);
        self.live.output[1] = tool(
            if hex { "Hex" } else { "Password" },
            "",
            self.live.field("length"),
        )
        .unwrap_or_else(|e| e.to_string());
    }
    pub(crate) fn set_length(&mut self, n: u8) {
        if self.live.field("length").parse::<u8>().unwrap_or(24) != n {
            self.live.fields.insert("length", n.to_string());
            self.generate_secret(self.live.hex_mode);
        }
    }
    pub fn live_screen(&self, wide: bool, cx: &Context<Self>) -> Div {
        let (_, title, ic) = PAGES[self.page as usize];
        let l = &self.live;
        let mut list = col()
            .id(("content", self.page as usize))
            .min_h_0()
            .flex_1()
            .gap(px(12.))
            .overflow_y_scroll();
        match self.page {
            Page::Sync => {
                list = list
                    .gap(px(20.))
                    .child(guide(false))
                    .child(
                        row()
                            .flex_shrink_0()
                            .rounded(px(12.))
                            .bg(paint(PANEL))
                            .border_1()
                            .border_color(paint(BORDER))
                            .p(px(16.))
                            .gap(px(8.))
                            .child(
                                chip(
                                    glyph!("archive"),
                                    if l.pending.is_some() {
                                        "יוצר גרסה…"
                                    } else {
                                        "שמור תמונת מצב"
                                    },
                                    true,
                                )
                                .h(px(36.))
                                .id("make-sync")
                                .cursor_pointer()
                                .hover(|d| d.bg(paint(HOVER)))
                                .active(|d| d.opacity(0.8))
                                .on_click(cx.listener(
                                    |s, _, _, cx| {
                                        if s.live.folder.is_empty() {
                                            s.state.status = "לא נבחרה תיקייה".into()
                                        } else {
                                            s.snapshot()
                                        }
                                        cx.notify()
                                    },
                                )),
                            )
                            .child(
                                chip(glyph!("folder-open"), "בחר תיקייה", false)
                                    .id("pick")
                                    .h(px(36.))
                                    .cursor_pointer()
                                    .hover(|d| d.border_color(paint(BLUE)))
                                    .on_click(cx.listener(|s, _, _, cx| s.choose_folder(cx))),
                            )
                            .when(!l.folder.is_empty(), |r| {
                                r.child(self.action(
                                    "unwatch",
                                    "הפסק סנכרון",
                                    cx,
                                    |s, _| s.send(msg("UNWATCH_FOLDER")),
                                ))
                            })
                            .child(
                                col()
                                    .min_w_0()
                                    .flex_1()
                                    .gap(px(2.))
                                    .items_end()
                                    .when(crate::locale::english(), |s| s.items_start())
                                    .child(mono("תיקייה מסונכרנת", 10., SUBTLE))
                                    .child(
                                        mono(
                                            if l.folder.is_empty() {
                                                "לא נבחרה תיקייה".to_owned()
                                            } else {
                                                l.folder.clone()
                                            },
                                            12.5,
                                            TEXT,
                                        )
                                        .truncate()
                                        .max_w_full(),
                                    ),
                            )
                            .child(
                                center()
                                    .size(px(40.))
                                    .rounded(px(8.))
                                    .bg(rgba(0x5b9bd526))
                                    .border_1()
                                    .border_color(rgba(0x5b9bd566))
                                    .child(icon(glyph!("folder-git-2"), 20., BLUE)),
                            ),
                    )
                    .when(!l.folder.is_empty(), |d| {
                        d.child(label(
                            "שינויים ומחיקות בתיקייה יסונכרנו עם המכשיר המחובר.",
                            12.,
                            AMBER,
                        ))
                        .child(
                            row()
                                .gap(px(8.))
                                .child(self.action(
                                    "receive-only-toggle",
                                    crate::locale::message("sync.receive_only"),
                                    cx,
                                    |s, _| {
                                        s.send(json!({
                                            "type":"SET_RECEIVE_ONLY",
                                            "enabled":!s.live.receive_only
                                        }))
                                    },
                                ))
                                .child(label(
                                    crate::locale::message(if l.receive_only {
                                        "sync.receive_only_active"
                                    } else {
                                        "sync.two_way_active"
                                    }),
                                    12.,
                                    if l.receive_only { AMBER } else { MUTED },
                                )),
                        )
                        .when(l.receive_only, |d| {
                            d.child(label(
                                crate::locale::message("sync.approval_notice"),
                                12.,
                                AMBER,
                            ))
                        })
                    });
                if !l.skipped_files.is_empty() {
                    let mut skipped = group().flex_shrink_0().child(label(
                        crate::locale::message("sync.skipped_files"),
                        12.,
                        MUTED,
                    ));
                    for item in &l.skipped_files {
                        skipped = skipped.child(
                            row()
                                .justify_between()
                                .gap(px(12.))
                                .child(
                                    mono(text(item, "relativePath"), 11., TEXT)
                                        .truncate()
                                        .max_w_full(),
                                )
                                .child(label(
                                    crate::locale::message(if text(item, "reason") == "size" {
                                        "sync.skipped_size"
                                    } else {
                                        "sync.skipped_ignore"
                                    }),
                                    11.,
                                    MUTED,
                                )),
                        );
                    }
                    list = list.child(skipped);
                }
                if let Some((name, local, remote)) = &l.conflict_compare {
                    list = list.child(
                        group()
                            .flex_shrink_0()
                            .child(
                                row()
                                    .justify_between()
                                    .child(mono(
                                        crate::locale::message("sync.compare_title"),
                                        12.,
                                        TEXT,
                                    ))
                                    .child(self.action(
                                        "close-conflict-compare",
                                        crate::locale::message("sync.close_compare"),
                                        cx,
                                        |s, _| s.live.conflict_compare = None,
                                    )),
                            )
                            .child(
                                row()
                                    .w_full()
                                    .gap(px(10.))
                                    .child(
                                        group()
                                            .w(px(360.))
                                            .child(label(
                                                crate::locale::message("sync.compare_local"),
                                                11.,
                                                MUTED,
                                            ))
                                            .child(
                                                div()
                                                    .id("conflict-local")
                                                    .max_h(px(240.))
                                                    .overflow_y_scroll()
                                                    .font_family("Consolas")
                                                    .text_size(px(11.))
                                                    .child(
                                                        String::from_utf8_lossy(local).into_owned(),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        group()
                                            .w(px(360.))
                                            .child(label(
                                                crate::locale::message("sync.compare_remote"),
                                                11.,
                                                MUTED,
                                            ))
                                            .child(
                                                div()
                                                    .id("conflict-remote")
                                                    .max_h(px(240.))
                                                    .overflow_y_scroll()
                                                    .font_family("Consolas")
                                                    .text_size(px(11.))
                                                    .child(
                                                        String::from_utf8_lossy(remote)
                                                            .into_owned(),
                                                    ),
                                            ),
                                    ),
                            )
                            .child(mono(name.clone(), 10., MUTED)),
                    );
                }
                if let Some((name, bytes)) = &l.preview {
                    let mut preview = group().flex_shrink_0().child(
                        row()
                            .gap(px(8.))
                            .child(self.action("stop-preview", "סגור", cx, |s, _| {
                                s.live.preview = None
                            }))
                            .child(mono(name.clone(), 13., TEXT)),
                    );
                    let format = match image::guess_format(bytes) {
                        Ok(image::ImageFormat::Png) => Some(ImageFormat::Png),
                        Ok(image::ImageFormat::Jpeg) => Some(ImageFormat::Jpeg),
                        Ok(image::ImageFormat::WebP) => Some(ImageFormat::Webp),
                        _ => None,
                    };
                    if let Some(f) = format {
                        preview = preview.child(
                            img(std::sync::Arc::new(Image::from_bytes(f, bytes.clone())))
                                .w_full()
                                .h(px(240.))
                                .object_fit(ObjectFit::Contain),
                        )
                    } else {
                        preview = preview.child(
                            div()
                                .id("file-text")
                                .max_h(px(240.))
                                .w_full()
                                .overflow_y_scroll()
                                .font_family("Consolas")
                                .text_size(px(12.))
                                .child(String::from_utf8_lossy(bytes).into_owned()),
                        )
                    }
                    list = list.child(preview);
                }
                list = list.child(
                    panel()
                        .rounded(px(12.))
                        .flex_shrink_0()
                        .child(row().justify_end().px(px(16.)).py(px(12.)).child(mono(
                            "פעילות אחרונה",
                            11.,
                            MUTED,
                        )))
                        .child(rule())
                        .when(l.activity.is_empty() && l.conflicts.is_empty(), |d| {
                            d.child(center().py(px(24.)).child(mono(
                                "ממתין לשינויים בקבצים...",
                                12.,
                                SUBTLE,
                            )))
                        }),
                );
                if !l.pending_approvals.is_empty() {
                    list = list.child(
                        panel()
                            .rounded(px(12.))
                            .flex_shrink_0()
                            .child(row().justify_end().px(px(16.)).py(px(12.)).child(bold(
                                crate::locale::message("sync.pending_approvals"),
                                12.,
                                AMBER,
                            )))
                            .child(rule()),
                    );
                    for (idx, approval) in l.pending_approvals.iter().enumerate() {
                        let id = text(approval, "id").to_owned();
                        let relative_path = text(approval, "relativePath").to_owned();
                        let origin_host = text(approval, "originHost").to_owned();
                        let action_key = match text(approval, "action") {
                            "add" | "change" => "sync.update",
                            "unlink" => "sync.remove",
                            "addDir" => "sync.create_directory",
                            "unlinkDir" => "sync.remove_directory",
                            _ => "sync.pending_approvals",
                        };
                        let approve_id = id.clone();
                        let reject_id = id;
                        list = list.child(
                            row()
                                .flex_shrink_0()
                                .gap(px(8.))
                                .px(px(14.))
                                .py(px(8.))
                                .child(
                                    col()
                                        .flex_1()
                                        .min_w_0()
                                        .gap(px(2.))
                                        .child(mono(relative_path, 11., TEXT).truncate())
                                        .child(
                                            row()
                                                .gap(px(6.))
                                                .child(label(
                                                    crate::locale::message(action_key),
                                                    11.,
                                                    MUTED,
                                                ))
                                                .child(label(origin_host, 11., MUTED)),
                                        ),
                                )
                                .child(self.action(
                                    ("approve-file", idx),
                                    crate::locale::message("sync.approve"),
                                    cx,
                                    move |s, _| {
                                        s.send(json!({
                                            "type":"APPROVE_PENDING_FILE",
                                            "id":approve_id
                                        }))
                                    },
                                ))
                                .child(self.action(
                                    ("reject-file", idx),
                                    crate::locale::message("sync.reject"),
                                    cx,
                                    move |s, _| {
                                        s.send(json!({
                                            "type":"REJECT_PENDING_FILE",
                                            "id":reject_id
                                        }))
                                    },
                                )),
                        );
                    }
                }
                for (idx, e) in l.conflicts.iter().chain(&l.activity).enumerate() {
                    let file = text(e, "relativePath").to_string();
                    let conflict = e["type"] == "SYNC_CONFLICT_EVENT";
                    let conflict_path = text(e, "conflictPath").to_string();
                    let compare_file = file.clone();
                    let compare_copy = conflict_path.clone();
                    let keep_event = e.clone();
                    let accept_event = e.clone();
                    list = list.child(
                        row()
                            .flex_shrink_0()
                            .justify_end()
                            .gap(px(12.))
                            .px(px(14.))
                            .h(px(38.))
                            .bg(paint(PANEL))
                            .rounded(px(8.))
                            .when(
                                !conflict
                                    && !l.folder.is_empty()
                                    && !matches!(
                                        text(e, "action"),
                                        "unlink" | "unlinkDir" | "addDir"
                                    ),
                                |row| {
                                    row.child(self.action(
                                        ("preview", idx),
                                        "תצוגה",
                                        cx,
                                        move |s, cx| s.preview_file(file.clone(), cx),
                                    ))
                                },
                            )
                            .when(conflict && e["resolutionAvailable"] == true, |row| {
                                row.child(self.action(
                                    ("compare-conflict", idx),
                                    crate::locale::message("sync.compare"),
                                    cx,
                                    move |s, cx| {
                                        s.compare_conflict(
                                            compare_file.clone(),
                                            compare_copy.clone(),
                                            cx,
                                        )
                                    },
                                ))
                                .child(self.action(
                                    ("keep-local", idx),
                                    crate::locale::message("sync.keep_local"),
                                    cx,
                                    move |s, _| {
                                        s.resolve_conflict(keep_event.clone(), "keep-local")
                                    },
                                ))
                                .child(self.action(
                                    ("accept-remote", idx),
                                    crate::locale::message("sync.accept_remote"),
                                    cx,
                                    move |s, _| {
                                        s.resolve_conflict(accept_event.clone(), "accept-remote")
                                    },
                                ))
                            })
                            .child(mono(text(e, "relativePath").to_string(), 12., TEXT).truncate())
                            .child(label(
                                format!(
                                    "{} · {} {}",
                                    text(e, "originHost"),
                                    text(e, "direction"),
                                    if conflict {
                                        "התנגשות · העותק המקומי נשמר"
                                    } else {
                                        text(e, "action")
                                    }
                                ),
                                12.,
                                if conflict { AMBER } else { BLUE },
                            )),
                    )
                }
            }
            Page::Vault => {
                list = list
                    .gap(px(20.))
                    .child(guide(true))
                    .when(l.vault_editor, |r| {
                        r.child(
                            group()
                                .flex_shrink_0()
                                .child(self.edit_line("vault-title", "כותרת", cx))
                                .child(self.edit_line("vault-content", "תוכן", cx))
                                .child(
                                    row()
                                        .gap(px(8.))
                                        .child(self.action("save", "שמירה", cx, |s, _| {
                                            s.save_snippet()
                                        }))
                                        .child(self.action("kind", KINDS[l.kind], cx, |s, _| {
                                            s.live.kind = (s.live.kind + 1) % KINDS.len()
                                        }))
                                        .child(self.action(
                                            "lang-kind",
                                            LANG[l.lang],
                                            cx,
                                            |s, _| s.live.lang = (s.live.lang + 1) % LANG.len(),
                                        )),
                                ),
                        )
                    })
                    .child(
                        row()
                            .flex_shrink_0()
                            .gap(px(6.))
                            .child(
                                div().w(px(254.)).min_w_0().child(
                                    self.edit_line("vault-search", "סנן לפי שם או שפה...", cx)
                                        .h(px(32.)),
                                ),
                            )
                            .child(div().flex_1())
                            .children(
                                [
                                    ("template", "תבנית"),
                                    ("code", "קוד"),
                                    ("command", "פקודה"),
                                    ("all", "הכל"),
                                ]
                                .map(|(k, name)| {
                                    let on = l.filter == k || (l.filter.is_empty() && k == "all");
                                    center()
                                        .id(k)
                                        .px(px(13.))
                                        .h(px(32.))
                                        .border_1()
                                        .rounded(px(8.))
                                        .border_color(paint(if on { ACTIVE } else { LINE }))
                                        .bg(if on {
                                            glass(ACTIVE, 0.38)
                                        } else {
                                            glass(FIELD, 0.7)
                                        })
                                        .child(label(name, 12., if on { BLUE } else { MUTED }))
                                        .cursor_pointer()
                                        .hover(|d| d.border_color(paint(BLUE)))
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            s.live.filter = k.into();
                                            cx.notify()
                                        }))
                                }),
                            ),
                    );
                let mut cards = Vec::new();
                for (i, v) in self.state.store.snippets.iter().enumerate() {
                    let kind = match v.kind {
                        SnippetKind::Code => "code",
                        SnippetKind::Template => "template",
                        SnippetKind::Command => "command",
                    };
                    if !matches!(l.filter.as_str(), "" | "all") && l.filter != kind
                        || !format!("{} {} {}", v.title, v.content, v.language)
                            .to_lowercase()
                            .contains(&l.field("vault-search").trim().to_lowercase())
                    {
                        continue;
                    }
                    let id = v.id.clone();
                    cards.push(group().min_w_0().flex_1().child(bold(v.title.clone(),14.,TEXT)).child(mono(format!("{} · {} · {}",kind,v.language,v.author),12.,BLUE)).child(div().id(("snippet-body",i)).w_full().max_h(px(176.)).overflow_y_scroll().font_family("Consolas").text_size(px(13.)).child(v.content.clone())).child(row().gap(px(8.)).child(self.copy(("copy",i),v.content.clone(),cx)).child(self.action(("delete",i),"מחיקה",cx,move|s,_|{s.record(json!({"type":"VAULT_SYNC","action":"delete","snippetId":id,"timestamp":now()}));}))))
                }
                if cards.is_empty() {
                    list = list.child(
                        panel().h(px(214.)).flex_shrink_0().items_center().justify_center().gap(px(9.)).child(icon(ic,30.,BLUE)).child(bold(if self.state.store.snippets.is_empty(){"הכספת עדיין ריקה"}else{"אין קטעים להצגה"},15.,TEXT)).child(label(if self.state.store.snippets.is_empty(){"שמור כאן פקודות טרמינל, תבניות וקטעי קוד חוזרים להעתקה בלחיצה אחת."}else{"אפשר להוסיף קטע או לשנות את החיפוש"},13.,MUTED).whitespace_normal()),
                    );
                }
                let mut cards = cards.into_iter();
                while let Some(card) = cards.next() {
                    let mut line = row()
                        .items_stretch()
                        .flex_shrink_0()
                        .gap(px(14.))
                        .child(card);
                    if wide {
                        line = line.child(cards.next().unwrap_or_else(|| div().flex_1()))
                    }
                    list = list.child(line);
                }
            }
            Page::Timeline => {
                let mut found = false;
                list = list.child(
                    group()
                        .flex_shrink_0()
                        .child(self.snapshot_row(cx))
                        .child(self.edit_line("history", "חיפוש", cx)),
                );
                for (i, v) in self.state.store.snapshots.iter().enumerate() {
                    if !format!("{} {} {}", v.file_name, v.author, v.note)
                        .to_lowercase()
                        .contains(&l.field("history").trim().to_lowercase())
                    {
                        continue;
                    }
                    let id = v.id.clone();
                    found = true;
                    let note = v.note.clone();
                    let date = chrono::DateTime::from_timestamp_millis(v.timestamp)
                        .map(|d| {
                            d.with_timezone(&chrono::Local)
                                .format("%d/%m/%Y %H:%M")
                                .to_string()
                        })
                        .unwrap_or_default();
                    let path = v.file_path.clone();
                    let editing = l.note.as_ref() == Some(&id);
                    let size = match v.size_bytes.unwrap_or_default() {
                        0 => "—".into(),
                        n if n < 1024 => format!("{n} B"),
                        n if n < 1048576 => format!("{:.1} KB", n as f64 / 1024.),
                        n => format!("{:.2} MB", n as f64 / 1048576.),
                    };
                    list = list.child(
                        group()
                            .flex_shrink_0()
                            .child(mono(v.file_name.clone(), 13., TEXT))
                            .child(label(
                                format!("{} · {} · {} · {}", v.author, date, size, v.note),
                                12.,
                                MUTED,
                            ))
                            .when(editing, |g| {
                                g.child(self.edit_line("edit-note", "הערה", cx).max_w(px(448.)))
                            })
                            .child(
                                row()
                                    .gap(px(8.))
                                    .when_some(path, |r, p| {
                                        r.child(self.action(
                                            ("show", i),
                                            "הצג בתיקייה",
                                            cx,
                                            move |_, cx| cx.reveal_path(std::path::Path::new(&p)),
                                        ))
                                    })
                                    .child(self.action(
                                        ("note", i),
                                        if editing {
                                            "שמירה"
                                        } else {
                                            "עריכת הערה"
                                        },
                                        cx,
                                        move |s, _| {
                                            if editing {
                                                let mut items = s.state.store.snapshots.clone();
                                                if let Some(item) =
                                                    items.iter_mut().find(|e| e.id == id)
                                                {
                                                    item.note =
                                                        s.live.field("edit-note").trim().into();
                                                    if let Err(e) = serde_json::to_string(&items)
                                                        .map_err(anyhow::Error::from)
                                                        .and_then(|v| {
                                                            s.state.store.put(TIMELINE, &v)
                                                        })
                                                    {
                                                        s.state.report_error(&e);
                                                        return;
                                                    }
                                                }
                                                s.live.note = None
                                            } else {
                                                s.live.note = Some(id.clone());
                                                s.live.edits.remove("edit-note");
                                                s.live.fields.insert("edit-note", note.clone());
                                                s.live.focus = Some("edit-note")
                                            }
                                        },
                                    )),
                            ),
                    )
                }
                if !found {
                    list = list.child(
                        crate::screens::empty(
                            ic,
                            "אין גרסאות להצגה",
                            "לא נמצאו נקודות שמירה בחיפוש הנוכחי",
                        )
                        .mt(px(60.)),
                    );
                }
            }
            Page::Tools => {
                let tab = l.tool_tab;
                list = list.gap(px(18.)).child(
                    row()
                        .flex_shrink_0()
                        .flex_wrap()
                        .justify_end()
                        .when(crate::locale::english(), |d| d.justify_start())
                        .gap(px(8.))
                        .children(
                            [
                                (2, "ממיר Base64 וחותמות זמן", glyph!("binary")),
                                (1, "מחולל סיסמאות ומפתחות", glyph!("key-round")),
                                (0, "מפרמט ומאמת JSON", glyph!("braces")),
                            ]
                            .map(|(i, name, ic)| {
                                let active = tab == i;
                                let color = if active { BLUE } else { MUTED };
                                center()
                                    .id(("tool-tab", i))
                                    .h(px(36.))
                                    .px(px(16.))
                                    .rounded(px(12.))
                                    .gap(px(8.))
                                    .border_1()
                                    .border_color(paint(if active { BLUE } else { LINE }))
                                    .bg(if active {
                                        glass(BLUE, 0.13)
                                    } else {
                                        glass(FIELD, 0.62)
                                    })
                                    .child(label(name, 12.5, color).font_weight(FontWeight::MEDIUM))
                                    .child(icon(ic, 16., color))
                                    .cursor_pointer()
                                    .hover(|d| d.border_color(paint(BLUE)))
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        s.live.focus = None;
                                        s.live.tool_tab = i;
                                        s.live.length_drag = false;
                                        if i == 1 && s.live.output[1].is_empty() {
                                            s.generate_secret(false)
                                        }
                                        cx.notify()
                                    }))
                            }),
                        ),
                );
                let mut content = col().w_full().flex_shrink_0().min_h(px(386.));
                match tab {
                    0 => {
                        let buttons = row()
                            .w_full()
                            .gap(px(8.))
                            .child(
                                self.copy("copy-json", l.field("tool").into(), cx)
                                    .child(icon(glyph!("copy"), 14., MUTED))
                                    .gap(px(6.))
                                    .border_1()
                                    .border_color(paint(LINE)),
                            )
                            .child(div().flex_1())
                            .children([("Minify", "כווץ"), ("JSON", "סדר תצוגה")].map(
                                |(op, title)| {
                                    let main = op == "JSON";
                                    center()
                                        .id(op)
                                        .cursor_pointer()
                                        .rounded(px(8.))
                                        .px(px(12.))
                                        .h(px(32.))
                                        .bg(paint(if main { BLUE } else { FIELD }))
                                        .hover(|d| d.opacity(0.85))
                                        .child(bold(title, 12., if main { CANVAS } else { TEXT }))
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            s.live.format_json(op);
                                            cx.notify()
                                        }))
                                },
                            ));
                        content = content.child(
                            group()
                                .w_full()
                                .min_h(px(386.))
                                .flex_shrink_0()
                                .child(buttons)
                                .child(
                                    self.edit_line(
                                        "tool",
                                        r#"{"studio": "R&A", "status": "ready"}"#,
                                        cx,
                                    )
                                    .p(px(14.)),
                                )
                                .when(!l.output[0].is_empty(), |d| {
                                    d.child(
                                        label(l.output[0].clone(), 12., RED).whitespace_normal(),
                                    )
                                }),
                        )
                    }
                    1 => {
                        content = content.child(
                            group()
                                .w_full()
                                .min_h(px(386.))
                                .flex_shrink_0()
                                .gap(px(18.))
                                .child(row().gap(px(8.)).children(
                                    [(true, "מפתח הקסדצימלי"), (false, "סיסמה")].map(
                                        |(hex, title)| {
                                            self.action(title, title, cx, move |s, _| {
                                                s.generate_secret(hex)
                                            })
                                            .when(hex == l.hex_mode, |d| d.bg(paint(ACTIVE)))
                                        },
                                    ),
                                ))
                                .child(
                                    row()
                                        .w_full()
                                        .justify_between()
                                        .child(
                                            mono(
                                                l.field("length")
                                                    .parse::<u8>()
                                                    .unwrap_or(24)
                                                    .to_string(),
                                                13.,
                                                BLUE,
                                            )
                                            .px(px(10.))
                                            .py(px(3.))
                                            .bg(glass(BLUE, 0.12))
                                            .rounded(px(7.)),
                                        )
                                        .child(bold("אורך התוצאה", 13., TEXT)),
                                )
                                .child(
                                    row()
                                        .w_full()
                                        .flex_row()
                                        .gap(px(12.))
                                        .child(mono("8", 12., MUTED))
                                        .child(self.range_slider(true, cx))
                                        .child(mono("64", 12., MUTED)),
                                )
                                .child(
                                    row()
                                        .gap(px(8.))
                                        .w_full()
                                        .child(self.copy_sensitive(
                                            "secret-copy",
                                            crate::locale::typed(
                                                crate::locale::Message::CopySecret,
                                            ),
                                            &l.output[1],
                                            cx,
                                        ))
                                        .child(
                                            center()
                                                .id("regenerate")
                                                .cursor_pointer()
                                                .size(px(32.))
                                                .bg(paint(FIELD))
                                                .rounded(px(8.))
                                                .hover(|d| d.bg(paint(BORDER)))
                                                .tooltip(|_, cx| cx.new(|_| RefreshTip).into())
                                                .child(
                                                    icon(glyph!("refresh-cw"), 16., BLUE)
                                                        .with_transformation(
                                                            Transformation::rotate(radians(
                                                                std::f32::consts::TAU
                                                                    * l.spin.map_or(0., |at| {
                                                                        ease_out(
                                                                            at.elapsed()
                                                                                .as_secs_f32()
                                                                                / 0.32,
                                                                        )
                                                                    }),
                                                            )),
                                                        ),
                                                )
                                                .on_click(cx.listener(|s, _, _, cx| {
                                                    s.generate_secret(s.live.hex_mode);
                                                    s.live.spin = Some(std::time::Instant::now());
                                                    cx.notify()
                                                })),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .rounded(px(9.))
                                                .bg(paint(CANVAS))
                                                .p(px(12.))
                                                .child(
                                                    div()
                                                        .id("password-output")
                                                        .overflow_x_scroll()
                                                        .text_left()
                                                        .child(
                                                            mono(l.output[1].clone(), 13., TEXT)
                                                                .text_left(),
                                                        ),
                                                ),
                                        ),
                                ),
                        )
                    }
                    _ => {
                        let en = crate::locale::english();
                        let heading =
                            |he, en_title| bold(if en { en_title } else { he }, 14., TEXT);
                        let base = group()
                            .flex_1()
                            .min_w_0()
                            .child(heading(
                                "קידוד ופענוח Base64",
                                "Base64 encoding and decoding",
                            ))
                            .child(
                                self.edit_line(
                                    "base64",
                                    if en {
                                        "Enter plain text…"
                                    } else {
                                        "הזן טקסט רגיל…"
                                    },
                                    cx,
                                )
                                .h(px(82.)),
                            )
                            .child(
                                row().gap(px(8.)).children(
                                    [
                                        ("Decode", if en { "Decode" } else { "פענח" }),
                                        ("Base64", if en { "Encode" } else { "קודד" }),
                                    ]
                                    .map(|(op, title)| {
                                        self.styled_action(
                                            op,
                                            title,
                                            op == "Base64",
                                            cx,
                                            move |s, _| {
                                                let (from, into) = if op == "Decode" {
                                                    ("base64-result", "base64")
                                                } else {
                                                    ("base64", "base64-result")
                                                };
                                                match tool(op, s.live.field(from), "") {
                                                    Ok(value) => {
                                                        s.live.fields.insert(into, value);
                                                        s.live.edits.remove(into);
                                                    }
                                                    Err(_) => {
                                                        s.state.status = if crate::locale::english()
                                                        {
                                                            "Invalid Base64 input"
                                                        } else {
                                                            "קלט Base64 שגוי"
                                                        }
                                                        .into()
                                                    }
                                                }
                                            },
                                        )
                                    }),
                                ),
                            )
                            .child(self.edit_line("base64-result", "Base64…", cx).h(px(80.)));
                        let raw = l.field("timestamp");
                        let dates = unix_readouts(raw).unwrap_or_else(|_| ["—".into(), "—".into()]);
                        let time = group()
                            .flex_1()
                            .min_w_0()
                            .child(
                                row()
                                    .w_full()
                                    .justify_between()
                                    .child(self.action(
                                        "now",
                                        if en { "Now" } else { "עכשיו" },
                                        cx,
                                        |s, _| {
                                            s.live.edits.remove("timestamp");
                                            s.live
                                                .fields
                                                .insert("timestamp", (now() / 1000).to_string());
                                        },
                                    ))
                                    .child(heading("ממיר חותמות זמן", "Timestamp converter")),
                            )
                            .child(self.edit_line("timestamp", "Unix", cx).bg(paint(CANVAS)))
                            .children(
                                [
                                    if en {
                                        "Local Date/Time"
                                    } else {
                                        "תאריך ושעה מקומיים"
                                    },
                                    "ISO 8601 (UTC)",
                                ]
                                .into_iter()
                                .zip(dates)
                                .map(|(title, date)| {
                                    col()
                                        .w_full()
                                        .p(px(12.))
                                        .gap(px(4.))
                                        .bg(paint(FIELD))
                                        .border_1()
                                        .border_color(paint(LINE))
                                        .rounded(px(12.))
                                        .child(label(title, 11., MUTED).text_right())
                                        .child(mono(date, 13., TEXT).text_left())
                                }),
                            );
                        content = content.child(
                            col()
                                .flex_shrink_0()
                                .gap(px(16.))
                                .when(wide, |r| {
                                    r.flex_row()
                                        .when(crate::locale::english(), |d| d.flex_row_reverse())
                                })
                                .child(time)
                                .child(base),
                        )
                    }
                }
                list = list.child(content.with_animation(
                    ("tool-body", tab),
                    Animation::new(std::time::Duration::from_millis(140)),
                    |d, t| {
                        let a = ease_out(t);
                        d.relative().left(px(5. * (1. - a))).opacity(a)
                    },
                ));
            }
            Page::Diagnostics => return self.diagnostics(cx),
            _ => {}
        }
        col()
            .size_full()
            .p(px(24.))
            .gap(px(20.))
            .child(if matches!(self.page, Page::Vault|Page::Tools) {
row().when(self.page==Page::Vault,|r|r.child(chip(glyph!("plus"),if l.vault_editor{"ביטול"}else{"פריט חדש"},true).h(px(36.)).id("vault-toggle").cursor_pointer().hover(|d|d.bg(paint(HOVER))).on_click(cx.listener(|s,_,_,cx|{s.live.vault_editor = !s.live.vault_editor;s.live.focus=s.live.vault_editor.then_some("vault-title");s.live.edits.remove("vault-title");s.live.edits.remove("vault-content");cx.notify()})))).child(div().flex_1()).child(col().items_end().when(crate::locale::english(),|d|d.items_start()).gap(px(2.)).child(bold(title,18.,TEXT)).child(label(if self.page==Page::Vault{"ספרייה משותפת ומסונכרנת לקטעי קוד חוזרים, פקודות טרמינל ותבניות."}else{"ארגז כלים מקומי ומהיר לעיצוב נתונים, יצירת מפתחות והמרות."},12.5,MUTED)))
} else if self.page == Page::Sync {
                col()
                    .items_end()
                    .when(crate::locale::english(), |d| d.items_start())
                    .gap(px(2.))
                    .child(bold(title, 18., TEXT))
                    .child(label(
                        "סנכרון תיקיות בזמן אמת ישירות מעל רשת Tailscale.",
                        12.5,
                        MUTED,
                    ))
            } else {
                row()
                    .justify_end()
                    .gap(px(8.))
                    .child(bold(title, 18., TEXT))
                    .child(icon(ic, 18., BLUE))
            })
            .child(list)
    }
}

#[cfg(test)]
mod tests {
    use super::{Live, Result, Store, json, merge, tool, unix_readouts};
    #[test]
    fn collaboration_roundtrip() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let mut store = Store::open(tmp.path().into(), None)?;
        let mut board = json!({"type":"BOARD_SYNC","timestamp":0,"action":"upsert","card":{"id":"a","title":"test","kind":"note","body":"","column":"todo","updatedAt":0,"author":"a"}});
        merge(&mut store, &board)?;
        board["card"]["title"] = json!("new");
        merge(&mut store, &board)?;
        assert_eq!(store.cards.len(), 1);
        assert_eq!(store.cards[0].title, "new");
        merge(
            &mut store,
            &json!({"type":"BOARD_SYNC","timestamp":0,"action":"full-sync","cards":[]}),
        )?;
        assert!(store.cards.is_empty());
        let vault = json!({"type":"VAULT_SYNC","timestamp":0,"action":"upsert","snippet":{"id":"b","kind":"command","language":"bash","content":"echo","title":"test","updatedAt":0,"author":"a"}});
        merge(&mut store, &vault)?;
        let mut saved = Store::open(tmp.path().into(), None)?;
        assert_eq!(saved.snippets.len(), 1);
        merge(
            &mut saved,
            &json!({"type":"VAULT_SYNC","action":"delete","snippetId":"b","timestamp":0}),
        )?;
        assert!(saved.snippets.is_empty());
        Ok(())
    }
    #[test]
    fn json_editor_preserves_invalid_input() {
        let mut live = Live::default();
        live.fields.insert("tool", "[".into());
        live.format_json("JSON");
        assert_eq!(live.field("tool"), "[");
        assert!(!live.output[0].is_empty());
        live.fields.insert("tool", "[ 1, 2 ]".into());
        live.format_json("JSON");
        assert!(live.field("tool").contains('\n'));
        assert!(live.output[0].is_empty());
        live.format_json("Minify");
        assert_eq!(live.field("tool"), "[1,2]");
    }
    #[test]
    fn utility_formats() -> Result<()> {
        assert_eq!(tool("Decode", &tool("Base64", "שלום", "")?, "")?, "שלום");
        assert_eq!(tool("Minify", "{ \"a\": 1 }", "")?, r#"{"a":1}"#);
        assert!(tool("JSON", "[", "").is_err());
        assert_eq!(unix_readouts("1700000000")?[1], "2023-11-14T22:13:20.000Z");
        assert_eq!(
            unix_readouts("1700000000123")?[1],
            "2023-11-14T22:13:20.123Z"
        );
        assert!(unix_readouts("NaN").is_err());
        Ok(())
    }
    #[test]
    fn generated_secrets_respect_slider_limits() -> Result<()> {
        for op in ["Password", "Hex"] {
            for n in 8..=64 {
                assert_eq!(tool(op, "", &n.to_string())?.len(), n);
            }
            for n in ["7", "65"] {
                assert!(tool(op, "", n).is_err());
            }
        }
        Ok(())
    }
}
