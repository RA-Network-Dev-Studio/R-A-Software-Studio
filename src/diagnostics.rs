//! Only allow-listed event names reach the viewer and export. Payloads stay out.
use crate::{locale::english, shell::Studio, ui::*};
use gpui::{prelude::*, *};
use serde_json::{Value, json};

fn tr(he: &'static str, en: &'static str) -> &'static str {
    if english() { en } else { he }
}
const LEVELS: [(&str, &str, u32); 4] = [
    ("הכל", "All", BLUE),
    ("מידע", "Info", BLUE),
    ("אבטחה", "Security", GREEN),
    ("אזהרות", "Warnings", AMBER),
];
fn level(i: usize) -> &'static str {
    tr(LEVELS[i].0, LEVELS[i].1)
}
pub struct Event {
    at: chrono::DateTime<chrono::Local>,
    name: &'static str,
    he: &'static str,
    en: &'static str,
    level: usize,
}
impl Event {
    fn matches(&self, i: usize, q: &str) -> bool {
        (i == 0 || self.level == i)
            && (q.is_empty()
                || self.he.contains(q)
                || self.en.to_lowercase().contains(q)
                || self.name.to_ascii_lowercase().contains(q)
                || self.at.format("%H:%M:%S").to_string().contains(q))
    }
}
#[derive(Default)]
pub struct Diagnostics {
    events: Vec<Event>,
    filter: usize,
    exporting: bool,
}
impl Diagnostics {
    pub fn record(&mut self, kind: &str, warn: bool) {
        let (name, he, en, id) = match kind {
            "WATCH_STATUS" => (
                "WATCH_STATUS",
                "מצב המעקב אחר תיקייה השתנה",
                "Folder watch updated",
                1,
            ),
            "FILE_SYNC_EVENT" => (
                "FILE_SYNC_EVENT",
                "פעילות סנכרון קבצים",
                "File sync activity",
                1,
            ),
            "PEER_LIST_RESPONSE" => (
                "PEER_LIST_RESPONSE",
                "רשימת המכשירים עודכנה",
                "Devices refreshed",
                1,
            ),
            "PEER_STATUS" => (
                "PEER_STATUS",
                "מצב חיבור העמית השתנה",
                "Peer connection changed",
                1,
            ),
            "PEER_ONLINE_EVENT" => (
                "PEER_ONLINE_EVENT",
                "זמינות מכשיר השתנתה",
                "Device availability changed",
                1,
            ),
            "SNAPSHOT_RESULT" => ("SNAPSHOT_RESULT", "פעולת גיבוי", "Snapshot operation", 1),
            "ENGINE_ERROR" => ("ENGINE_ERROR", "שגיאת מנוע", "Engine error", 3),
            "SYNC_CONFLICT_EVENT" => (
                "SYNC_CONFLICT_EVENT",
                "שינוי מתנגש דורש בדיקה",
                "Sync conflict detected",
                3,
            ),
            "WEBRTC_SIGNAL" => ("WEBRTC_SIGNAL", "איתות שיחה", "Call signaling", 1),
            "CHAT_MESSAGE" => ("CHAT_MESSAGE", "אירוע צ׳אט", "Chat activity", 1),
            "BOARD_SYNC" => ("BOARD_SYNC", "לוח העבודה סונכרן", "Board synchronized", 1),
            "VAULT_SYNC" => (
                "VAULT_SYNC",
                "כספת הקוד סונכרנה",
                "Code vault synchronized",
                2,
            ),
            "SECURITY_SCAN" => (
                "SECURITY_SCAN",
                "סריקת האבטחה הסתיימה",
                "Security scan completed",
                2,
            ),
            "REPAIR" => (
                "REPAIR",
                "בדיקת תיקונים מקומיים הסתיימה",
                "Local repairs checked",
                2,
            ),
            "CACHE" => ("CACHE", "מטמון התצוגה נוקה", "Preview cache cleared", 1),
            "REFRESH" => ("REFRESH", "נשלחה בקשת רענון", "Refresh requested", 1),
            "OPEN" => ("OPEN", "מסך האבחון נפתח", "Diagnostics opened", 1),
            _ => return,
        };
        self.events.insert(
            0,
            Event {
                at: chrono::Local::now(),
                name,
                he,
                en,
                level: if warn { 3 } else { id },
            },
        );
        self.events.truncate(100)
    }
    fn selected<'a>(&'a self, q: &'a str) -> impl Iterator<Item = &'a Event> {
        self.events
            .iter()
            .filter(move |e| e.matches(self.filter, q))
    }
    fn report(&self, health: &Value, q: &str) -> Value {
        let events = self
            .selected(q)
            .map(|e| json!({"time":e.at.to_rfc3339(),"event":e.name,"severity":LEVELS[e.level].1}))
            .collect::<Vec<_>>();
        json!({"version":crate::engine::VERSION,"created":chrono::Local::now().to_rfc3339(),"privateMiB":health["privateMiB"].as_f64(),"tasks":health["goroutines"].as_u64(),"uptimeSeconds":health["uptimeSeconds"].as_u64(),"tailscale":health["tailscaleReady"].as_bool(),"events":events})
    }
}
impl Studio {
    pub(crate) fn clear_preview_cache(&mut self) {
        use zeroize::Zeroize;
        if let Some((mut name, mut data)) = self.live.preview.take() {
            name.zeroize();
            data.zeroize();
        }
        self.live.preview_id = self.live.preview_id.wrapping_add(1);
    }
    fn export_log(&mut self, cx: &mut Context<Self>) {
        if self.live.diag.exporting {
            return;
        }
        self.live.diag.exporting = true;
        let report = self.live.diag.report(
            &self.live.health,
            &self.live.field("log-query").trim().to_lowercase(),
        );
        let task = cx.background_executor().spawn(async move {
            let path = rfd::FileDialog::new()
                .add_filter("JSON", &["json"])
                .set_file_name("velocity-diagnostics.json")
                .save_file()?;
            Some(
                path.extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("json"))
                    && serde_json::to_vec_pretty(&report)
                        .is_ok_and(|data| crate::storage::atomic(&path, &data).is_ok()),
            )
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |s, cx| {
                s.live.diag.exporting = false;
                if let Some(ok) = result
                    && !s.state.locked()
                {
                    s.alert(
                        if ok {
                            tr("הדוח נשמר", "Report saved")
                        } else {
                            tr(
                                "לא ניתן לשמור את הדוח כקובץ JSON",
                                "Could not save the JSON report",
                            )
                        }
                        .into(),
                        cx,
                    )
                }
                cx.notify()
            });
        })
        .detach()
    }
    pub fn diagnostics(&self, cx: &Context<Self>) -> Div {
        let h = &self.live.health;
        let d = &self.live.diag;
        let query = self.live.field("log-query").trim().to_lowercase();
        let count = d.selected(&query).count();
        let up = h["uptimeSeconds"]
            .as_u64()
            .map(|v| format!("{:02}:{:02}:{:02}", v / 3600, (v / 60) % 60, v % 60));
        let ram = h["privateMiB"].as_f64().map(|v| format!("{v:.1} MiB"));
        let tasks = h["goroutines"].as_u64().map(|v| v.to_string());
        let net = h["tailscaleReady"].as_bool();
        let stats = [
            (
                tr("גרסה", "Version"),
                Some(crate::engine::VERSION.to_owned()),
                glyph!("file-code-2"),
                BLUE,
            ),
            (tr("זמן פעילות", "Uptime"), up, glyph!("clock-3"), TEXT),
            (tr("זיכרון פרטי", "Private RAM"), ram, glyph!("cpu"), TEXT),
            (
                tr("משימות פעילות", "Active tasks"),
                tasks,
                glyph!("activity"),
                TEXT,
            ),
            (
                "Tailscale",
                net.map(|on| {
                    if on {
                        tr("מחובר", "Connected")
                    } else {
                        tr("מנותק", "Offline")
                    }
                    .into()
                }),
                glyph!("radio"),
                if net == Some(true) { GREEN } else { AMBER },
            ),
        ];
        let metrics = panel().flex_shrink_0().p(px(12.)).child(row().children(
            stats.into_iter().enumerate().map(|(i, (k, v, ic, c))| {
                col()
                    .flex_1()
                    .min_w_0()
                    .px(px(11.))
                    .gap(px(4.))
                    .items_end()
                    .when(english(), |r| r.items_start())
                    .when(i > 0, |r| {
                        r.border_color(paint(LINE))
                            .when(english(), |r| r.border_r_1())
                            .when(!english(), |r| r.border_l_1())
                    })
                    .child(
                        row()
                            .gap(px(7.))
                            .child(label(k, 12., MUTED))
                            .child(icon(ic, 14., BLUE)),
                    )
                    .child(
                        label(v.unwrap_or_else(|| "—".into()), 14., c)
                            .font_weight(FontWeight::SEMIBOLD),
                    )
            }),
        ));
        let filters = row().gap(px(6.)).children((0..4).rev().map(|i| {
            let active = i == d.filter;
            center()
                .id(("log-level", i))
                .cursor_pointer()
                .h(px(30.))
                .px(px(11.))
                .rounded(px(8.))
                .border_1()
                .border_color(glass(LEVELS[i].2, if active { 0.5 } else { 0. }))
                .bg(if active {
                    glass(LEVELS[i].2, 0.14)
                } else {
                    paint(FIELD)
                })
                .child(label(
                    level(i),
                    12.,
                    if active { LEVELS[i].2 } else { MUTED },
                ))
                .hover(|r| r.bg(paint(BORDER)))
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.live.diag.filter = i;
                    cx.notify()
                }))
        }));
        let toolbar = row()
            .gap(px(7.))
            .child(self.action(
                "export",
                if d.exporting {
                    tr("שומר…", "Saving…")
                } else {
                    tr("ייצוא דוח", "Export")
                },
                cx,
                Self::export_log,
            ))
            .child(self.action("cache", "ניקוי מטמון", cx, |s, cx| {
                s.clear_preview_cache();
                s.live.diag.record("CACHE", false);
                s.live.health = Value::Null;
                s.send(json!({"type":"DIAGNOSTICS","active":true}));
                s.alert("המטמון נוקה".into(), cx)
            }))
            .child(self.action("clear", "ניקוי יומן", cx, |s, _| {
                s.live.diag.events.clear()
            }))
            .child(self.action("refresh", "רענן", cx, |s, _| {
                s.live.diag.record("REFRESH", false);
                s.send(json!({"type":"DIAGNOSTICS","active":true}));
                s.send(json!({"type":"PEER_LIST_REQUEST"}))
            }))
            .child(div().flex_1())
            .child(
                label(count.to_string(), 12., BLUE)
                    .px(px(7.))
                    .rounded(px(6.))
                    .bg(glass(BLUE, 0.12)),
            )
            .child(bold(tr("אירועים אחרונים", "Recent events"), 14., TEXT));
        let lines = col()
            .id(("log-scroll", d.filter))
            .min_h_0()
            .flex_1()
            .overflow_y_scroll()
            .children(d.selected(&query).map(|e| {
                let color = LEVELS[e.level].2;
                row()
                    .px(px(16.))
                    .h(px(46.))
                    .flex_shrink_0()
                    .gap(px(12.))
                    .border_b_1()
                    .border_color(glass(LINE, 0.75))
                    .hover(|r| r.bg(glass(BLUE, 0.045)))
                    .child(mono(e.at.format("%H:%M:%S").to_string(), 12., MUTED))
                    .child(mono(e.name, 11., MUTED).w(px(158.)).truncate())
                    .child(div().flex_1())
                    .child(label(tr(e.he, e.en), 13., TEXT).truncate())
                    .child(
                        center()
                            .w(px(74.))
                            .h(px(23.))
                            .rounded(px(6.))
                            .bg(glass(color, 0.12))
                            .child(label(level(e.level), 11.5, color)),
                    )
            }))
            .when(count == 0, |l| {
                l.child(
                    col()
                        .size_full()
                        .items_center()
                        .justify_center()
                        .gap(px(9.))
                        .child(icon(glyph!("activity"), 26., BLUE))
                        .child(bold(
                            if d.events.is_empty() {
                                tr("אין אירועים ביומן", "No events yet")
                            } else {
                                tr("אין תוצאות מתאימות", "No matching events")
                            },
                            14.,
                            TEXT,
                        ))
                        .child(label(
                            tr(
                                "היומן מציג עד מאה אירועים מההפעלה הנוכחית.",
                                "Up to 100 events from this session are kept.",
                            ),
                            12.,
                            MUTED,
                        )),
                )
            });
        col()
            .size_full()
            .p(px(22.))
            .gap(px(16.))
            .child(
                row()
                    .justify_end()
                    .gap(px(9.))
                    .child(bold("יומן פעילות ואבחון", 18., TEXT))
                    .child(icon(glyph!("activity"), 19., BLUE)),
            )
            .child(metrics)
            .child(
                panel()
                    .flex_1()
                    .min_h_0()
                    .child(
                        col()
                            .p(px(16.))
                            .gap(px(14.))
                            .flex_shrink_0()
                            .child(toolbar)
                            .child(
                                row()
                                    .justify_between()
                                    .gap(px(12.))
                                    .child(div().w(px(258.)).child(self.edit_line(
                                        "log-query",
                                        tr("חיפוש באירועים…", "Search events…"),
                                        cx,
                                    )))
                                    .child(filters),
                            ),
                    )
                    .child(rule())
                    .child(lines)
                    .child(rule())
                    .child(
                        row()
                            .px(px(16.))
                            .h(px(38.))
                            .flex_shrink_0()
                            .gap(px(7.))
                            .justify_end()
                            .child(label(
                                tr(
                                    "הייצוא כולל את הנתונים המוצגים ואירועים מסוננים בלבד.",
                                    "Export includes metrics and matching events only.",
                                ),
                                11.5,
                                MUTED,
                            ))
                            .child(icon(glyph!("shield-check"), 13., BLUE)),
                    ),
            )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[core::prelude::v1::test]
    fn redact_filter_and_bound() {
        let mut d = Diagnostics::default();
        for _ in 0..105 {
            d.record("OPEN", false)
        }
        d.record("SECURITY_SCAN", true);
        d.record("untrusted-secret", true);
        assert_eq!(d.events.len(), 100);
        d.filter = 3;
        let r = d.report(
            &json!({"watchedFolder":"secret","goroutines":"secret"}),
            "סריקת",
        );
        assert_eq!(r["events"].as_array().map(Vec::len), Some(1));
        assert!(!r.to_string().contains("secret"));
        assert_eq!(d.selected("missing").count(), 0);
    }
}
