use crate::{integrity, locale::english, shell::Studio, ui::*};
use gpui::{prelude::*, *};
use sha2::{Digest, Sha256};
use std::{
    io::Read,
    path::Path,
    time::{Duration, Instant},
};
use windows_sys::Win32::System::Threading::*;
#[derive(Clone, Copy, PartialEq, Debug)]
enum Status {
    Ok,
    Review,
    Unknown,
    Failed,
}
const COUNT: usize = 8;
pub struct Scan {
    checks: Vec<Status>,
    since: Instant,
    id: uuid::Uuid,
    repair: Option<bool>,
}
impl Scan {
    pub fn animating(&self) -> bool {
        self.checks.len() < COUNT || self.since.elapsed().as_millis() < 240
    }
    fn progress(&self) -> f32 {
        let n = self.checks.len();
        if n == 0 {
            return 0.;
        }
        (n as f32 - 1. + ease_out(self.since.elapsed().as_secs_f32() / 0.24)) / COUNT as f32
    }
}
fn binary(path: &Path, backup: Option<&Path>) -> Status {
    binary_with_verification(
        path,
        backup,
        integrity::verify(path),
        integrity::authenticode_status(path),
    )
}
fn binary_with_verification(
    path: &Path,
    backup: Option<&Path>,
    verification: anyhow::Result<Option<integrity::VerifiedManifest>>,
    authenticode: integrity::AuthenticodeStatus,
) -> Status {
    let signed_manifest_verified = matches!(&verification, Ok(Some(_)));
    let digest = match verification {
        Ok(Some(manifest)) => match hex::decode(manifest.sha256) {
            Ok(digest) if digest.len() == 32 => digest,
            _ => return Status::Failed,
        },
        Err(_) => return Status::Failed,
        Ok(None) => {
            if authenticode == integrity::AuthenticodeStatus::Valid {
                let mut file = match std::fs::File::open(path) {
                    Ok(file) => file,
                    Err(_) => return Status::Unknown,
                };
                let mut hash = Sha256::new();
                if std::io::copy(&mut file, &mut hash).is_err() {
                    return Status::Unknown;
                }
                hash.finalize().to_vec()
            } else {
                let mut name = path.as_os_str().to_owned();
                name.push(".sha256");
                let Ok(ref_file) = crate::vault::bounded(Path::new(&name), 128) else {
                    return Status::Unknown;
                };
                let mut expected = String::new();
                if ref_file
                    .as_slice()
                    .take(128)
                    .read_to_string(&mut expected)
                    .is_err()
                    || expected.trim().len() != 64
                    || !expected.trim().bytes().all(|c| c.is_ascii_hexdigit())
                {
                    return Status::Unknown;
                }
                let Ok(expected) = hex::decode(expected.trim()) else {
                    return Status::Unknown;
                };
                let Ok(mut file) = std::fs::File::open(path) else {
                    return Status::Unknown;
                };
                let mut hash = Sha256::new();
                if std::io::copy(&mut file, &mut hash).is_err() {
                    return Status::Unknown;
                }
                let digest = hash.finalize();
                if !crate::vault::equal(&expected, &digest) {
                    return Status::Failed;
                }
                digest.to_vec()
            }
        }
    };
    match authenticode {
        integrity::AuthenticodeStatus::Invalid => return Status::Failed,
        integrity::AuthenticodeStatus::Unsigned => {
            if signed_manifest_verified && let Some(dir) = backup {
                let _ = crate::repair::remember(dir, &digest);
            }
            return Status::Review;
        }
        integrity::AuthenticodeStatus::Valid => {}
    }
    if let Some(dir) = backup {
        let _ = crate::repair::remember(dir, &digest);
    }
    Status::Ok
}
fn memory() -> Status {
    let mut dep = [0u32; 2];
    let mut aslr = 0u32;
    // SAFETY: query only our own process. DEP has a flags word and a padded BOOLEAN.
    unsafe {
        let h = GetCurrentProcess();
        if GetProcessMitigationPolicy(h, ProcessDEPPolicy, dep.as_mut_ptr().cast(), 8) == 0
            || GetProcessMitigationPolicy(h, ProcessASLRPolicy, (&mut aslr as *mut u32).cast(), 4)
                == 0
        {
            return Status::Unknown;
        }
    }
    if dep[0] & 1 == 1 && aslr & 1 == 1 {
        Status::Ok
    } else {
        Status::Review
    }
}
fn network(info: &serde_json::Value, peer: Option<&str>) -> Status {
    if info["connected"] != true || info["self"]["online"] != true {
        return Status::Unknown;
    }
    if let Some(ip) = peer
        && !info["peers"].as_array().is_some_and(|list| {
            list.iter()
                .any(|p| p["tailscaleIp"] == ip && p["online"] == true)
        })
    {
        return Status::Review;
    }
    Status::Ok
}
pub(crate) fn repair_tailnet(service: bool) -> bool {
    use std::os::windows::process::CommandExt;
    use windows::Win32::{
        System::Com::CoTaskMemFree,
        UI::Shell::{
            FOLDERID_ProgramFiles, FOLDERID_System, KF_FLAG_DEFAULT, SHGetKnownFolderPath,
        },
    };

    // Resolve system-owned executable paths without a PATH or environment lookup.
    let folder = unsafe {
        let id = if service {
            &FOLDERID_System
        } else {
            &FOLDERID_ProgramFiles
        };
        let Ok(folder) = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) else {
            return false;
        };
        let path = folder.to_string().ok().map(std::path::PathBuf::from);
        CoTaskMemFree(Some(folder.0.cast()));
        path
    };
    let Some(path) = folder.filter(|p| p.is_absolute()) else {
        return false;
    };
    let (exe, args): (_, &[_]) = if service {
        (path.join("sc.exe"), &["start", "Tailscale"])
    } else {
        (path.join(r"Tailscale\tailscale.exe"), &["up"])
    };
    std::process::Command::new(exe)
        .args(args)
        .creation_flags(0x08000000)
        .status()
        .is_ok_and(|s| s.success())
}

fn start_tailscale(service: bool) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_HIDE};

    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let file: Vec<_> = exe.as_os_str().encode_wide().chain([0]).collect();
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let mode = if service {
        "--start-tailscale-service"
    } else {
        "--connect-tailscale"
    };
    // Only this short-lived helper is elevated. No caller input is passed to the command.
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            wide("runas").as_ptr(),
            file.as_ptr(),
            wide(mode).as_ptr(),
            std::ptr::null(),
            SW_HIDE,
        ) as isize
            > 32
    }
}

fn tr(he: &'static str, en: &'static str) -> &'static str {
    if english() { en } else { he }
}
impl Studio {
    pub(crate) fn start_scan(&mut self, cx: &mut Context<Self>) {
        self.scan_with_repair(false, false, cx)
    }
    pub(crate) fn scan_with_repair(
        &mut self,
        repair: bool,
        allow_elevation: bool,
        cx: &mut Context<Self>,
    ) {
        if self.state.locked() || self.scan.as_ref().is_some_and(|s| s.animating()) {
            return;
        }
        let id = uuid::Uuid::new_v4();
        self.scan = Some(Box::new(Scan {
            checks: vec![],
            since: Instant::now(),
            id,
            repair: None,
        }));
        if repair {
            self.clear_preview_cache();
        }
        let mut workspace_key = self.state.store.data_key.clone();
        let mut auth = self.state.auth.as_ref().and_then(|a| a.integrity_check());
        let mut runtime = Some(self.engine.runtime());
        let dir = self.state.store.dir.clone();
        let current_kdf = self
            .state
            .auth
            .as_ref()
            .is_some_and(crate::auth::Auth::modern);
        let secure_peer = !self.live.connected()
            || self.live.peer["fingerprint"]
                .as_str()
                .is_some_and(|s| s.len() == 64);
        let peer = self
            .live
            .connected()
            .then(|| crate::engine::protocol::text(&self.live.peer, "tailscaleIp").to_owned());
        cx.notify();
        cx.spawn(async move |this, cx| {
            if repair {
                let root = dir.clone();
                let ok = cx
                    .background_executor()
                    .spawn(async move {
                        let permissions = crate::repair::local(&root).is_ok();
                        let proof = std::env::current_exe()
                            .is_ok_and(|exe| crate::repair::restore(&root, &exe).is_ok());
                        permissions && proof
                    })
                    .await;
                if !matches!(
                    this.update(cx, |s, cx| {
                        let Some(scan) = s.scan.as_mut().filter(|v| v.id == id) else {
                            return false;
                        };
                        scan.repair = Some(ok);
                        s.live.diag.record("REPAIR", !ok);
                        cx.notify();
                        true
                    }),
                    Ok(true)
                ) {
                    return;
                }
            }
            for i in 0..COUNT {
                let result = match i {
                    0 => {
                        let root = dir.clone();
                        cx.background_executor()
                            .spawn(async move {
                                std::env::current_exe()
                                    .map_or(Status::Unknown, |p| binary(&p, Some(&root)))
                            })
                            .await
                    }
                    1 => {
                        let check = auth.take();
                        cx.background_executor()
                            .spawn(async move {
                                match check {
                                    Some(run) => {
                                        if run().is_ok() {
                                            Status::Ok
                                        } else {
                                            Status::Failed
                                        }
                                    }
                                    _ => Status::Unknown,
                                }
                            })
                            .await
                    }
                    2 => {
                        let Some(handle) = runtime.take() else { return };
                        if let Ok(rt) = handle.await
                            && let Ok(Ok(data)) = rt
                                .spawn(async move {
                                    let mut data = crate::engine::inspect_tailnet(false).await;
                                    if allow_elevation
                                        && data
                                            .as_ref()
                                            .map_or(true, |d| network(d, None) != Status::Ok)
                                    {
                                        let service = data.is_err();
                                        if tokio::task::spawn_blocking(move || {
                                            start_tailscale(service)
                                        })
                                        .await
                                        .unwrap_or(false)
                                        {
                                            for _ in 0..4 {
                                                tokio::time::sleep(Duration::from_millis(650))
                                                    .await;
                                                data = crate::engine::inspect_tailnet(false).await;
                                                if data
                                                    .as_ref()
                                                    .is_ok_and(|d| network(d, None) == Status::Ok)
                                                {
                                                    break;
                                                }
                                            }
                                        }
                                    }
                                    data
                                })
                                .await
                        {
                            if secure_peer {
                                network(&data, peer.as_deref())
                            } else {
                                Status::Failed
                            }
                        } else {
                            Status::Unknown
                        }
                    }
                    3 => memory(),
                    4 => {
                        let path = dir.join("localStorage.json");
                        let key = workspace_key.take();
                        cx.background_executor()
                            .spawn(async move {
                                if crate::vault::read_with(
                                    &path,
                                    crate::vault::WORK,
                                    false,
                                    key.as_ref(),
                                )
                                .is_ok()
                                {
                                    Status::Ok
                                } else {
                                    Status::Failed
                                }
                            })
                            .await
                    }
                    5 => {
                        if current_kdf {
                            Status::Ok
                        } else {
                            Status::Review
                        }
                    }
                    6 => {
                        cx.background_executor()
                            .spawn(async {
                                use crate::feedback::transport;
                                if transport::client().is_err() {
                                    return Status::Failed;
                                }
                                match transport::protected_config() {
                                    Some(true) => Status::Ok,
                                    None => Status::Unknown,
                                    _ => Status::Review,
                                }
                            })
                            .await
                    }
                    _ => {
                        cx.background_executor()
                            .spawn(async {
                                match crate::feedback::transport::binary_check() {
                                    Some(true) => Status::Ok,
                                    Some(false) => Status::Failed,
                                    None => Status::Unknown,
                                }
                            })
                            .await
                    }
                };
                if !matches!(
                    this.update(cx, |s, cx| {
                        let Some(scan) = s.scan.as_mut().filter(|v| v.id == id) else {
                            return false;
                        };
                        scan.checks.push(result);
                        scan.since = Instant::now();
                        if i + 1 == COUNT {
                            s.live
                                .diag
                                .record("SECURITY_SCAN", scan.checks.contains(&Status::Failed));
                        }
                        cx.notify();
                        true
                    }),
                    Ok(true)
                ) {
                    break;
                }
                if i + 1 != COUNT {
                    cx.background_executor()
                        .timer(Duration::from_millis(100))
                        .await;
                }
            }
        })
        .detach()
    }
    pub fn security(&self, cx: &Context<Self>) -> Stateful<Div> {
        let scan = self.scan.as_deref();
        let running = scan.is_some_and(Scan::animating);
        let checks = scan.map_or(&[][..], |s| s.checks.as_slice());
        let fix = scan.and_then(|s| s.repair);
        let verified = !running
            && checks.len() == COUNT
            && checks.iter().all(|c| *c == Status::Ok)
            && fix != Some(false);
        let (title, color) = if running {
            (tr("סריקה בתהליך", "Scanning"), BLUE)
        } else if checks.len() != COUNT {
            (tr("טרם בוצעה סריקה", "Not scanned yet"), MUTED)
        } else if fix != Some(false)
            && checks.first() == Some(&Status::Review)
            && checks.iter().skip(1).all(|c| *c == Status::Ok)
        {
            (crate::locale::message("security.local_unsigned"), AMBER)
        } else if fix != Some(false) && checks.iter().all(|c| *c == Status::Ok) {
            (crate::locale::message("security.verified_signed"), GREEN)
        } else if checks.contains(&Status::Failed) {
            (tr("נמצאה בעיית תקינות", "Integrity check failed"), RED)
        } else {
            (tr("נדרשת בדיקה", "Review needed"), AMBER)
        };
        let align = || {
            col()
                .items_end()
                .when(english(), |s| s.items_start())
                .gap(px(4.))
        };
        let mut list = panel().p(px(14.)).gap(px(5.));
        for (i, (name, detail)) in [
            (
                tr("תקינות היישום", "Application integrity"),
                crate::locale::message("security.integrity_detail"),
            ),
            (
                tr("הצפנת הפרופיל", "Profile encryption"),
                tr(
                    "אימות פרופיל AES-256-GCM ומפתח כספת העטוף באמצעות Argon2id",
                    "Verify the AES-256-GCM profile and its Argon2id-wrapped vault key",
                ),
            ),
            (
                tr("חיבורים פעילים", "Active connections"),
                tr(
                    "זמינות Tailscale והתאמת העמית המחובר לרשימת המכשירים",
                    "Check Tailscale availability and the current peer against the device list",
                ),
            ),
            (
                tr("הגנת זיכרון", "Memory protection"),
                tr(
                    "בדיקת מדיניות DEP ו־ASLR בתהליך הנוכחי",
                    "Check DEP and bottom-up ASLR in the current process",
                ),
            ),
            (
                tr("כספת וסביבת העבודה", "Workspace vault"),
                tr(
                    "אימות תג ההצפנה של קובץ הנתונים המקומי",
                    "Verify the authentication tag of local storage",
                ),
            ),
            (
                tr("גזירת מפתח", "Password derivation"),
                tr(
                    "פרופיל בגרסה 3 עם Argon2id",
                    "Version 3 profile with Argon2id",
                ),
            ),
            (
                tr("משוב מאובטח", "Feedback security"),
                tr(
                    "בדיקת ההגדרה המוצפנת ולקוח HTTPS מקומי ללא שליחה",
                    "Check protected configuration and HTTPS client locally without sending",
                ),
            ),
            (
                tr("בדיקת סוד המשוב", "Feedback secret check"),
                tr(
                    "חיפוש הכתובת המוגדרת בקובץ ההרצה בלבד",
                    "Scan the executable for the configured URL only",
                ),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let (status, c) = match checks.get(i) {
                Some(Status::Ok) => (tr("תקין", "Passed"), GREEN),
                Some(Status::Failed) => (tr("נכשל", "Failed"), RED),
                Some(Status::Review) if i == 0 => {
                    (crate::locale::message("security.local_unsigned"), AMBER)
                }
                Some(Status::Review) => (tr("נדרשת בדיקה", "Review"), AMBER),
                Some(Status::Unknown) => (tr("לא ניתן לאמת", "Unavailable"), AMBER),
                None if running && checks.len() == i => (tr("בודק…", "Checking…"), BLUE),
                _ => (tr("ממתין", "Pending"), MUTED),
            };
            if i > 0 {
                list = list.child(rule())
            }
            list = list.child(
                row()
                    .gap(px(10.))
                    .child(bold(status, 12., c))
                    .child(dot(c, 7.))
                    .child(div().flex_1())
                    .child(
                        align()
                            .child(bold(name, 14., TEXT))
                            .child(label(detail, 12., MUTED)),
                    ),
            )
        }
        let mut steps = Vec::new();
        if !running && checks.len() == COUNT {
            for (i, result) in checks.iter().enumerate() {
                if *result == Status::Ok {
                    continue;
                }
                let advice = match i {
                    0 if *result == Status::Review => {
                        crate::locale::message("security.unsigned_advice")
                    }
                    0 => tr(
                        "סגרו את היישום. אמתו את חבילת ההפצה והתקינו ממנה מחדש את היישום וקובץ האימות.",
                        "Exit the app. Verify the release package and reinstall the app with its checksum.",
                    ),
                    1 | 4 => tr(
                        "אל תמחקו את הנתונים. גבו את התיקייה והיכנסו לחשבון המקורי של Windows לפני שחזור מגיבוי.",
                        "Keep your data. Back up the folder and use the original Windows account before restoring a backup.",
                    ),
                    2 => tr(
                        "פתחו את Tailscale והתחברו לרשת. בדקו הרשאות מול מנהל הרשת והפעילו סריקה חוזרת.",
                        "Open Tailscale and sign in. Check access with your network administrator and rescan.",
                    ),
                    3 => tr(
                        "פתחו את אבטחת Windows ובדקו עם מנהל המערכת את הגנות הזיכרון. הפעילו מחדש וסרקו.",
                        "Check exploit protection in Windows Security with your administrator. Restart and rescan.",
                    ),
                    5 => tr(
                        "נעלו את הסטודיו והיכנסו שוב באמצעות הסיסמה כדי לשדרג את הצפנת הפרופיל.",
                        "Lock the studio and sign in with your password to upgrade profile encryption.",
                    ),
                    6 | 7 if *result == Status::Failed => tr(
                        "עצרו שליחת משוב. פנו למנהל המערכת לבדיקת הגרסה והחלפת פרטי החיבור.",
                        "Stop sending feedback. Ask the administrator to verify the build and rotate credentials.",
                    ),
                    _ => tr(
                        "בקשו ממנהל הצוות להגדיר משוב בחשבון המקומי. פתחו מחדש את היישום וסרקו.",
                        "Ask the team administrator to configure feedback for this account. Reopen and scan again.",
                    ),
                };
                if !steps.contains(&advice) {
                    steps.push(advice)
                }
            }
            if fix == Some(false) && checks[0] == Status::Ok {
                steps.push(tr(
                    "בדקו הרשאות כתיבה בתיקיית הנתונים בחשבון הנוכחי ונסו שוב.",
                    "Check write access to the data folder under this account and retry.",
                ));
            }
        }
        let mut card = align()
            .gap(px(8.))
            .p(px(14.))
            .rounded(px(12.))
            .bg(glass(PANEL, 0.9))
            .border_1()
            .border_color(glass(color, 0.36))
            .flex_shrink_0();
        if let Some(done) = fix {
            card = card.child(bold(
                if done {
                    tr(
                        "הרשאות הקבצים הוחלו ומטמון התצוגה נוקה",
                        "File permissions applied and preview cache cleared",
                    )
                } else {
                    tr(
                        "ניקוי המטמון הושלם. חלק מהתיקונים דורשים בדיקה",
                        "Cache cleared. Some repairs require review",
                    )
                },
                13.,
                if done { GREEN } else { AMBER },
            ));
        }
        if !steps.is_empty() {
            card = card
                .child(bold(tr("פעולות להשלמת הבדיקה", "Next steps"), 14., TEXT))
                .children(steps.iter().enumerate().map(|(i, t)| {
                    row()
                        .gap(px(9.))
                        .child(
                            label(*t, 12., MUTED)
                                .whitespace_normal()
                                .when(!english(), |r| r.text_right()),
                        )
                        .child(
                            center()
                                .size(px(21.))
                                .rounded_full()
                                .bg(glass(AMBER, 0.1))
                                .child(mono((i + 1).to_string(), 11., AMBER)),
                        )
                }));
        }
        col()
            .id("security-scroll")
            .size_full()
            .overflow_y_scroll()
            .p(px(22.))
            .gap(px(14.))
            .child(align().child(bold("מרכז אבטחה", 20., TEXT)))
            .child(
                panel()
                    .p(px(16.))
                    .gap(px(14.))
                    .flex_shrink_0()
                    .child(
                        row()
                            .gap(px(9.))
                            .when(!running && !checks.is_empty() && !verified, |row| {
                                row.child(
                                    chip(
                                        glyph!("shield-check"),
                                        tr("תיקון בעיות אבטחה", "Fix Security Issues"),
                                        true,
                                    )
                                    .id("fix-security")
                                    .when(running, |d| d.opacity(0.55))
                                    .cursor_pointer()
                                    .hover(|d| d.opacity(0.86))
                                    .on_click(
                                        cx.listener(|s, _, _, cx| {
                                            s.scan_with_repair(true, true, cx)
                                        }),
                                    ),
                                )
                            })
                            .child(
                                chip(
                                    glyph!("refresh-cw"),
                                    tr("סריקת מערכת", "Run security scan"),
                                    false,
                                )
                                .id("run-scan")
                                .when(running, |d| d.opacity(0.6))
                                .cursor_pointer()
                                .hover(|d| d.opacity(0.85))
                                .on_click(cx.listener(|s, _, _, cx| s.start_scan(cx))),
                            )
                            .child(div().flex_1())
                            .child(align().child(bold(title, 17., color)).child(label(
                                tr("היישום והפרופיל הפעיל", "App and active profile"),
                                12.,
                                MUTED,
                            )))
                            .child(
                                center()
                                    .size(px(42.))
                                    .bg(glass(color, 0.12))
                                    .rounded(px(13.))
                                    .child(icon(glyph!("shield-check"), 23., color)),
                            ),
                    )
                    .child(
                        div().h(px(4.)).rounded_full().bg(paint(FIELD)).child(
                            div()
                                .rounded_full()
                                .h_full()
                                .w(relative(scan.map_or(0., Scan::progress)))
                                .bg(paint(color)),
                        ),
                    ),
            )
            .when(!running && (fix.is_some() || !steps.is_empty()), |s| {
                s.child(card)
            })
            .when(verified, |d| {
                d.child(
                    panel()
                        .p(px(12.))
                        .border_color(glass(GREEN, 0.35))
                        .child(align().child(label(
                            tr(
                                "המערכת מאובטחת ותקינה — לא זוהו ליקויים הדורשים טיפול.",
                                "System verified and secure — no issues require remediation.",
                            ),
                            13.,
                            GREEN,
                        ))),
                )
            })
            .child(list.flex_shrink_0())
            .child(align().child(label(
                crate::locale::message("security.scan_scope"),
                12.,
                MUTED,
            )))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn unsigned_binary(path: &Path) -> Status {
        binary_with_verification(
            path,
            None,
            integrity::verify(path),
            integrity::AuthenticodeStatus::Unsigned,
        )
    }
    #[core::prelude::v1::test]
    fn digest_detects_changes() -> std::io::Result<()> {
        let d = tempfile::tempdir()?;
        let p = d.path().join("studio.exe");
        std::fs::write(&p, b"original")?;
        assert_eq!(unsigned_binary(&p), Status::Unknown);
        std::fs::write(
            d.path().join("studio.exe.sha256"),
            hex::encode(Sha256::digest(b"original")),
        )?;
        assert_eq!(unsigned_binary(&p), Status::Review);
        std::fs::write(&p, b"changed")?;
        assert_eq!(unsigned_binary(&p), Status::Failed);
        Ok(())
    }
    #[core::prelude::v1::test]
    fn signed_manifest_integrity_is_not_replaced_by_a_new_checksum() -> anyhow::Result<()> {
        use ring::signature::{Ed25519KeyPair, KeyPair};

        let dir = tempfile::tempdir()?;
        let executable = dir.path().join("studio.exe");
        let pair = Ed25519KeyPair::from_seed_unchecked(&[9u8; 32])
            .map_err(|_| anyhow::anyhow!("test key"))?;
        std::fs::write(&executable, b"signed executable")?;
        let digest = Sha256::digest(b"signed executable");
        let manifest = format!(
            r#"{{"format":"ra-studio-integrity-v1","version":"{}","sha256":"{}"}}"#,
            env!("CARGO_PKG_VERSION"),
            hex::encode(digest)
        );
        let signature = pair.sign(manifest.as_bytes());
        std::fs::write(dir.path().join("manifest.json"), manifest)?;
        std::fs::write(
            dir.path().join("manifest.sig"),
            hex::encode(signature.as_ref()),
        )?;
        std::fs::write(dir.path().join("studio.exe.sha256"), hex::encode(digest))?;

        let verification =
            integrity::verify_with_public_key(&executable, pair.public_key().as_ref()).map(Some);
        assert_eq!(
            binary_with_verification(
                &executable,
                None,
                verification,
                integrity::AuthenticodeStatus::Unsigned
            ),
            Status::Review
        );

        std::fs::write(&executable, b"replacement")?;
        std::fs::write(
            dir.path().join("studio.exe.sha256"),
            hex::encode(Sha256::digest(b"replacement")),
        )?;
        let verification =
            integrity::verify_with_public_key(&executable, pair.public_key().as_ref()).map(Some);
        assert_eq!(
            binary_with_verification(
                &executable,
                None,
                verification,
                integrity::AuthenticodeStatus::Unsigned
            ),
            Status::Failed
        );
        Ok(())
    }
    #[core::prelude::v1::test]
    fn offline_or_unlisted_is_never_protected() {
        let v = serde_json::json!({"connected":true,"self":{"online":true},"peers":[]});
        assert_eq!(network(&v, None), Status::Ok);
        assert_eq!(network(&v, Some("100.64.0.1")), Status::Review);
        assert_eq!(network(&serde_json::Value::Null, None), Status::Unknown)
    }
}
