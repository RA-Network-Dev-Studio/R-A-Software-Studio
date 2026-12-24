use crate::{
    storage::{LANGUAGE, Store, THEME},
    ui::*,
};
use gpui::{SharedString, WindowAppearance};
use std::cell::Cell;

// GPUI renders this single window on its UI thread. Snapshot the current tokens
// once per render, including when Windows changes appearance.
thread_local! {
 static LIGHT:Cell<bool>=const{Cell::new(false)};
 static CONTRAST:Cell<bool>=const{Cell::new(false)};
 static EN:Cell<bool>=const{Cell::new(false)};
}
pub fn configure(s: &Store, appearance: WindowAppearance) {
    CONTRAST.set(s.get(THEME, "dark") == "high-contrast");
    LIGHT.set(match s.get(THEME, "dark") {
        "light" => true,
        "system" => matches!(
            appearance,
            WindowAppearance::Light | WindowAppearance::VibrantLight
        ),
        _ => false,
    });
    EN.set(s.get(LANGUAGE, "he") == "en");
}
pub fn light() -> bool {
    LIGHT.get()
}
pub fn english() -> bool {
    EN.get()
}
macro_rules! catalog {
    ($(($variant:ident, $key:literal, $en:literal, $he:literal),)*) => {
        #[derive(Clone, Copy)]
        pub enum Message { $($variant,)* }
        pub fn typed(key: Message) -> &'static str {
            match key { $(Message::$variant => if english() { $en } else { $he },)* }
        }
        pub fn message(key: &'static str) -> &'static str {
            match key { $($key => typed(Message::$variant),)* _ => key }
        }
        #[cfg(test)]
        const CATALOG: &[(&str, &str, &str)] = &[$(($key,$en,$he),)*];
    };
}
pub(crate) fn feedback_attachment_limits() -> &'static [&'static str] {
    if english() {
        &["10 MiB per file, 25 MiB total"]
    } else {
        &["סה״כ", "25 MiB", "לקובץ ו־", "10 MiB", "עד"]
    }
}

pub(crate) const PRODUCT_NAME: &str = "R&A Studio Velocity";

catalog! {
    (NoticeLiveDetail, "notice.live_detail", "Updates will appear here in real time.", "עדכונים יופיעו כאן בזמן אמת."),
    (VoiceReturn, "voice.return", "Call", "שיחה"),
    (VoiceMute, "voice.mute", "Mute", "השתקה"),
    (VoiceDeafen, "voice.deafen", "Deafen", "השתקת שמע"),
    (VoiceEnd, "voice.end", "End", "סיום"),
    (VoiceUnmute, "voice.unmute", "Unmute", "ביטול השתקה"),
    (VoiceUndeafen, "voice.undeafen", "Restore audio", "הפעל שמע"),
    (VoiceCamera, "voice.camera", "Camera", "מצלמה"),
    (VoiceShare, "voice.share", "Share screen", "שתף מסך"),
    (VoiceUnshare, "voice.unshare", "Stop sharing", "הפסק שיתוף"),
    (VoiceRefresh, "voice.refresh", "Refresh", "רענן"),
    (VoiceNetwork, "voice.network", "Network settings", "הגדרות רשת"),
    (VoiceOffline, "voice.offline", "Tailscale is offline", "אין חיבור ל־Tailscale"),
    (VoiceOfflineInfo, "voice.offline_info", "You can join locally. Audio can be shared when a peer connects.", "אפשר להיכנס לחדר המקומי ולהמתין לחיבור של עמית."),
    (VoiceDevices, "voice.devices", "Connected Tailscale devices", "מכשירים מחוברים ב־Tailscale"),
    (VoiceNoPeers, "voice.no_peers", "No peers are connected", "אין כרגע חברים מחוברים"),
    (VoiceDiscovery, "voice.discovery", "Available network devices will appear here.", "מכשירי רשת פעילים יופיעו כאן אוטומטית."),
    (VoiceDisconnect, "voice.disconnect", "Disconnect", "ניתוק"),
    (VoiceConnect, "voice.connect", "Connect", "חיבור"),
    (VoicePresence, "voice.presence", "In Voice Call", "בשיחה כעת"),
    (VoiceDefaultDevice, "voice.default_device", "System default", "ברירת מחדל"),
    (VoiceWaiting, "voice.waiting", "Waiting for peers to join…", "ממתין לעמיתים להצטרף…"),
    (VoiceConnecting, "voice.connecting", "Connecting…", "מתחבר…"),
    (VoiceMonitorStatus, "voice.monitor_status", "Local monitoring is active. Room audio is paused.", "ניטור מקומי פעיל. שמע החדר מושהה."),
    (VoiceTitle, "voice.title", "Voice & Screen Share", "קול ושיתוף מסך"),
    (VoiceSubtitle, "voice.subtitle", "Live voice and screen sharing with your team.", "שיחת קול ישירה ושיתוף מסך חי מול חברי הצוות."),
    (VoiceJoin, "voice.join", "Join voice room", "כניסה לחדר קולי"),
    (VoiceMic, "voice.mic", "Microphone", "מיקרופון"),
    (VoiceSpeaker, "voice.speaker", "Speakers", "רמקולים"),
    (VoiceTest, "voice.test", "Mic Test", "בדיקת קול"),
    (VoiceTestStop, "voice.test_stop", "Stop Mic Test", "סיום בדיקת קול"),
    (AccountSigninTitle, "accounts.signin_title", "Sign in to R&A Studio Velocity", "התחברות ל־"),
    (AccountSignin, "accounts.signin", "Sign In", "התחבר"),
    (AccountSigninDetail, "accounts.signin_detail", "Enter your password to open the workspace.", "הזן את הסיסמה שלך כדי לפתוח את סביבת העבודה."),
    (AccountCreateTitle, "accounts.create_title", "Create encrypted profile", "יצירת פרופיל מוצפן"),
    (AccountCreate, "accounts.create", "Create New Account", "פתיחת חשבון חדש"),
    (AccountChoosePassword, "accounts.choose_password", "Choose a password with at least 12 characters.", "בחר סיסמה באורך 12 תווים לפחות."),
    (AccountName, "accounts.name", "Username", "שם משתמש"),
    (AccountPassword, "accounts.password", "Password", "סיסמה"),
    (AccountProtected, "accounts.protected", "Protected local profile · Switch profile", "פרופיל מקומי מוגן · החלפת פרופיל"),
    (AccountSwitch, "accounts.switch", "Choose a profile", "בחירת פרופיל"),
    (AccountDefault, "accounts.default", "Default profile", "פרופיל ברירת מחדל"),
    (AccountBack, "accounts.back", "Default profile", "פרופיל ברירת מחדל"),
    (AccountRemember, "accounts.remember", "Stay signed in on this device", "הישאר מחובר במחשב זה"),
    (AccountRememberDetail, "accounts.remember_detail", "Protected by your Windows account", "מוגן באמצעות חשבון Windows שלך"),
    (AccountForget, "accounts.forget", "Forget", "שכח חיבור"),
    (AccountForgotten, "accounts.forgotten", "Saved sign-in cleared", "החיבור השמור נמחק"),
    (AccountRecovery, "accounts.recovery", "Recovery Key", "שחזור עם מפתח"),
    (AccountImport, "accounts.import", "Import Profile", "ייבוא פרופיל"),
    (AccountSaved, "accounts.saved", "Profile saved", "הפרופיל נשמר"),
    (UpdatesAbout, "updates.about", "About R&A Studio Velocity", "אודות R&A Studio Velocity"),
    (UpdatesAboutDesc, "updates.about_description", "Built in Rust and GPUI for low memory and CPU use. Native rendering targets 120 FPS on compatible displays.", "הסטודיו נבנה ב־Rust עם ממשק GPUI חסכוני בזיכרון ובמעבד."),
    (UpdatesFrameTarget, "updates.frame_target", "Target refresh rate on supported displays", "יעד התצוגה במסכים תומכים"),
    (UpdatesArchitecture, "updates.architecture", "Architecture", "ארכיטקטורה"),
    (UpdatesArchitectureDetail, "updates.architecture_detail", "Local workspace · Direct peer connections over Tailscale", "העבודה מתבצעת מקומית. החיבור בין המחשבים עובר דרך Tailscale."),
    (UpdatesWelcome, "updates.welcome", "Open Welcome screen", "פתח מסך פתיחה"),
    (UpdatesCopyright, "updates.copyright", "© 2026 R&A Network Dev Studio. All rights reserved.", "© 2026 R&A Network Dev Studio. כל הזכויות שמורות."),
    (Updates, "updates.title", "Updates", "עדכונים"),
    (UpdatesEarly, "updates.early", "Early Access to Pre-release Builds", "היה הראשון לנסות גרסאות מוקדמות"),
    (UpdatesCheck, "updates.check", "Check for Updates", "בדוק עדכונים כעת"),
    (UpdatesChecking, "updates.checking", "Checking for updates…", "בודק עדכונים…"),
    (UpdatesCurrent, "updates.current", "No newer signed release is available in this channel.", "אין גרסה חתומה חדשה יותר בערוץ זה."),
    (UpdatesError, "updates.error", "The update could not be retrieved or verified.", "לא ניתן היה לאחזר או לאמת את העדכון."),
    (UpdatesOpen, "updates.open", "View update", "הצגת העדכון"),
    (UpdatesAvailable, "updates.available", "An update is available in Settings → About.", "עדכון זמין בהגדרות ← אודות."),
    (UpdatesStable, "updates.stable", "Stable", "יציבה"),
    (UpdatesBeta, "updates.beta", "Beta / Pre-release", "בטא / טרום־הפצה"),
    (UpdatesDownloading, "updates.downloading", "Downloading and verifying…", "מוריד ומאמת…"),
    (UpdatesDownload, "updates.download", "Download update", "הורד עדכון"),
    (UpdatesInstall, "updates.install", "Open verified installer", "פתח את המתקין המאומת"),
    (UpdatesLaunching, "updates.launching", "Opening the installer…", "פותח את המתקין…"),
    (SecurityVerifiedEd, "security.verified_ed", "Passed · Verified Ed25519 manifest (without Authenticode)", "תקין · מניפסט Ed25519 מאומת (ללא Authenticode)"),
    (SecurityLocalRelay, "security.local_relay", "Relay not configured in local build", "ממסר משוב לא הוגדר בבנייה מקומית"),
    (SecurityPassed, "security.passed", "Passed", "תקין"),
    (SecuritySetup, "security.feedback_setup", "Configure the feedback relay and rerun the scan.", "הגדירו את ממסר המשוב והפעילו את הסריקה מחדש."),
    (SecurityFeedback, "security.feedback", "Secure feedback", "משוב מאובטח"),
    (SecurityFeedbackSecret, "security.feedback_secret", "Feedback secret scan", "בדיקת סוד המשוב"),
    (SecurityFeedbackDetail, "security.feedback_detail", "Validate the configured HTTPS relay without submitting a report.", "אימות הגדרות ממסר HTTPS ללא שליחת פנייה."),
    (SecurityFeedbackSecretDetail, "security.feedback_secret_detail", "Scan the executable for plaintext webhook credentials.", "סריקת קובץ ההפעלה לאיתור פרטי גישה גלויים למשוב."),
    (AutoLock, "security.auto_lock", "Lock when inactive", "נעילה בחוסר פעילות"),
    (AutoLockDetail, "security.auto_lock_detail", "The vault always locks when Windows locks.", "הכספת ננעלת תמיד כאשר חלונות ננעלת."),
    (AutoLockOff, "security.auto_lock_off", "Off", "כבוי"),
    (AutoLockFive, "security.auto_lock_five", "5 minutes", "5 דקות"),
    (AutoLockFifteen, "security.auto_lock_fifteen", "15 minutes", "15 דקות"),
    (AutoLockThirty, "security.auto_lock_thirty", "30 minutes", "30 דקות"),
    (CopyFingerprint, "security.copy_fingerprint", "Copy fingerprint", "העתק טביעת מפתח"),
    (CopySecret, "security.copy_secret", "Copy", "העתקה"),
    (SecretCopied, "security.secret_copied", "Copied", "הועתק"),
    (AppearanceContrast, "appearance.contrast", "High contrast", "ניגודיות גבוהה"),
    (SyncReceiveOnly, "sync.receive_only", "Receive only", "קבלה בלבד"),
    (SyncReceiveOnlyActive, "sync.receive_only_active", "Receive-only mode is active", "מצב קבלה בלבד פעיל"),
    (SyncTwoWayActive, "sync.two_way_active", "Two-way sync is active", "הסנכרון הדו־כיווני פעיל"),
    (SyncApprovalNotice, "sync.approval_notice", "Changes from peers wait for your approval", "שינויים מעמיתים ממתינים לאישורך"),
    (SyncPendingApprovals, "sync.pending_approvals", "Incoming changes awaiting approval", "שינויים נכנסים ממתינים לאישור"),
    (SyncApprove, "sync.approve", "Approve", "אישור"),
    (SyncReject, "sync.reject", "Reject", "דחייה"),
    (SyncKeepLocal, "sync.keep_local", "Keep local", "השאר מקומי"),
    (SyncAcceptRemote, "sync.accept_remote", "Accept remote", "קבל מרוחק"),
    (SyncCompare, "sync.compare", "Compare", "פתח השוואה"),
    (SyncCompareTitle, "sync.compare_title", "Conflict comparison", "השוואת קבצים"),
    (SyncCompareLocal, "sync.compare_local", "Local version", "הגרסה המקומית"),
    (SyncCompareRemote, "sync.compare_remote", "Remote version", "הגרסה המרוחקת"),
    (SyncCloseCompare, "sync.close_compare", "Close comparison", "סגור השוואה"),
    (SyncCompareTextOnly, "sync.compare_text_only", "Comparison is available for text files only.", "השוואה זמינה לקובצי טקסט בלבד."),
    (SyncConflictInvalid, "sync.conflict_invalid", "The conflict details are invalid.", "פרטי ההתנגשות אינם תקינים."),
    (SyncConflictChanged, "sync.conflict_changed", "A file changed during conflict resolution; review it and try again.", "קובץ השתנה במהלך פתרון ההתנגשות; בדקו אותו ונסו שוב."),
    (SyncConflictUnavailable, "sync.conflict_unavailable", "The preserved remote copy is unavailable.", "העותק המרוחק שנשמר אינו זמין."),
    (SyncConflictCopyFailed, "sync.conflict_copy_failed", "Could not create a unique conflict copy.", "לא ניתן ליצור עותק התנגשות ייחודי."),
    (SyncConflictReceiveOnly, "sync.conflict_receive_only", "Receive-only mode cannot publish a local conflict resolution.", "במצב קבלה בלבד אי אפשר להפיץ פתרון מקומי להתנגשות."),
    (SyncSkippedFiles, "sync.skipped_files", "Skipped files", "קבצים שדולגו"),
    (SyncSkippedIgnore, "sync.skipped_ignore", "Ignored by a workspace rule", "הוחרג לפי כלל בתיקייה"),
    (SyncSkippedSize, "sync.skipped_size", "Larger than 15 MB", "גדול מ־15 MB"),
    (SyncIgnoreInvalid, "sync.ignore_invalid", "Could not read the workspace ignore rules.", "לא ניתן לקרוא את כללי ההתעלמות בתיקייה."),
    (SyncUpdate, "sync.update", "Update", "עדכון"),
    (SyncRemove, "sync.remove", "Remove", "מחיקה"),
    (SyncCreateDirectory, "sync.create_directory", "Create directory", "יצירת תיקייה"),
    (SyncRemoveDirectory, "sync.remove_directory", "Remove directory", "מחיקת תיקייה"),
    (PairNewDevice, "pair.new_device", "New unpinned device", "מכשיר חדש שטרם אומת"),
    (PairCompareCodes, "pair.compare_codes", "Compare this six-digit code on both devices before approving.", "השוו את הקוד בן שש הספרות בשני המכשירים לפני האישור."),
    (PairFingerprint, "pair.fingerprint", "Peer public-key fingerprint (SHA-256)", "טביעת מפתח ציבורי של העמית (SHA-256)"),
    (PairApprove, "pair.approve", "Approve device", "אישור מכשיר"),
    (PairReject, "pair.reject", "Reject", "דחייה"),
    (PeerKeyChanged, "peer.key_changed", "Device key changed — possible MITM impersonation; connection blocked.", "מפתח המכשיר השתנה — חשד להתחזות (MITM); החיבור נחסם."),
    (PeerTrustChanged, "peer.trust_changed", "Peer trust changed during pairing; connection cancelled.", "מפתח האמון השתנה במהלך האימות; החיבור בוטל."),
    (PeerPairingDeclined, "peer.pairing_declined", "Peer pairing was declined or expired; reconnect manually to try again.", "בקשת הצימוד נדחתה או פג תוקפה; יש לנסות להתחבר מחדש ידנית."),
    (DevicePinnedOn, "device.pinned_on", "Pinned on", "תאריך הצמדה"),
    (DeviceDateUnknown, "device.date_unknown", "date unavailable", "התאריך אינו ידוע"),
    (DeviceUnpinned, "device.unpinned", "Not yet trusted", "טרם אומת"),
    (DeviceForget, "device.forget", "Forget device", "שכח מכשיר"),
    (DeviceForgetTitle, "device.forget_title", "Forget this device?", "לשכוח את המכשיר הזה?"),
    (DeviceForgetConfirm, "device.forget_confirm", "This removes its trust pin:", "פעולה זו תסיר את מפתח האמון של:"),
    (DeviceCancel, "device.cancel", "Cancel", "ביטול"),
    (DeviceForgotten, "device.forgotten", "Device trust pin removed.", "מפתח האמון של המכשיר הוסר."),
    (DeviceIdentityUnavailable, "device.identity_unavailable", "Peer identity is unavailable.", "זהות המכשיר אינה זמינה."),
    (DeviceNotPinned, "device.not_pinned", "This device has no trust pin.", "למכשיר זה אין מפתח אמון שמור."),
    (DeviceConnect, "device.connect", "Connect", "חיבור"),
    (SecurityLocalUnsigned, "security.local_unsigned", "Local Verification (Unsigned)", "אימות מקומי (ללא חתימת Authenticode)"),
    (SecurityVerifiedSigned, "security.verified_signed", "Verified & Signed", "מאומת וחתום"),
    (SecurityIntegrityDetail, "security.integrity_detail", "Verify the signed Ed25519 manifest and the Authenticode publisher signature", "אימות מניפסט Ed25519 חתום וחתימת המפיץ של Authenticode"),
    (SecurityUnsignedAdvice, "security.unsigned_advice", "This build has local integrity data but no trusted publisher signature. Install a signed release for publisher verification.", "לבנייה זו יש נתוני תקינות מקומיים אך אין חתימת מפיץ מהימנה. התקינו גרסה חתומה לאימות המפיץ."),
    (SecurityScanScope, "security.scan_scope", "Local checks only. Runtime memory contents are outside scope.", "בדיקות מקומיות בלבד. תוכן הזיכרון בזמן ריצה אינו נבדק."),
    (SecurityCryptoKat, "security.crypto_kat", "Cryptographic self-tests", "בדיקות עצמיות קריפטוגרפיות"),
    (SecurityCryptoKatDetail, "security.crypto_kat_detail", "Run AES-256-GCM, Argon2id, Ed25519, and Noise XX known-answer tests", "הרצת בדיקות Known-Answer עבור AES-256-GCM, Argon2id, Ed25519 ו־Noise XX"),
    (RecoveryRestoreTitle, "recovery.restore_title", "Restore with a recovery key", "שחזור באמצעות מפתח שחזור"),
    (RecoveryRestoreDetail, "recovery.restore_detail", "Enter your recovery key and choose a new password for this profile.", "הזינו מפתח שחזור ובחרו סיסמה חדשה לפרופיל."),
    (RecoveryKeyLabel, "recovery.key_label", "Recovery key", "מפתח שחזור"),
    (RecoveryNewPassword, "recovery.new_password", "New profile password", "סיסמה חדשה לפרופיל"),
    (RecoveryConfirmPassword, "recovery.confirm_password", "Confirm new password", "אימות סיסמה חדשה"),
    (RecoveryOpen, "recovery.open", "Restore with recovery key", "שחזור באמצעות מפתח שחזור"),
    (RecoveryRestore, "recovery.restore", "Restore profile", "שחזור פרופיל"),
    (RecoveryCancel, "recovery.cancel", "Cancel", "ביטול"),
    (RecoveryPasswordMismatch, "recovery.password_mismatch", "The new passwords do not match.", "הסיסמאות החדשות אינן תואמות."),
    (RecoveryTitle, "recovery.title", "Portable recovery key", "מפתח שחזור נייד"),
    (RecoveryDetail, "recovery.detail", "Create a one-time 256-bit key for restoring this profile on another computer.", "צרו מפתח חד־פעמי בן 256 סיביות לשחזור הפרופיל במחשב אחר."),
    (RecoveryCreate, "recovery.create", "Create and show recovery key", "יצירה והצגת מפתח שחזור"),
    (RecoveryCopy, "recovery.copy", "Copy key", "העתקת מפתח"),
    (RecoveryCopied, "recovery.copied", "Recovery key copied; store it somewhere safe.", "מפתח השחזור הועתק; שמרו אותו במקום בטוח."),
    (RecoveryDismiss, "recovery.dismiss", "Hide key", "הסתרת המפתח"),
    (RecoveryWarning, "recovery.warning", "This key is shown once. Anyone holding it can restore this profile.", "המפתח יוצג פעם אחת. כל מי שמחזיק בו יכול לשחזר את הפרופיל."),
    (SnapshotRetention, "snapshot.retention", "Snapshot retention", "שמירת תמונות מצב"),
    (SnapshotCount, "snapshot.count", "Maximum snapshots", "מספר תמונות מצב מרבי"),
    (SnapshotSize, "snapshot.size", "Maximum total size", "נפח כולל מרבי"),
    (ErrorFailed, "error.failed", "The operation could not be completed.", "לא ניתן להשלים את הפעולה."),
    (ErrorDetails, "error.details", "Technical details", "פרטים טכניים"),
    (ErrorCopy, "error.copy", "Copy diagnostics", "העתק אבחון"),
}

pub fn isolate(value: impl AsRef<str>) -> String {
    format!("\u{2068}{}\u{2069}", value.as_ref())
}

#[derive(Debug)]
pub struct RetryLogin(pub u64);
impl std::fmt::Display for RetryLogin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Login temporarily limited for {} s", self.0)
    }
}
impl std::error::Error for RetryLogin {}
pub fn retry_login(seconds: u64) -> String {
    if english() {
        let unit = if seconds == 1 { "second" } else { "seconds" };
        format!("Try again in {seconds} {unit}.")
    } else if seconds == 1 {
        "נסו שוב בעוד שנייה.".into()
    } else {
        format!("נסו שוב בעוד {} שניות.", isolate(seconds.to_string()))
    }
}
#[cfg(test)]
#[test]
fn bilingual_catalog_is_complete_and_isolates_inline_values() {
    let mut keys = std::collections::HashSet::new();
    for (key, en, he) in CATALOG {
        assert!(keys.insert(key) && !en.is_empty() && !he.is_empty());
        assert!(
            he.chars().any(|c| ('\u{0590}'..='\u{05ff}').contains(&c)),
            "{key}"
        );
    }
    assert_eq!(isolate("100.64.0.1"), "\u{2068}100.64.0.1\u{2069}");
    assert!(retry_login(3).contains(&isolate("3")));
}

fn contrast_color(token: u32) -> u32 {
    match token {
        CANVAS | PANEL | FIELD => 0x000000,
        BORDER | LINE => 0x8b9aad,
        TEXT | MUTED | SUBTLE => 0xffffff,
        BLUE | ACTIVE | HOVER => 0x58a6ff,
        _ => token,
    }
}
pub fn color(token: u32) -> u32 {
    if CONTRAST.get() {
        return contrast_color(token);
    }
    if !LIGHT.get() {
        return token;
    }
    match token {
        CANVAS => 0xf3f7fc,
        PANEL | 0x13161b | 0x090b0e | 0x0b111a => 0xffffff,
        FIELD | 0x15181c => 0xedf2fa,
        BORDER | LINE | 0x34383e => 0xcddaeb,
        TEXT => 0x0b1628,
        MUTED => 0x455772,
        SUBTLE => 0x667995,
        BLUE => 0x0284c7,
        HOVER => 0x0369a1,
        ACTIVE => 0xaec3de,
        0x203044 | 0x1d2937 => 0xe0eaf7,
        0x573d16 | 0x463111 => 0xfff4d6,
        _ => token,
    }
}
pub fn localized(s: SharedString) -> SharedString {
    let s = if english() {
        let translated = translate(&s);
        if translated != s.as_ref() {
            return translated.to_owned().into();
        }
        s
    } else {
        match s.as_ref() {
            "Removes the active profile and saves its encrypted workspace in an archive." => {
                "הפרופיל הפעיל יוסר וסביבת העבודה המוצפנת תישמר בארכיון.".into()
            }
            "Delete and archive profile" => "מחק והעבר לארכיון".into(),
            _ => s,
        }
    };
    if s.chars()
        .next()
        .is_some_and(|c| ('\u{0590}'..='\u{05ff}').contains(&c))
    {
        return format!("\u{202b}{s}\u{202c}").into();
    }
    s
}
pub fn translate(s: &str) -> &str {
    if !english() {
        return s;
    }
    match s {
        "מרכז אבטחה" => "Security Center",
        "עוצמת התראות" => "Notification volume",
        "השמעת צליל" => "Preview sound",
        "הכל" => "All",
        "תבנית" => "Template",
        "פקודה" => "Command",
        "פריט חדש" => "New Item",
        "סנן לפי שם או שפה..." => "Filter by name or language...",
        "הכספת עדיין ריקה" => "Your vault is empty",
        "שמור כאן פקודות טרמינל, תבניות וקטעי קוד חוזרים להעתקה בלחיצה אחת." => {
            "Save commands, templates and code snippets here for one-click copying."
        }
        "ספרייה משותפת ומסונכרנת לקטעי קוד חוזרים, פקודות טרמינל ותבניות." => {
            "A shared library of reusable snippets, terminal commands and templates."
        }
        "ארגז כלים מקומי ומהיר לעיצוב נתונים, יצירת מפתחות והמרות." => {
            "Local tools for formatting data, generating keys and conversions."
        }
        "ממיר Base64 וחותמות זמן" => "Base64 & timestamps",
        "מחולל סיסמאות ומפתחות" => "Password & key generator",
        "מפרמט ומאמת JSON" => "JSON formatter & validator",
        "סדר תצוגה" => "Format",
        "כווץ" => "Minify",
        "פענוח" => "Decode",
        "קידוד" => "Encode",
        "אורך התוצאה" => "Length",
        "מפתח הקסדצימלי" => "Hex key",
        "צור מחדש" => "Regenerate",
        "עכשיו" => "Now",
        "טקסט להמרה" => "Text to convert",
        "חותמת זמן Unix" => "Unix timestamp",
        "כתוב הודעה או הדבק קוד..." => "Message or paste code...",
        "עדיין אין הודעות" => "No messages yet",
        "שמור תמונת מצב" => "Save Snapshot",
        "החלף באנר" => "Change banner",
        "החלף תמונה" => "Change picture",
        "הסר" => "Remove",
        "מוצפן ומאובטח מקומית במכשיר זה" => {
            "Encrypted locally on this device"
        }
        "שמור שם" => "Save name",
        "שינוי סיסמה מאובטח" => "Change password securely",
        "יש לאמת את הסיסמה הנוכחית לפני הצפנה מחדש של הפרופיל." => {
            "Verify your current password before re-encrypting the profile."
        }
        "עדכן סיסמה" => "Update password",
        "ייצוא פרופיל מוצפן" => "Export encrypted profile",
        "התנתק ונעל" => "Sign out & lock",
        "אזור סכנה" => "Danger zone",
        "מחיקה לצמיתות של הפרופיל המקומי המוצפן וכל נתוני ההתחברות ממחשב זה." => {
            "Permanently delete the encrypted profile and sign-in data on this computer."
        }
        "מחק פרופיל לצמיתות" => "Delete profile permanently",
        "הזן את הסיסמה הנוכחית לאישור המחיקה" => {
            "Enter current password to confirm deletion"
        }
        "אודות R&A Studio Velocity" => "About R&A Studio Velocity",
        "סביבת עבודה מקומית לצוותי פיתוח, עם לוח משימות, כלי פיתוח, שיחות וסנכרון קבצים בזמן אמת." => {
            "A local workspace for development teams with a task board, development tools, calls and real-time file sync."
        }
        "ארכיטקטורה" => "Architecture",
        "חיבור ישיר P2P מעל Tailscale · עבודה מקומית" => {
            "Direct P2P over Tailscale · Local First"
        }
        "גרסה" => "Version",

        "פריטים" => "items",
        "שפת ממשק" => "Interface language",
        "מחליף שפה וכיוון ממשק בכל התוכנה ובתפריט המגש." => {
            "Change the language and layout direction in Studio and the tray."
        }
        "ערכת נושא" => "Theme",
        "התאמה אוטומטית למצב כהה/בהיר של Windows או נעל לפי בחירתך." => {
            "Follow Windows appearance or select a fixed theme."
        }
        "חלונית שיחה צפה" => "Floating call controls",
        "הצגת חלונית שיחה גם במעבר בין מסכים." => {
            "Keep call controls visible while navigating."
        }
        "פתח מסך פתיחה" => "Show welcome screen",
        "סיסמה" => "Password",
        "סיסמה חדשה" => "New password",
        "אימות סיסמה" => "Confirm password",
        "סיסמה נוכחית" => "Current password",
        "שם משתמש" => "Username",
        "התחבר" => "Sign in",
        "התחברות ל־R&A Studio Velocity" => "Sign in to R&A Studio Velocity",
        "הזן את הסיסמה שלך כדי לפתוח את סביבת העבודה." => {
            "Enter your password to unlock your workspace."
        }
        "יצירת פרופיל" => "Create profile",
        "צור פרופיל" => "Create profile",
        "השאר מחובר במכשיר זה" => "Keep me signed in",
        "פרופיל מקומי מוגן" => "Protected local profile",
        "מוגן באמצעות מנהל האישורים של מערכת ההפעלה" => {
            "Protected by Windows"
        }
        "ייצוא פרופיל" => "Export profile",
        "ייבוא פרופיל מוצפן" => "Import encrypted profile",
        "שינוי סיסמה" => "Change password",
        "מחיקת פרופיל" => "Delete profile",
        "נעל את הסטודיו" => "Lock Studio",
        "שמירה" => "Save",
        "ביטול" => "Cancel",
        "אישור מחיקה" => "Confirm deletion",
        "תמונת פרופיל" => "Avatar",
        "תמונת רקע" => "Banner",
        "הסרת תמונה" => "Clear avatar",
        "הסרת רקע" => "Clear banner",
        "הגדרות" => "Settings",
        "התראות" => "Notifications",
        "פרופיל ואבטחה" => "Profile & security",
        "רשת ו־Tailscale" => "Network & Tailscale",
        "ביצועים" => "Performance",
        "אודות" => "About",
        "ס ט ו ד י ו" => "STUDIO",
        "מ ע ר כ ת" => "SYSTEM",
        "מזער סרגל ניווט" => "Collapse sidebar",
        "אין חיבור פעיל" => "No active connection",
        "מנותק" => "Offline",
        "חפש קבצים, משימות, הגדרות ופעולות..." => {
            "Search files, tasks, settings…"
        }
        "צ׳אט מהיר" => "Quick chat",
        "עבור לאנגלית" => "English",
        "צבע הדגשה" => "Accent color",
        "מיקום" => "Position",
        "צליל" => "Sound",
        "שמירה על משאבים" => "Low resource mode",
        "מרווח סריקה" => "Polling interval",
        "התראת בדיקה" => "Test notification",
        "כהה" => "Dark",
        "בהיר" => "Light",
        "מערכת" => "System",
        "כללי ושפה" => "General & language",
        "מרחב עבודה מקומי, מהיר ומאובטח לצוותי פיתוח" => {
            "A fast, secure workspace for your team"
        }
        "חיבור ישיר בין מכשירים · ללא תלות בענן" => {
            "Direct device connection · No cloud required"
        }
        "מגש המערכת" => "System tray",
        "תצוגת התקנה" => "Installer preview",
        "נעול" => "Locked",
        "Tailscale מחובר" => "Tailscale connected",
        "Tailscale מנותק" => "Tailscale offline",
        "יוצר גרסה…" => "Creating snapshot…",
        "הפעל מיקרופון" => "Unmute",
        "מתחבר…" => "Connecting…",
        "יצירת גרסה" => "Create snapshot",
        "שפה" => "Language",
        "נעילה" => "Lock",
        "ההודעה ארוכה מדי" => "Message is too long",
        "נדרשים כותרת ותוכן" => "Title and content are required",
        "העתקה" => "Copy",
        "הועתק" => "Copied",
        "ניתוק" => "Disconnect",
        "חיבור" => "Connect",
        "ללא חיבור · הודעות נשארות כאן" => "Offline · Messages stay here",
        "קטע קוד אופציונלי" => "Optional code snippet",
        "שליחה" => "Send",
        "הערה לגרסה" => "Snapshot note",
        "הפסק סנכרון" => "Stop sync",
        "שינויים ומחיקות בתיקייה יסונכרנו עם המכשיר המחובר." => {
            "Changes and deletions sync to the connected device."
        }
        "סגור" => "Close",
        "תצוגה" => "Preview",
        "התנגשות · העותק המקומי נשמר" => "Conflict · Local copy preserved",
        "תוכן" => "Content",
        "מחיקה" => "Delete",
        "הערה" => "Note",
        "הצג בתיקייה" => "Show in folder",
        "עריכת הערה" => "Edit note",
        "שירות האבחון אינו זמין" => "Diagnostics unavailable",
        "ניקוי יומן" => "Clear log",
        "ניקוי מטמון" => "Clear cache",
        "שלום" => "Hello",
        "מיקרופון" => "Microphone",
        "רמקולים" => "Speakers",
        "מסך" => "Screen",
        "הפעל שמע" => "Enable audio",
        "מצלמה" => "Camera",
        "ברירת מחדל" => "Default",
        "כבה מצלמה" => "Stop camera",
        "הפסק שיתוף" => "Stop sharing",
        "המטמון נוקה" => "Cache cleared",
        "השתקה" => "Mute",
        "סיום" => "End",
        "מרחב עבודה מקומי, מהיר ומאובטח לשיתוף פעולה בין צוותי פיתוח." => {
            "A fast, secure local workspace for software teams."
        }
        "מגש המערכת אינו זמין. סגירת החלון תסיים את התוכנית." => {
            "Tray unavailable. Closing this window will quit Studio."
        }
        "גרור את הכרטיס לעמודת בתהליך" => "Drag the card to In progress",
        "פתח את החיפוש המהיר באמצעות Ctrl+K" => {
            "Open quick search with Ctrl+K"
        }
        "דלג" => "Skip",
        "כרטיס גדול מדי" => "Card too large",
        "נדרשת כותרת" => "Title required",
        "הכרטיס כבר לא קיים" => "Card no longer exists",
        "לביצוע" => "To do",
        "בתהליך" => "In progress",
        "הושלם" => "Done",
        "עריכה" => "Edit",
        "מכשיר זמין" => "Device online",
        "גרסה נשמרה" => "Snapshot saved",
        "אין זמן המתנה" => "No delay",
        "בחר מסך או חלון לשיתוף" => "Choose Screen or Window",
        "טוען מסכים וחלונות פתוחים..." => {
            "Scanning open windows and displays..."
        }
        "לא נמצאו מסכים זמינים לשיתוף." => {
            "No screens or windows available."
        }
        "כותרת משימה או פתק..." => "Task or note title...",
        "כתוב הערה קצרה..." => "Write a short note...",
        "הדבק קטע קוד..." => "Paste code snippet...",
        "הוסף כרטיס" => "Add Card",
        "גרור כרטיסים לכאן" => "Drop cards here",
        "סנכרון תיקיות בזמן אמת ישירות מעל רשת Tailscale." => {
            "Real-time folder synchronization directly over Tailscale."
        }
        "תיקייה מסונכרנת" => "Synced Folder",
        "שמור Snapshot" => "Save Snapshot",
        "פעילות אחרונה" => "Recent Activity",
        "ממתין לשינויים בקבצים..." => "Waiting for file changes...",
        "מיקום התראות על שולחן העבודה" => "Desktop Overlay Position",
        "בחר באיזו פינה במסך של Windows יופיעו ההתראות הצפות מעל כל חלון." => {
            "Choose which corner of your Windows screen floating alerts appear in."
        }
        "צליל התראה" => "Notification Sound",
        "בחר צליל התראה והשמע אותו מיד לתצוגה מקדימה." => {
            "Pick an alert sound preset and preview it instantly."
        }
        "צבע הדגשה להתראות" => "Alert Accent Color",
        "קובע את צבע המסגרת והזוהר של חלונית ההתראה החיצונית." => {
            "Sets the highlight bar and glow of external desktop alerts."
        }
        "ציאן טקטי" => "Tactical Cyan",
        "כחול חשמלי" => "Electric Blue",
        "ירוק אמרלד" => "Emerald",
        "כתום ענבר" => "Amber",
        "שלח התראת ניסיון" => "Send Test Notification",
        "התראת שולחן עבודה חיה" => "Live Desktop Alert",
        "נראה חד, אה? ככה בדיוק תקבל עדכונים בזמן אמת מעל Windows." => {
            "Clean & snappy, right? This is how live alerts look over Windows."
        }
        "תור המדיה מלא" => "Media queue full",
        "מחובר" => "Connected",
        "החיבור נקטע, מנסה להתחבר מחדש" => "Connection lost. Reconnecting…",
        "חיבור המדיה נכשל" => "Media connection failed",
        "שירות המדיה אינו זמין" => "Media unavailable",
        "יש להתחבר למכשיר כדי להתחיל שיחה" => {
            "Connect to a device to start a call"
        }
        _ => source_text(s),
    }
}
fn source_text(s: &str) -> &str {
    match s {
        "לוח עבודה" => "Workspace Board",
        "סנכרון קוד חי" => "Live Code Sync",
        "קול ושיתוף מסך" => "Voice & Screen",
        "כספת קוד ופקודות" => "Code & Command Vault",
        "ציר זמן וגרסאות" => "Snapshots & Timeline",
        "כלים מהירים למפתחים" => "Dev Utilities",
        "יומן פעילות ואבחון" => "Activity & Diagnostics",
        "כרטיס חדש" => "New Card",
        "קוד" => "Code",
        "פתק" => "Note",
        "לוח העבודה שלך נקי" => "Your workspace is clean",
        "צור את המשימה, הפתק או קטע הקוד הראשון שלך כדי להתחיל לעבוד." => {
            "Create your first task, note, or code snippet to get started."
        }
        "התחל שיחת קול" => "Start Voice Call",
        "שיחת קול ישירה ושיתוף מסך חי מול חברי הצוות." => {
            "Direct peer-to-peer voice calls and live screen sharing."
        }
        "הגדרות רשת" => "Network Settings",
        "רענן" => "Refresh",
        "אין כרגע חברים מחוברים" => "No online devices right now",
        "שתף מסך" => "Share Screen",
        "השתקה מלאה" => "Deafen",
        "השתק מיקרופון" => "Mute Mic",
        "לא נבחרה תיקייה" => "No folder selected",
        "בחר תיקייה" => "Select Folder",
        "חיבור פעיל" => "Active Session",
        "פתח סטודיו" => "Open Studio",
        "יציאה" => "Quit",
        "הפעל מחדש" => "Restart App",
        "שמאל למעלה" => "Top Left",
        "ימין למעלה" => "Top Right",
        "שמאל למטה" => "Bottom Left",
        "ימין למטה" => "Bottom Right",
        "כניסה לסטודיו" => "Sign in",
        "התקנה" => "Installer",
        "התראה" => "Notification",
        "מסך פתיחה" => "Welcome screen",
        "בחירת מסך" => "Screen picker",
        "חלונית שיחה" => "Call controls",
        "חבר צוות מחובר" => "Teammate online",
        "אין תוצאות" => "No results",
        "בודק את הפרופיל…" => "Checking profile…",
        "כותרת" => "Title",
        "תוכן הכרטיס" => "Card body",
        "אין הודעות" => "No messages",
        "הודעה חדשה" => "New message",
        "נדרש חיבור פעיל ל־Tailscale" => "Tailscale connection required",
        "לא ניתן לפתוח שיחת קול כשחיבור הרשת כבוי או מנותק." => {
            "Connect to your network to start a call."
        }
        "מכשירים מחוברים ב־Tailscale" => "Connected Tailscale devices",
        "מכשירי רשת פעילים יופיעו כאן אוטומטית." => {
            "Online devices appear here automatically."
        }
        "בחר תיקיית פרויקט כדי להציג כאן פעילות קבצים." => {
            "Select a project folder to view activity."
        }
        "הכספת ריקה" => "Your vault is empty",
        "כאן יופיעו קטעי קוד, פקודות ותבניות." => {
            "Code, commands and templates appear here."
        }
        "קטע חדש" => "New snippet",
        "אין עדיין גרסאות" => "No snapshots yet",
        "כאן יופיעו גרסאות שמורות של הפרויקט." => {
            "Saved project versions will appear here."
        }
        "צור גרסה" => "Create snapshot",
        "עיצוב וצמצום מסמכי נתונים" => "Format or minify data",
        "עיצוב" => "Format",
        "יומן הפעילות ריק" => "No activity yet",
        "כאן יופיעו נתוני המערכת ואירועים אחרונים." => {
            "System data and recent events appear here."
        }
        "קידוד וזמן" => "Encoding & time",
        "מחולל סיסמאות" => "Secret generator",
        "תיקייה" => "Folder",
        "שיחה" => "Call",
        "מנוע מקומי" => "Local engine",
        "חיפוש" => "Search",
        "חזרה לסטודיו" => "Back to Studio",
        "צור כרטיס חדש בלוח העבודה" => "Create a new card in your workspace",
        "אין מקורות שיתוף זמינים" => "No sources available",
        "הסיסמאות אינן תואמות" => "Passwords do not match",
        "הסיסמה שונתה" => "Password changed",
        "השינויים נשמרו" => "Changes saved",
        "התמונה גדולה מדי" => "Image too large",
        "הפעולה תמחק את הפרופיל המקומי" => {
            "This deletes the local profile"
        }
        "לאחר אימות הסיסמה הפרופיל המקומי יוחלף" => {
            "Verification replaces the local profile"
        }
        "בחר סיסמה באורך 12 תווים לפחות" => {
            "Choose a password of at least 12 characters"
        }
        "היכרות עם סביבת העבודה" => "Explore your workspace",
        "שקט" => "Mute",
        "בחר יעד אחר" => "Choose a different file",
        "הפרופיל יוצא בהצלחה" => "Profile exported",
        "יש להזין סיסמה" => "Enter your password",
        "סיסמה שגויה או קובץ פרופיל פגום" => {
            "Incorrect password or invalid profile"
        }
        "נדרשת סיסמה באורך 12–1024 תווים" => "Use 12–1024 characters",
        "שם המשתמש חייב להכיל 2–32 תווים תקינים" => {
            "Use 2–32 valid characters in your name"
        }
        "אין קטעים להצגה" => "No snippets to display",
        "אפשר להוסיף קטע או לשנות את החיפוש" => {
            "Add a snippet or change your search"
        }
        "אין גרסאות להצגה" => "No snapshots to display",
        "לא נמצאו נקודות שמירה בחיפוש הנוכחי" => {
            "No snapshots match this search"
        }
        "המרה" => "Convert",
        "אורך סיסמה · 24" => "Password length · 24",
        _ => s,
    }
}

#[cfg(test)]
#[test]
fn high_contrast_text_and_focus_meet_wcag_thresholds() {
    fn luminance(color: u32) -> f64 {
        [16, 8, 0]
            .into_iter()
            .zip([0.2126, 0.7152, 0.0722])
            .map(|(shift, weight)| {
                let channel = f64::from((color >> shift) & 255) / 255.;
                weight
                    * if channel <= 0.04045 {
                        channel / 12.92
                    } else {
                        ((channel + 0.055) / 1.055).powf(2.4)
                    }
            })
            .sum()
    }
    for color in [TEXT, MUTED, SUBTLE, BLUE] {
        assert!(
            (luminance(contrast_color(color)) + 0.05) / (luminance(contrast_color(CANVAS)) + 0.05)
                >= 4.5
        );
    }
}
