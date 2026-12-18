# R&A Studio Velocity · דוח ביקורת מקצועי

**גרסת הדוח:** 2026-12-18 (העדכנית ביותר בתיקיית `docs/`) · **קוד שנסקר:** `1.0.0-beta.1` (Rust 2024 · GPUI · Windows x64)
**מטרת המסמך:** לשמש מפרט עבודה ל-AI (Codex). כל ממצא כולל מיקום, בעיה, תיקון ובדיקת קבלה.

## 0. הוראות ל-AI שמבצע

1. תקשורת עם המפתח בעברית. קוד, שמות קבצים, הערות, לוגים והודעות commit באנגלית בלבד.
2. עבוד לפי `docs/AI_CONTEXT_HANDOFF.md` ו-`docs/DESIGN_TOKENS.md`. אל תיגע ב-`studio-ui/`, `engine/`, `go-core/` (קוד Alpha ישן) אלא אם הממצא מציין זאת.
3. ממצא אחד לכל commit. אחרי כל שינוי: `cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked`.
4. אסור לחסום את תהליכון התצוגה בקבצים, רשת או הצפנה. תקציב המשאבים (≈26 MB במנוחה) מחייב.
5. ממצא שסומן **[לאמת]** נשען על קריאת קוד בלבד. שחזר אותו בבדיקה לפני שתשנה.
6. אל תשבור פורמט קבצים קיים (`RA-STUDIO-VAULT-V3`, `RAKEYG1`, `RAV9GCM`). שינוי פורמט דורש גרסה חדשה, קריאה לאחור ובדיקת מיגרציה.

## 1. היקף ומגבלות

סקירה סטטית בלבד. הפרויקט לא נבנה ולא הורץ (Windows בלבד), ולא בוצע מבחן חדירה. נקראו במלואם: `sealed`, `vault`, `auth`, `archive`, `engine/{channel,protocol,files,network}`, `repair`, `storage` (כתיבה), `feedback/secret`, `build.rs`, worker המשוב, תצורת CI. נסרקו בדגימה: `security`, `installer`, `media/rtc`, `locale`, `live`, `account`, `desktop`, Electron ו-Go הישנים. `live.rs`, `account.rs`, `media/*` ו-`desktop.rs` לא נקראו שורה-שורה, ולכן ייתכנו שם ממצאי UI נוספים.

## 2. סיכום מנהלים

הבסיס הקריפטוגרפי **טוב מהממוצע**: Argon2id (64 MiB, t=3), AES-256-GCM עם AAD, הפרדת KEK/DEK, DPAPI, Noise XX עם הצמדת מפתח לפי node ID, ארכיון זרם מאומת עם רשומת סיום, מניעת path traversal ו-reparse points, ו-zeroize. הסיכונים העיקריים אינם באלגוריתמים אלא ב: (א) שרשרת האמון בהפצה (אין חתימת קוד), (ב) אמינות סנכרון קבצים גדולים ו-outbox, (ג) UX של זיווג ושחזור, (ד) הקשחת תהליך ו-supply chain.

| חומרה | כמות | נושאים מרכזיים |
|---|---|---|
| גבוהה | 4 | S1 חתימה · S2 DLL · L1 timeout · L2 outbox |
| בינונית | 9 | S3–S6, L3–L5, U1, U2 |
| נמוכה / מידע | 15 | שאר הממצאים |

## 3. ממצאי אבטחה והצפנה

### S1 · גבוהה · אין חתימת קוד ו"בדיקת תקינות" היא checksum בלבד
**מיקום:** `src/security.rs:36`, `src/repair.rs`, `src/installer/payload.rs:205`, `README.md`.
**בעיה:** התקינות נבדקת מול `RA-Studio.exe.sha256` שיושב ליד הקובץ. תוקף שמחליף את ה-exe מחליף גם את הקובץ. `repair::restore` מחדש אותו מול ערך שנשמר ב-DPAPI, שגם הוא נגיש לכל תהליך של אותו משתמש. הממשק מציג "מוגן"/"תקין", אך זו הגנה מפני שחיתות ולא מפני זדון.
**תיקון:** חתימת Authenticode (Azure Trusted Signing או SignPath) ל-exe ול-Installer; manifest חתום ב-Ed25519 עם מפתח ציבורי מוטמע; `actions/attest-build-provenance` ב-release. בממשק: "אימות מקומי (ללא חתימה)" כל עוד אין חתימה.
**קבלה:** `signtool verify /pa` עובר; החלפת exe ו-sidecar ביחד מייצרת סטטוס שאינו "מוגן".

### S2 · גבוהה · חטיפת DLL (search order) **[לאמת]**
**מיקום:** `src/main.rs` (אין `SetDefaultDllDirectories`), `README.md` (Portable ZIP עם DLLs ליד ה-exe).
**בעיה:** לא נמצאה הקשחת טעינת ספריות. הרצה מתיקיית Downloads חושפת ל-DLL planting.
**תיקון:** בראש `main()`: `SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32 | LOAD_LIBRARY_SEARCH_APPLICATION_DIR)` ו-`SetDllDirectoryW("")`. הוסף `ProcessImageLoadPolicy` (NoRemoteImages, NoLowMandatoryLabelImages).
**קבלה:** בדיקה שמניחה `version.dll` מזויף בתיקיית ההרצה ואינה נטענת.

### S3 · בינונית · עמית מזווג יכול לכתוב קבצים שמריצים קוד
**מיקום:** `src/engine/files.rs` `ignored()` ו-`apply()`.
**בעיה:** `.git` חסום (טוב, מונע hooks), אבל עמית יכול לכתוב `.vscode/tasks.json`, `.github/workflows/*`, `package.json`, `build.rs`, `.cargo/config.toml`, `*.ps1/.bat/.cmd/.lnk/.exe`. פירוש הדבר: עמית שנפרץ שווה הרצת קוד אצל מי שבונה את הפרויקט.
**תיקון:** רשימת נתיבים רגישים שדורשת אישור מפורש לכל שינוי, מצב "קבלה בלבד לתיקייה" לכל workspace, ותיקיית quarantine לקבצים הרצים.
**קבלה:** `FILE_SYNC_EVENT` ל-`.vscode/tasks.json` לא נכתב ללא אישור.

### S4 · בינונית · ה-AAD תלוי בסדר מפתחות JSON **[לאמת]**
**מיקום:** `src/auth.rs` `decrypt()` / `seal()`: `format!("{V3}:{}:{}", username, self.kdf)`.
**בעיה:** `kdf` הוא `serde_json::Value`. ב-`Cargo.lock` `serde_json` תלוי ב-`indexmap`, כלומר `preserve_order` כנראה פעיל. אם התלות שמפעילה אותו תוסר, הסדר הופך אלפביתי, ה-AAD משתנה וכל פרופיל קיים נעול לצמיתות.
**תיקון:** AAD קנוני וקבוע: `V3 ‖ len(username) ‖ username ‖ algorithm ‖ m ‖ t ‖ p ‖ version ‖ salt`. מיגרציה שקוראת בשני הפורמטים וכותבת בחדש.
**קבלה:** בדיקה שמקמפלת עם ובלי `preserve_order` ופותחת אותו פרופיל.

### S5 · בינונית · זיווג עמיתים: אין SAS ואין "שכח מכשיר"
**מיקום:** `src/engine/channel.rs` (`trust`, `handshake`), `src/live.rs:974,1245`.
**בעיה:** המשתמש מקבל 64 תווי hex להשוואה, ולא נמצא מסך לביטול pin. אחרי התקנה מחדש של Tailscale או ה-profile מתקבל "peer key changed" ללא מוצא.
**תיקון:** SAS קצר (6 מילים או 6 ספרות) הנגזר מ-`h.get_handshake_hash()` ומוצג בשני הצדדים; פעולה "שכח מכשיר" באישור, עם תאריך ה-pin; הבחנה בין "מפתח השתנה" (אזהרה בולטת) לבין מכשיר חדש.
**קבלה:** בדיקת אינטגרציה: שני צדדים מציגים SAS זהה; ביטול pin מאפשר זיווג מחדש.

### S6 · בינונית · הצפת בקשות זיווג ותפיסת slots
**מיקום:** `engine/channel.rs` (`handshakes: Semaphore(4)`), `network.rs` (`timeout(70000)`).
**בעיה:** כל מכשיר ב-tailnet מחזיק עד 4 חיבורים עד 70 שניות ויכול להציף חלונות אישור ולחסום עמיתים לגיטימיים.
**תיקון:** timeout קצר (≈8s) לשלב ה-handshake ובנפרד המתנה למשתמש; בקשת זיווג אחת פתוחה לכל node; backoff לפי node.

### S7 · נמוכה · "זכור אותי" נשען על DPAPI עם entropy ציבורי
**מיקום:** `auth.rs` `REMEMBERED`, `sealed::protect`.
**בעיה:** מפתח הסשן ו-DEK נפתחים על ידי כל תהליך של אותו משתמש (מודל האיום של DPAPI). לא נמצא auto-lock לפי חוסר פעילות או נעילת Windows.
**תיקון:** Windows Hello (`KeyCredentialManager`) או מפתח TPM כגורם נוסף; נעילה אוטומטית ב-`WTS_SESSION_LOCK` ובחוסר פעילות.

### S8 · נמוכה · הגבלת ניחושים בזיכרון בלבד ופרמטרי KDF קבועים
**מיקום:** `auth.rs` (`failures`, `until`, `derive`).
**בעיה:** המונה מתאפס עם הפעלה מחדש (חסם 30 שניות). `derive` דורש שוויון מדויק ל-64MiB/3/1, ולכן אי אפשר להעלות עלות בלי שינוי קוד. אין מדד חוזק סיסמה (מינימום 12 תווים בלבד).
**תיקון:** שמור מונה חתום ב-DPAPI; פרמטרים בגרסה עם מינימום מותר ושדרוג בכניסה; כיול בהתקנה (יעד ≈0.5–1s); מדד חוזק מקומי (זהה ל-zxcvbn).

### S9 · נמוכה · גיבויי Snapshot ללא שחזור במכונה אחרת
**מיקום:** `archive.rs` `Writer::new` (`seal` ללא DEK) ו-`files.rs::snapshot`.
**בעיה:** בלי סיסמת כספת, מפתח הארכיון עטוף ב-DPAPI. התקנה מחדש של Windows או משתמש אחר משמעם גיבוי שאינו ניתן לפתיחה. אין retention וגם אין תקרת גודל.
**תיקון:** מפתח שחזור (256 ביט, קידוד base32 עם checksum) או מצב passphrase; שמירה תחת `%APPDATA%` ולא בתוך תיקיית הפרויקט; מחיקת ישנים לפי מדיניות.

### S10 · נמוכה · מאזין loopback על 8766 בגרסת Release
**מיקום:** `engine/mod.rs` `run()`, `network.rs` `endpoint()`.
**בעיה:** `core` רץ בכל בנייה, מתיר Origin‏ `null` ו-`http://localhost:5173`, והטוקן לא נחשף לאף צד, כלומר משטח מת. תפקיד `ui` לא בודק שום Origin.
**תיקון:** `#[cfg(debug_assertions)]` או feature; דחיית כל בקשה עם כותרת `Origin`.

### S11 · נמוכה · משוב: הסוואה במקום הצפנה, וה-worker ללא אימות
**מיקום:** `feedback/secret.rs` (`join` = XOR של שני חצאים בתוך ה-exe), `scripts/cloudflare-feedback-worker.js`.
**בעיה:** ההערה בקוד מודה בכך. ה-build אוסר הטמעה ב-CI ומכוון ל-relay (טוב). ב-worker סוג הקובץ נקבע לפי `file.type` מהלקוח, ואין אימות אפליקציה מעבר ל-rate limit.
**תיקון:** Turnstile או token חתום קצר טווח; בדיקת magic bytes; סריקת PII בצד הלקוח לפני שליחה.

### S12 · נמוכה · נוניסים אקראיים ארוכי טווח, ללא anti-rollback
**מיקום:** `sealed::seal_keyed`, `vault::save_with`, `storage.rs` marker.
**בעיה:** AES-GCM עם nonce אקראי 96 ביט תחת DEK יחיד ו-outbox שנכתב כל הזמן. המרווח עדיין בטוח, אך ללא מרווח ביטחון. ה-marker מונע downgrade לטקסט גלוי בלבד; החלפה בגרסה ישנה מוצפנת תתקבל.
**תיקון:** XChaCha20-Poly1305 או AES-GCM-SIV; מונה גרסה מונוטוני ב-AAD; החלפת DEK תקופתית.

### S13 · נמוכה · הקשחת תהליך ו-supply chain
**מיקום:** `Cargo.toml`, `.github/*`, `vendor/`.
**בעיה:** נבדקים DEP ו-ASLR בלבד. אין `control-flow-guard` ב-`RUSTFLAGS`. ‏Dependabot לא מכסה `cargo` ולא `vendor/`. `alpha-stability.yml`, `codeql.yml` ו-`dependency-review` משתמשים ב-`@v4` ולא ב-SHA. אין `cargo-deny`/`cargo-vet`/SBOM, ואין `rust-toolchain.toml`. ‏`vendor/dtls` הוא fork של תלות קריפטוגרפית.
**תיקון:** `-C control-flow-guard`, `/CETCOMPAT`; ecosystem `cargo` ב-dependabot; הצמדת SHA בכל ה-workflows; `deny.toml`; SBOM עם `cargo-cyclonedx`; בדיקות known-answer ל-DTLS המתוקן.

### נקודות נוספות (נמוכות)
- **S14:** `VOICE_PRESENCE` חושף מצב שיחה לכל עמית מזווג. הוסף מתג לכל עמית.
- **S15:** `launch()` מוותר אחרי 4 ניסיונות. פורט תפוס (למשל Alpha פעיל) משאיר את ה-listener כבוי עד שה-IP משתנה.
- **S16:** `bounded()` ו-`snapshot()` בודקים symlink ואז פותחים (TOCTOU צר). שקול `FILE_FLAG_OPEN_REPARSE_POINT` ובדיקה על ה-handle.

## 4. ממצאי לוגיקה ואמינות

### L1 · גבוהה · timeout של 2 שניות לשליחת frame עד 21 MB
**מיקום:** `network.rs` `session()`: `timeout(ms(2000), sock.send(out))` (בצד המאזין) מול 6000 בצד `dial`.
**בעיה:** קובץ של 15 MB הופך ל-≈20 MB base64. ב-2 שניות נדרשים >80 Mbps. בקישור איטי או דרך DERP החיבור נסגר, ה-outbox מנגן מחדש, והלולאה חוזרת. אסימטריה בין הצדדים.
**תיקון:** פרוטוקול מקטעים `FILE_CHUNK` (256 KiB, offset, hash סופי, המשך אחרי ניתוק); timeout לפי גודל וקצב; הצגת התקדמות.
**קבלה:** סנכרון 15 MB מעל קישור מוגבל ל-5 Mbps מסתיים בשני הכיוונים.

### L2 · גבוהה · ה-outbox שומר תוכן קבצים ונכתב מחדש בכל אירוע
**מיקום:** `files.rs` `Disk::local()` (`m["contentBase64"]`, `queue.save()`), `Queue::save`.
**בעיה:** כל אירוע מצרף את הקובץ המלא (base64) ל-`events`, ואז כל התור מסריאליזציה, הצפנה וכתיבה אטומית מחדש. עלות O(n²), עד 512 MiB בזיכרון ובדיסק, בניגוד לתקציב 26 MB.
**תיקון:** שמור metadata ו-hash בלבד, קרא את התוכן ברגע השליחה (חשב hash שוב; אם השתנה, צור אירוע חדש); מזג אירועים לאותו נתיב; יומן append-only עם debounce של 300–500ms.

### L3 · בינונית · התנגשות: הגרסה המרוחקת נזרקת
**מיקום:** `files.rs` `apply()` (ענף `SYNC_CONFLICT_EVENT`), `live.rs:438`.
**בעיה:** מוצג אירוע בלבד. ה-`synced` לא מתעדכן, ולכן כל שינוי עתידי יוצר התנגשות חוזרת. אין פעולת פתרון.
**תיקון:** שמירת העותק המרוחק כ-`name.conflict-<peer>-<ts>.ext`; פעולות "השאר מקומי / קח מרוחק / פתח השוואה"; עדכון baseline אחרי פתרון.

### L4 · בינונית · רשימת ההתעלמות קשיחה
**בעיה:** `ignored()` מכיל `.git`, `node_modules`, `dist`, `.next`. אין `bin/obj/.venv/__pycache__/.idea/.vs/coverage/out`, ואין תמיכה ב-`.gitignore`.
**תיקון:** ה-crate `ignore` עם `.gitignore` ו-`.rastudioignore`; ממשק לצפייה בקבצים שדולגו (כולל "גדול מ-15 MB").

### L5 · בינונית · אין instance יחיד, אין panic hook, אין פיקוח על משימות **[לאמת]**
**מיקום:** `main.rs`, `Cargo.toml`.
**בעיה:** לא נמצא mutex בשם. שתי הפעלות כותבות ל-`localStorage.json` (last-write-wins). אין `panic` hook, ו-`windows_subsystem = "windows"` מסתיר שגיאות. משימת tokio שנופלת משאירה UI במצב "מחובר" מטעה.
**תיקון:** `CreateMutexW` + הפעלת החלון הקיים; panic hook לקובץ crash מנוקה; פיקוח על `JoinHandle` עם הפעלה מחדש והודעה בממשק.

### L6 · נמוכה · פירוט נוסף
- **L6a:** דיכוי הד לפי חלון 2.5 שניות (`suppressed`). הוסף רישום כתיבות לפי נתיב+hash.
- **L6b:** שינוי שם נשלח כ-unlink+add עם תוכן מלא. הוסף אירוע `rename` לפי hash זהה.
- **L6c:** `Store::persist` משכפל את כל ה-prefs ומסדר JSON יפה בכל `put`. עבור לדחוס ולפצל ל-records נפרדים (board / vault / timeline / avatars).
- **L6d:** הודעות שגיאה חושפות `{e}` גולמי (`storage.rs`, `engine/mod.rs`). הוסף טקסונומיית שגיאות עם "פרטים טכניים" מתקפל והעתקת אבחון.

## 5. UI ו-UX

### U1 · בינונית · תרגום לפי התאמת מחרוזת עברית
**מיקום:** `locale.rs` `translate()` (≈244 הכללים).
**בעיה:** עריכת טקסט משברת תרגום בשקט. מחרוזות דינמיות כמו `נסה שוב בעוד {secs} שניות` (`auth.rs:522`) לעולם לא יתאימו. נמצאו כ-100 מחרוזות עבריות מחוץ לטבלה (`live.rs`, `diagnostics.rs`, `account.rs`, `screens.rs`), ו"עברית (Hebrew)" קבועה. חלק מהן עשוי לעבור דרך `tr()`; אמת.
**תיקון:** מפתחות טיפוסיים (Fluent או `rust-i18n`), פורמט מספרים וריבוי, ובדיקת CI שכל מפתח קיים בשתי השפות.

### U2 · בינונית · נגישות
**בעיה:** לא נמצא פרוביידר UI Automation ולא סדר Tab; יש `track_focus` אחד בלבד. קוראי מסך, ניווט מקלדת ו-High Contrast כנראה אינם נתמכים. ממשק מצויר מותאם הוא מגבלה של GPUI, ולכן נדרש לאמת.
**תיקון:** מעבר מקלדת מלא ב-Installer ובכניסה; focus ring גלוי; בדיקת ניגודיות אוטומטית (WCAG AA) לשני ה-themes; מצב ניגודיות גבוהה.

### U3 · נמוכה · מערכת העיצוב והקוד
- `color()` ממפה כ-104 קודי hex גולמיים לערכי theme בהתאמה ידנית (`PANEL | 0x13161b | 0x090b0e => …`). עבור לטוקנים סמנטיים עם בדיקת ניגודיות.
- קבצי ענק: `live.rs` 2126 שורות, `account.rs` 1684, `desktop.rs` 1341. פצל לפי מסך.
- בטקסט RTL שמכיל אנגלית, נתיבים או IP השתמש ב-FSI/PDI (U+2068/2069) סביב קטעי LTR, לא רק ב-U+202B בתחילת מחרוזת.
- בסטטוסים "מוגן"/"תקין" ב-Security Center השתמש בניסוח "הבדיקה המקומית עברה". אותה מילה מבטיחה יותר ממה שנבדק.

## 6. פיצ'רים מומלצים להוספה

| # | פיצ'ר | איך |
|---|---|---|
| F1 | מפתח שחזור לפרופיל ולגיבויים | 256 ביט, base32+checksum, ייצוא חד-פעמי |
| F2 | נעילה אוטומטית וניקוי לוח | idle timer, `WTS_SESSION_LOCK`, הסרה אחרי 30s עם `ExcludeClipboardContentFromMonitorProcessing` |
| F3 | Windows Hello כגורם נוסף ל"זכור אותי" | `KeyCredentialManager` |
| F4 | יומן אירועי אבטחה חסין-שינוי | שרשרת HMAC מעל DEK: זיווג, mismatch, כניסות כושלות |
| F5 | סורק סודות לפני סנכרון | חסימת `.env`, `*.pem`, `*.pfx`, `id_rsa`, `.npmrc` עם טוקן |
| F6 | הרשאות לכל עמית | קריאה בלבד / כתיבה / צ'אט בלבד, לפי workspace |
| F7 | החלפת מפתח זהות | המפתח הישן חותם על החדש, והעמיתים מקבלים התראה |
| F8 | בדיקות Known-Answer עצמיות | AES-GCM, Argon2id, Noise בתוך Security Center |
| F9 | הצפנה היברידית פוסט-קוונטית | לבחון `snow` עם `hfs` (Kyber1024) כאופציה |
| F10 | build ניתן לשחזור + SBOM | `cargo-cyclonedx`, `cargo vet`, attestation |

## 7. מה כבר טוב (לשמר)

KEK/DEK עם החלפת סיסמה בלי הצפנה מחדש של הנתונים; מפתח אקראי נפרד לכל ארכיון ואימות סיום; ICE מוגבל לכתובת ה-tailnet (אין STUN/TURN, אין דליפת IP) ו-SDP מאומת דרך Noise; `.git` חסום מכתיבה מרחוק; אימות hash קנוני ל-base64; הגנה על שינויים מקומיים בעת מחיקה מרוחקת; marker נגד downgrade; ה-worker מנקה את ה-payload לפני העברה ל-Discord; בדיקות יחידה לצפנה ולנתיבים; Electron הישן מוקשח (`sandbox`, `contextIsolation`).

## 8. סדר עבודה מומלץ

1. **שבוע 1:** S2, S4, L5, S10 (קטנים, ללא שינוי פורמט חיצוני).
2. **שבוע 2–3:** L1 + L2 (פרוטוקול מקטעים ו-outbox קל). דורש עדכון `PROTOCOL.md` ובדיקות `engine/tests.rs`.
3. **שבוע 4:** S5, S6, L3 (זיווג והתנגשויות).
4. **לפני הפצה רחבה:** S1, S13, S9.
5. **אחר כך:** U1, U2, פיצ'רים F1–F10.

## 9. פקודות אימות

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo audit
./scripts/scan-secrets.ps1
```
