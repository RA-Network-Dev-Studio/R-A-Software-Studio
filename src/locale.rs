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
 static EN:Cell<bool>=const{Cell::new(false)};
}
pub fn configure(s: &Store, appearance: WindowAppearance) {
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
pub fn message(key: &'static str) -> &'static str {
    match (english(), key) {
        (true, "sync.receive_only") => "Receive only",
        (false, "sync.receive_only") => "קבלה בלבד",
        (true, "sync.receive_only_active") => "Receive-only mode is active",
        (false, "sync.receive_only_active") => "מצב קבלה בלבד פעיל",
        (true, "sync.two_way_active") => "Two-way sync is active",
        (false, "sync.two_way_active") => "הסנכרון הדו־כיווני פעיל",
        (true, "sync.approval_notice") => "Changes from peers wait for your approval",
        (false, "sync.approval_notice") => "שינויים מעמיתים ממתינים לאישורך",
        (true, "sync.pending_approvals") => "Incoming changes awaiting approval",
        (false, "sync.pending_approvals") => "שינויים נכנסים ממתינים לאישור",
        (true, "sync.approve") => "Approve",
        (false, "sync.approve") => "אישור",
        (true, "sync.reject") => "Reject",
        (false, "sync.reject") => "דחייה",
        (true, "sync.keep_local") => "Keep local",
        (false, "sync.keep_local") => "השאר מקומי",
        (true, "sync.accept_remote") => "Accept remote",
        (false, "sync.accept_remote") => "קבל מרוחק",
        (true, "sync.compare") => "Compare",
        (false, "sync.compare") => "פתח השוואה",
        (true, "sync.compare_title") => "Conflict comparison",
        (false, "sync.compare_title") => "השוואת קבצים",
        (true, "sync.compare_local") => "Local version",
        (false, "sync.compare_local") => "הגרסה המקומית",
        (true, "sync.compare_remote") => "Remote version",
        (false, "sync.compare_remote") => "הגרסה המרוחקת",
        (true, "sync.close_compare") => "Close comparison",
        (false, "sync.close_compare") => "סגור השוואה",
        (true, "sync.compare_text_only") => "Comparison is available for text files only.",
        (false, "sync.compare_text_only") => "השוואה זמינה לקובצי טקסט בלבד.",
        (true, "sync.conflict_invalid") => "The conflict details are invalid.",
        (false, "sync.conflict_invalid") => "פרטי ההתנגשות אינם תקינים.",
        (true, "sync.conflict_changed") => {
            "A file changed during conflict resolution; review it and try again."
        }
        (false, "sync.conflict_changed") => "קובץ השתנה במהלך פתרון ההתנגשות; בדקו אותו ונסו שוב.",
        (true, "sync.conflict_unavailable") => "The preserved remote copy is unavailable.",
        (false, "sync.conflict_unavailable") => "העותק המרוחק שנשמר אינו זמין.",
        (true, "sync.conflict_copy_failed") => "Could not create a unique conflict copy.",
        (false, "sync.conflict_copy_failed") => "לא ניתן ליצור עותק התנגשות ייחודי.",
        (true, "sync.conflict_receive_only") => {
            "Receive-only mode cannot publish a local conflict resolution."
        }
        (false, "sync.conflict_receive_only") => {
            "במצב קבלה בלבד אי אפשר להפיץ פתרון מקומי להתנגשות."
        }
        (true, "sync.skipped_files") => "Skipped files",
        (false, "sync.skipped_files") => "קבצים שדולגו",
        (true, "sync.skipped_ignore") => "Ignored by a workspace rule",
        (false, "sync.skipped_ignore") => "הוחרג לפי כלל בתיקייה",
        (true, "sync.skipped_size") => "Larger than 15 MB",
        (false, "sync.skipped_size") => "גדול מ־15 MB",
        (true, "sync.ignore_invalid") => "Could not read the workspace ignore rules.",
        (false, "sync.ignore_invalid") => "לא ניתן לקרוא את כללי ההתעלמות בתיקייה.",
        (true, "sync.update") => "Update",
        (false, "sync.update") => "עדכון",
        (true, "sync.remove") => "Remove",
        (false, "sync.remove") => "מחיקה",
        (true, "sync.create_directory") => "Create directory",
        (false, "sync.create_directory") => "יצירת תיקייה",
        (true, "sync.remove_directory") => "Remove directory",
        (false, "sync.remove_directory") => "מחיקת תיקייה",
        (true, "pair.new_device") => "New unpinned device",
        (false, "pair.new_device") => "מכשיר חדש שטרם אומת",
        (true, "pair.compare_codes") => {
            "Compare this six-digit code on both devices before approving."
        }
        (false, "pair.compare_codes") => "השוו את הקוד בן שש הספרות בשני המכשירים לפני האישור.",
        (true, "pair.fingerprint") => "Peer public-key fingerprint (SHA-256)",
        (false, "pair.fingerprint") => "טביעת מפתח ציבורי של העמית (SHA-256)",
        (true, "pair.approve") => "Approve device",
        (false, "pair.approve") => "אישור מכשיר",
        (true, "pair.reject") => "Reject",
        (false, "pair.reject") => "דחייה",
        (true, "peer.key_changed") => {
            "Device key changed — possible MITM impersonation; connection blocked."
        }
        (false, "peer.key_changed") => "מפתח המכשיר השתנה — חשד להתחזות (MITM); החיבור נחסם.",
        (true, "peer.trust_changed") => "Peer trust changed during pairing; connection cancelled.",
        (false, "peer.trust_changed") => "מפתח האמון השתנה במהלך האימות; החיבור בוטל.",
        (true, "peer.pairing_declined") => {
            "Peer pairing was declined or expired; reconnect manually to try again."
        }
        (false, "peer.pairing_declined") => {
            "בקשת הצימוד נדחתה או פג תוקפה; יש לנסות להתחבר מחדש ידנית."
        }
        (true, "device.pinned_on") => "Pinned on",
        (false, "device.pinned_on") => "תאריך הצמדה",
        (true, "device.date_unknown") => "date unavailable",
        (false, "device.date_unknown") => "התאריך אינו ידוע",
        (true, "device.unpinned") => "Not yet trusted",
        (false, "device.unpinned") => "טרם אומת",
        (true, "device.forget") => "Forget device",
        (false, "device.forget") => "שכח מכשיר",
        (true, "device.forget_title") => "Forget this device?",
        (false, "device.forget_title") => "לשכוח את המכשיר הזה?",
        (true, "device.forget_confirm") => "This removes its trust pin:",
        (false, "device.forget_confirm") => "פעולה זו תסיר את מפתח האמון של:",
        (true, "device.cancel") => "Cancel",
        (false, "device.cancel") => "ביטול",
        (true, "device.forgotten") => "Device trust pin removed.",
        (false, "device.forgotten") => "מפתח האמון של המכשיר הוסר.",
        (true, "device.identity_unavailable") => "Peer identity is unavailable.",
        (false, "device.identity_unavailable") => "זהות המכשיר אינה זמינה.",
        (true, "device.not_pinned") => "This device has no trust pin.",
        (false, "device.not_pinned") => "למכשיר זה אין מפתח אמון שמור.",
        (true, "device.connect") => "Connect",
        (false, "device.connect") => "חיבור",
        (true, "security.local_unsigned") => "Local Verification (Unsigned)",
        (false, "security.local_unsigned") => "אימות מקומי (ללא חתימת Authenticode)",
        (true, "security.verified_signed") => "Verified & Signed",
        (false, "security.verified_signed") => "מאומת וחתום",
        (true, "security.integrity_detail") => {
            "Verify the signed Ed25519 manifest and the Authenticode publisher signature"
        }
        (false, "security.integrity_detail") => {
            "אימות מניפסט Ed25519 חתום וחתימת המפיץ של Authenticode"
        }
        (true, "security.unsigned_advice") => {
            "This build has local integrity data but no trusted publisher signature. Install a signed release for publisher verification."
        }
        (false, "security.unsigned_advice") => {
            "לבנייה זו יש נתוני תקינות מקומיים אך אין חתימת מפיץ מהימנה. התקינו גרסה חתומה לאימות המפיץ."
        }
        (true, "security.scan_scope") => {
            "Local checks only. Runtime memory contents are outside scope."
        }
        (false, "security.scan_scope") => "בדיקות מקומיות בלבד. תוכן הזיכרון בזמן ריצה אינו נבדק.",
        (true, "security.crypto_kat") => "Cryptographic self-tests",
        (false, "security.crypto_kat") => "בדיקות עצמיות קריפטוגרפיות",
        (true, "security.crypto_kat_detail") => {
            "Run AES-256-GCM, Argon2id, Ed25519, and Noise XX known-answer tests"
        }
        (false, "security.crypto_kat_detail") => {
            "הרצת בדיקות Known-Answer עבור AES-256-GCM, Argon2id, Ed25519 ו־Noise XX"
        }
        (true, "recovery.restore_title") => "Restore with a recovery key",
        (false, "recovery.restore_title") => "שחזור באמצעות מפתח שחזור",
        (true, "recovery.restore_detail") => {
            "Enter your recovery key and choose a new password for this profile."
        }
        (false, "recovery.restore_detail") => "הזינו מפתח שחזור ובחרו סיסמה חדשה לפרופיל.",
        (true, "recovery.key_label") => "Recovery key",
        (false, "recovery.key_label") => "מפתח שחזור",
        (true, "recovery.new_password") => "New profile password",
        (false, "recovery.new_password") => "סיסמה חדשה לפרופיל",
        (true, "recovery.confirm_password") => "Confirm new password",
        (false, "recovery.confirm_password") => "אימות סיסמה חדשה",
        (true, "recovery.open") => "Restore with recovery key",
        (false, "recovery.open") => "שחזור באמצעות מפתח שחזור",
        (true, "recovery.restore") => "Restore profile",
        (false, "recovery.restore") => "שחזור פרופיל",
        (true, "recovery.cancel") => "Cancel",
        (false, "recovery.cancel") => "ביטול",
        (true, "recovery.password_mismatch") => "The new passwords do not match.",
        (false, "recovery.password_mismatch") => "הסיסמאות החדשות אינן תואמות.",
        (true, "recovery.title") => "Portable recovery key",
        (false, "recovery.title") => "מפתח שחזור נייד",
        (true, "recovery.detail") => {
            "Create a one-time 256-bit key for restoring this profile on another computer."
        }
        (false, "recovery.detail") => "צרו מפתח חד־פעמי בן 256 סיביות לשחזור הפרופיל במחשב אחר.",
        (true, "recovery.create") => "Create and show recovery key",
        (false, "recovery.create") => "יצירה והצגת מפתח שחזור",
        (true, "recovery.copy") => "Copy key",
        (false, "recovery.copy") => "העתקת מפתח",
        (true, "recovery.copied") => "Recovery key copied; store it somewhere safe.",
        (false, "recovery.copied") => "מפתח השחזור הועתק; שמרו אותו במקום בטוח.",
        (true, "recovery.dismiss") => "Hide key",
        (false, "recovery.dismiss") => "הסתרת המפתח",
        (true, "recovery.warning") => {
            "This key is shown once. Anyone holding it can restore this profile."
        }
        (false, "recovery.warning") => "המפתח יוצג פעם אחת. כל מי שמחזיק בו יכול לשחזר את הפרופיל.",
        (true, "snapshot.retention") => "Snapshot retention",
        (false, "snapshot.retention") => "שמירת תמונות מצב",
        (true, "snapshot.count") => "Maximum snapshots",
        (false, "snapshot.count") => "מספר תמונות מצב מרבי",
        (true, "snapshot.size") => "Maximum total size",
        (false, "snapshot.size") => "נפח כולל מרבי",
        _ => key,
    }
}
pub fn color(token: u32) -> u32 {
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
