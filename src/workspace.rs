use crate::{
    account::Field,
    screens::group,
    shell::{Page, Studio},
    storage::{BOARD, Column, TOUR},
    ui::*,
};
use anyhow::{Result, ensure};
use gpui::{prelude::*, *};
use serde_json::{Value, json};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone)]
struct DragCard {
    id: String,
    title: String,
}
impl Render for DragCard {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        panel()
            .p(px(12.))
            .child(label(self.title.clone(), 13., TEXT))
    }
}
impl Studio {
    pub fn resume_welcome(&mut self) {
        self.welcome = self
            .state
            .store
            .get(TOUR, "")
            .is_empty()
            .then(std::time::Instant::now);
    }
    pub fn finish_welcome(&mut self) {
        self.welcome = None;
        self.tour_active = true;
        self.tour_step = 0;
        self.navigate(Page::Board);
    }
    pub fn finish_tour(&mut self) {
        if let Err(e) = self.state.store.put(TOUR, "1") {
            self.state.status = e.to_string();
        }
        self.tour_active = false;
        self.tour_step = 0;
    }
    pub fn next_tour(&mut self) {
        const STEPS: [Page; 9] = [
            Page::Board, Page::Sync, Page::Voice, Page::Vault, Page::Timeline,
            Page::Tools, Page::Settings, Page::Diagnostics, Page::Security,
        ];
        if self.tour_step + 1 >= STEPS.len() {
            self.finish_tour();
            return;
        }
        self.tour_step += 1;
        self.navigate(STEPS[self.tour_step]);
    }
    pub fn page_guide(&self, cx: &Context<Self>) -> Div {
        let en = crate::locale::english();
        let (heading, intro, steps): (&str, &str, [&str; 4]) = match self.page {
            Page::Board if en => (
                "Workspace board",
                "Manage tasks, notes and code snippets in one place.",
                [
                    "Select New Card.",
                    "Enter a title and content, then choose a column.",
                    "Save the card and move it between columns.",
                    "Use Quick Chat to share messages.",
                ],
            ),
            Page::Sync if en => (
                "Live code sync",
                "Monitor a project folder and sync with a connected team computer.",
                [
                    "Choose a local project folder.",
                    "Connect to the second computer from the device list.",
                    "Keep Studio open while working.",
                    "Review activity and conflicts; save a snapshot.",
                ],
            ),
            Page::Voice if en => (
                "Voice and screen sharing",
                "Direct voice calls and screen sharing with a connected computer.",
                [
                    "Make sure both computers are connected to Tailscale.",
                    "Select the other computer and connect.",
                    "Start a voice call after the peer connection is active.",
                    "Choose audio devices, mute or share your screen.",
                ],
            ),
            Page::Vault if en => (
                "Code vault",
                "Save reusable code snippets, commands and templates.",
                [
                    "Select New Item.",
                    "Enter a title and content.",
                    "Choose a type and language, then save.",
                    "Search, filter, copy or delete items.",
                ],
            ),
            Page::Timeline if en => (
                "Timeline and versions",
                "Save project snapshots so you can revisit known states.",
                [
                    "Choose a folder on Live Sync first.",
                    "Create a snapshot.",
                    "Add a note explaining the snapshot.",
                    "Find a saved version and open its location.",
                ],
            ),
            Page::Tools if en => (
                "Developer tools",
                "Local utilities for JSON, passwords and data conversion.",
                [
                    "Choose a tool tab.",
                    "Enter text or data.",
                    "Run formatting, decoding or generation.",
                    "Copy the result and review it before use.",
                ],
            ),
            Page::Settings if en => (
                "Settings",
                "Configure language, notifications, profile, network and performance.",
                [
                    "Choose a settings category.",
                    "Update your preferences.",
                    "Check Tailscale under Network.",
                    "Return to the workspace.",
                ],
            ),
            Page::Diagnostics if en => (
                "Activity and diagnostics",
                "Inspect system events, connections and errors.",
                [
                    "Open the activity log.",
                    "Refresh the connection status.",
                    "Review errors and timestamps.",
                    "Copy relevant details when reporting a problem.",
                ],
            ),
            Page::Security if en => (
                "Security center",
                "Run local security checks and review findings.",
                [
                    "Start a security scan.",
                    "Wait for all checks to finish.",
                    "Review findings marked for attention.",
                    "Do not approve a repair you do not understand.",
                ],
            ),
            Page::Login if en => (
                "Sign in",
                "Sign in securely to your local profile.",
                [
                    "Enter your account details.",
                    "Complete the required verification.",
                    "Wait for the workspace to load.",
                    "Use account recovery only when needed.",
                ],
            ),
            Page::Board => (
                "לוח העבודה",
                "ניהול משימות, פתקים וקטעי קוד במקום אחד.",
                [
                    "לחץ על כרטיס חדש.",
                    "הזן כותרת ותוכן ובחר עמודה.",
                    "שמור את הכרטיס והעבר אותו בין העמודות.",
                    "השתמש בצ׳אט המהיר לשיתוף הודעות.",
                ],
            ),
            Page::Sync => (
                "סנכרון קוד חי",
                "מעקב אחר שינויים בתיקיית פרויקט וסנכרון מול מחשב צוות מחובר.",
                [
                    "בחר תיקייה מקומית של הפרויקט.",
                    "התחבר למחשב השני דרך רשימת המכשירים.",
                    "השאר את הסטודיו פתוח בזמן העבודה.",
                    "בדוק פעילות והתנגשויות ושמור תמונת מצב.",
                ],
            ),
            Page::Voice => (
                "קול ושיתוף מסך",
                "שיחות קול ישירות ושיתוף מסך עם מחשב צוות מחובר.",
                [
                    "ודא ששני המחשבים מחוברים ל־Tailscale.",
                    "בחר את המחשב השני ולחץ חיבור.",
                    "לאחר שהחיבור פעיל, לחץ התחלת שיחת קול.",
                    "בחר מיקרופון ורמקולים; אפשר להשתיק או לשתף מסך.",
                ],
            ),
            Page::Vault => (
                "כספת קוד ופקודות",
                "שמירת קטעי קוד, פקודות ותבניות לשימוש חוזר ולשיתוף.",
                [
                    "לחץ על פריט חדש.",
                    "הזן כותרת ותוכן.",
                    "בחר סוג ושפה ושמור.",
                    "חפש, סנן, העתק או מחק פריטים.",
                ],
            ),
            Page::Timeline => (
                "ציר זמן וגרסאות",
                "רישום תמונות מצב של תיקיית הפרויקט.",
                [
                    "בחר תיקייה במסך סנכרון.",
                    "לחץ על יצירת תמונת מצב.",
                    "הוסף הערה שמסבירה מה נשמר.",
                    "חפש גרסה קודמת ופתח את מיקומה.",
                ],
            ),
            Page::Tools => (
                "כלים למפתחים",
                "כלי עזר מקומיים לעיצוב JSON, יצירת סיסמאות והמרות.",
                [
                    "בחר את סוג הכלי בכרטיסיות.",
                    "הזן טקסט או נתונים.",
                    "הפעל עיצוב, פענוח או יצירה.",
                    "העתק את התוצאה ובדוק אותה לפני שימוש.",
                ],
            ),
            Page::Settings => (
                "הגדרות",
                "התאמת השפה, ההתראות, הפרופיל, הרשת והביצועים.",
                [
                    "בחר קטגוריה בתפריט ההגדרות.",
                    "עדכן העדפות ושמור אם נדרש.",
                    "בדוק את מצב Tailscale תחת רשת.",
                    "חזור למסך העבודה להמשך.",
                ],
            ),
            Page::Diagnostics => (
                "יומן פעילות ואבחון",
                "מעקב אחר אירועי מערכת, חיבורים ותקלות.",
                [
                    "פתח את יומן הפעילות.",
                    "רענן את מצב החיבור אם חסרים נתונים.",
                    "בדוק הודעות שגיאה וחותמות זמן.",
                    "העתק פרטים רלוונטיים בעת דיווח על תקלה.",
                ],
            ),
            Page::Security => (
                "מרכז אבטחה",
                "בדיקות אבטחה מקומיות והצגת ממצאים.",
                [
                    "הפעל סריקת אבטחה.",
                    "המתן לסיום כל הבדיקות.",
                    "בדוק ממצאים המסומנים לבדיקה.",
                    "אל תאשר תיקון שאינך מבין.",
                ],
            ),
            Page::Login => (
                "כניסה לסטודיו",
                "כניסה מאובטחת לפרופיל המקומי שלך.",
                [
                    "הזן את פרטי הכניסה שלך.",
                    "השלם את האימות הנדרש.",
                    "המתן לטעינת סביבת העבודה.",
                    "השתמש באפשרות שחזור רק אם נדרשת.",
                ],
            ),
            _ => (
                "מדריך",
                "עזרה לשימוש באפליקציה.",
                [
                    "נווט למסך הרצוי.",
                    "בדוק את הפעולות הזמינות.",
                    "שמור שינויים.",
                    "חזור לכאן בכל עת.",
                ],
            ),
        };

        let mut guide = col()
            .w(px(330.))
            .p(px(14.))
            .gap(px(8.))
            .rounded(px(12.))
            .border_1()
            .border_color(paint(BLUE))
            .bg(paint(PANEL))
            .child(bold(heading, 14., TEXT))
            .child(label(intro, 12., MUTED).whitespace_normal());

        for (index, step) in steps.iter().enumerate() {
            guide = guide.child(
                row()
                    .gap(px(7.))
                    .items_start()
                    .child(mono(format!("{}.", index + 1), 11., BLUE))
                    .child(label(*step, 11., MUTED).whitespace_normal()),
            );
        }

        let toggle_title = match (en, self.guide_open) {
            (true, true) => "Close guide",
            (true, false) => "Page guide",
            (false, true) => "סגור מדריך",
            (false, false) => "מדריך המסך",
        };
        let toggle = self.action("page-guide-toggle", toggle_title, cx, |s, _| {
            s.guide_open = !s.guide_open;
        });

        let mut container = col()
            .absolute()
            .bottom(px(14.))
            .left(px(14.))
            .items_start()
            .gap(px(8.));
        if self.guide_open {
            container = container.child(guide);
        }
        container.child(toggle)
    }

    pub fn tour_panel(&self, cx: &Context<Self>) -> Div {
        const PAGES: [Page; 9] = [
            Page::Board,
            Page::Sync,
            Page::Voice,
            Page::Vault,
            Page::Timeline,
            Page::Tools,
            Page::Settings,
            Page::Diagnostics,
            Page::Security,
        ];
        const HEBREW_TITLES: [&str; 9] = [
            "לוח העבודה",
            "סנכרון קוד חי",
            "שיחות ושיתוף מסך",
            "כספת קוד",
            "ציר זמן",
            "כלים למפתחים",
            "הגדרות",
            "אבחון",
            "מרכז אבטחה",
        ];
        const ENGLISH_TITLES: [&str; 9] = [
            "Workspace board",
            "Live code sync",
            "Voice and screen sharing",
            "Code vault",
            "Timeline",
            "Developer tools",
            "Settings",
            "Diagnostics",
            "Security center",
        ];
        const HEBREW_DESCRIPTIONS: [&str; 9] = [
            "צור כרטיס אמיתי: פתח «כרטיס חדש», מלא כותרת ותוכן, בחר עמודה ושמור.",
            "בחר תיקיית פרויקט מקומית, התחבר לעמית ובדוק את פעילות הקבצים.",
            "בחר מחשב שני, התחבר, ואז פתח שיחת קול ובדוק מיקרופון ורמקולים.",
            "צור פריט חדש, בחר סוג ושפה, שמור והעתק אותו.",
            "צור תמונת מצב לתיקייה שנבחרה והוסף לה הערה.",
            "נסה לעצב JSON או ליצור סיסמה ובדוק את התוצאה.",
            "עבור בין הקטגוריות ובדוק שפה, התראות והגדרות רשת.",
            "פתח את יומן הפעילות ורענן את מצב המערכת.",
            "הפעל סריקה, המתן לסיום ועבור על הממצאים.",
        ];
        const ENGLISH_DESCRIPTIONS: [&str; 9] = [
            "Create a real card: open New Card, enter a title and content, choose a column and save.",
            "Choose a local project folder, connect to a peer and review file activity.",
            "Select the second computer, connect, then start a voice call and check your audio devices.",
            "Create a new item, choose its type and language, save it and copy it.",
            "Create a snapshot of the selected folder and add a note.",
            "Try formatting JSON or generating a password.",
            "Explore the categories and review language, notifications and network settings.",
            "Open the activity log and refresh system status.",
            "Run a scan, wait for it to finish and review the findings.",
        ];
        const HEBREW_HINTS: [&str; 9] = [
            "בצע את הפעולה במסך ואז לחץ הבא.",
            "אם אין מחשב שני זמין, אפשר להמשיך.",
            "השיחה דורשת מחשב נוסף המחובר ל־Tailscale.",
            "אל תשמור סיסמאות או מפתחות סודיים בכספת משותפת.",
            "אפשר לדלג אם עדיין לא בחרת תיקייה.",
            "הכלים פועלים מקומית במחשב.",
            "אין צורך לשנות הגדרה כדי להשלים את הסיור.",
            "השתמש במסך זה כשצריך לאתר תקלה.",
            "אל תאשר תיקון לפני שהבנת את משמעותו.",
        ];
        const ENGLISH_HINTS: [&str; 9] = [
            "Perform the action on this page, then select Next.",
            "If a second computer is unavailable, you can continue.",
            "Calling requires another computer connected to Tailscale.",
            "Do not store passwords or private keys in a shared vault.",
            "You can skip this if no folder is selected yet.",
            "These tools run locally on this computer.",
            "You do not need to change a setting to complete the tour.",
            "Use this page when diagnosing a problem.",
            "Do not approve a repair before understanding it.",
        ];

        let index = self.tour_step.min(PAGES.len() - 1);
        let en = crate::locale::english();
        let title = if en {
            ENGLISH_TITLES[index]
        } else {
            HEBREW_TITLES[index]
        };
        let description = if en {
            ENGLISH_DESCRIPTIONS[index]
        } else {
            HEBREW_DESCRIPTIONS[index]
        };
        let hint = if en {
            ENGLISH_HINTS[index]
        } else {
            HEBREW_HINTS[index]
        };
        let progress = if en {
            format!("Guided tour · {} / {}", index + 1, PAGES.len())
        } else {
            format!("סיור מודרך · {} מתוך {}", index + 1, PAGES.len())
        };
        let skip = if en { "Skip" } else { "דלג" };
        let next = if index + 1 == PAGES.len() {
            if en { "Finish" } else { "סיום" }
        } else if en {
            "Next"
        } else {
            "הבא"
        };

        panel()
            .absolute()
            .top(px(62.))
            .right(px(18.))
            .w(px(370.))
            .max_w(relative(0.9))
            .p(px(16.))
            .gap(px(10.))
            .border_color(paint(BLUE))
            .shadow_lg()
            .child(
                row()
                    .justify_between()
                    .child(bold(progress, 12., BLUE))
                    .child(self.action("tour-skip", skip, cx, |s, _| {
                        s.finish_tour();
                    })),
            )
            .child(bold(title, 15., TEXT))
            .child(label(description, 12., MUTED).whitespace_normal())
            .child(label(hint, 11., SUBTLE).whitespace_normal())
            .child(
                row()
                    .justify_end()
                    .child(self.action("tour-next", next, cx, |s, _| {
                        s.next_tour();
                    })),
            )
    }

    pub fn welcome_panel(&self, cx: &Context<Self>) -> Div {
        let en = crate::locale::english();
        let elapsed = self.welcome.map_or(1., |at| at.elapsed().as_secs_f32());
        let enter = |d: Div, delay: f32| {
            let t = ease_out((elapsed - delay) / 0.22);
            d.relative().top(px(10. * (1. - t))).opacity(t)
        };
        let highlights = [
            (
                glyph!("cpu"),
                "מהירות טבעית עם Rust ו־GPUI",
                "Native Rust + GPUI speed",
            ),
            (
                glyph!("activity"),
                "כ־26 MiB של זיכרון פרטי במנוחה",
                "About 26 MiB private memory at idle",
            ),
            (
                glyph!("shield-check"),
                "פרופיל מוצפן · בדיקות אבטחה לפי דרישה",
                "Encrypted profile · On-demand security checks",
            ),
        ];
        center()
            .absolute()
            .inset_0()
            .occlude()
            .bg(crate::ui::frost())
            .child(
                panel()
                    .w(px(464.))
                    .max_w(relative(0.94))
                    .items_center()
                    .p(px(28.))
                    .gap(px(18.))
                    .shadow_lg()
                    .bg(glass(PANEL, 0.98))
                    .border_color(glass(BLUE, 0.28))
                    .child(enter(
                        center()
                            .size(px(80.))
                            .rounded(px(18.))
                            .shadow(vec![BoxShadow {
                                inset: false,
                                color: glass(BLUE, 0.22).into(),
                                offset: point(px(0.), px(3.)),
                                blur_radius: px(36.),
                                spread_radius: px(3.),
                            }])
                            .child(self.logo(80.)),
                        0.,
                    ))
                    .child(enter(
                        col()
                            .items_center()
                            .gap(px(4.))
                            .child(label(
                                if en {
                                    "Welcome to"
                                } else {
                                    "ברוכים הבאים אל"
                                },
                                13.,
                                MUTED,
                            ))
                            .child(bold("R&A Studio Velocity", 24., TEXT)),
                        0.05,
                    ))
                    .child(
                        col().w_full().gap(px(8.)).children(
                            highlights
                                .into_iter()
                                .enumerate()
                                .map(|(i, (ic, he, eng))| {
                                    enter(
                                        row()
                                            .h(px(42.))
                                            .px(px(14.))
                                            .gap(px(10.))
                                            .justify_end()
                                            .bg(glass(FIELD, 0.74))
                                            .border_1()
                                            .border_color(paint(LINE))
                                            .rounded(px(13.))
                                            .child(label(if en { eng } else { he }, 13., TEXT))
                                            .child(icon(ic, 16., BLUE)),
                                        0.1 + i as f32 * 0.055,
                                    )
                                }),
                        ),
                    )
                    .child(
                        enter(
                            center()
                                .w_full()
                                .h(px(40.))
                                .rounded(px(10.))
                                .bg(paint(BLUE))
                                .child(bold(
                                    if en {
                                        "Get Started"
                                    } else {
                                        "התחל לעבוד"
                                    },
                                    14.,
                                    CANVAS,
                                )),
                            0.28,
                        )
                        .id("start-studio")
                        .cursor_pointer()
                        .hover(|d| d.opacity(0.88))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.finish_welcome();
                            cx.notify()
                        })),
                    ),
            )
    }
    pub fn new_card(&self, cx: &Context<Self>) -> Div {
        let names = ["לביצוע", "בתהליך", "הושלם"];
        let field = |i: usize| {
            row()
                .id(("choose-column", i))
                .justify_end()
                .px(px(10.))
                .h(px(28.))
                .gap(px(12.))
                .rounded(px(6.))
                .when(i == self.state.draft_column, |d| d.bg(glass(BLUE, 0.14)))
                .cursor_pointer()
                .hover(|d| d.bg(paint(BORDER)))
                .child(label(
                    names[i],
                    12.,
                    if i == self.state.draft_column {
                        BLUE
                    } else {
                        TEXT
                    },
                ))
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.state.draft_column = i;
                    s.state.column_menu = false;
                    cx.notify()
                }))
        };
        col()
            .relative()
            .p(px(16.))
            .gap(px(12.))
            .bg(paint(PANEL))
            .flex_shrink_0()
            .border_b_1()
            .border_color(paint(BORDER))
            .child(
                row()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        col()
                            .relative()
                            .child(
                                row()
                                    .id("card-column")
                                    .px(px(10.))
                                    .gap(px(14.))
                                    .h(px(28.))
                                    .rounded(px(7.))
                                    .border_1()
                                    .border_color(paint(BORDER))
                                    .bg(paint(FIELD))
                                    .cursor_pointer()
                                    .child(icon(
                                        if self.state.column_menu {
                                            glyph!("chevron-up")
                                        } else {
                                            glyph!("chevron-down")
                                        },
                                        12.,
                                        TEXT,
                                    ))
                                    .child(label(names[self.state.draft_column], 12., TEXT))
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.state.column_menu = !s.state.column_menu;
                                        cx.notify()
                                    })),
                            )
                            .when(self.state.column_menu, |d| {
                                d.child(deferred(
                                    popover()
                                        .absolute()
                                        .top(px(34.))
                                        .right_0()
                                        .w(px(116.))
                                        .children((0..3).map(field)),
                                ))
                            }),
                    )
                    .children([(true, "קוד"), (false, "פתק")].map(|(code, title)| {
                        let active = code == self.state.code;
                        chip(
                            if code {
                                glyph!("code-xml")
                            } else {
                                glyph!("file-code-2")
                            },
                            title,
                            false,
                        )
                        .id(title)
                        .h(px(28.))
                        .rounded(px(6.))
                        .when(active, |d| d.bg(paint(0x1d2937)).border_color(paint(BLUE)))
                        .cursor_pointer()
                        .hover(|d| d.border_color(paint(BLUE)))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.state.code = code;
                            cx.notify()
                        }))
                    })),
            )
            .child(self.input(Field::Title, "כותרת משימה או פתק...", cx))
            .child(self.input(
                Field::Body,
                if self.state.code {
                    "הדבק קטע קוד..."
                } else {
                    "כתוב הערה קצרה..."
                },
                cx,
            ))
            .child(
                row()
                    .gap(px(8.))
                    .mt(px(4.))
                    .child(
                        center()
                            .id("save-card")
                            .px(px(16.))
                            .h(px(32.))
                            .rounded(px(8.))
                            .bg(paint(BLUE))
                            .child(bold(
                                if self.live.editing.is_some() {
                                    "שמירה"
                                } else {
                                    "הוסף כרטיס"
                                },
                                12.,
                                CANVAS,
                            ))
                            .cursor_pointer()
                            .hover(|d| d.bg(paint(HOVER)))
                            .active(|d| d.opacity(0.8))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.save_card();
                                cx.notify()
                            })),
                    )
                    .child(self.action("cancel-card", "ביטול", cx, |s, _| {
                        s.composer = false;
                        s.state.input = None;
                        s.live.editing = None
                    })),
            )
    }
    // Update only the changed record, retaining optional fields from older clients.
    fn update_board(
        &mut self,
        op: impl FnOnce(&mut Vec<Value>, u64) -> Result<Value>,
    ) -> Result<()> {
        let store = &mut self.state.store;
        let mut data: Vec<Value> = match store.prefs.get(BOARD) {
            None => Vec::new(),
            Some(Value::String(s)) => serde_json::from_str(s)?,
            Some(v) => serde_json::from_value(v.clone())?,
        };
        ensure!(data.len() == store.cards.len(), "Invalid board");
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as u64;
        let changed = op(&mut data, now)?;
        let m = json!({"type":"BOARD_SYNC","timestamp":now,"action":"upsert","card":changed});
        ensure!(crate::engine::protocol::valid(&m), "כרטיס גדול מדי");
        store.put(BOARD, &serde_json::to_string(&data)?)?;
        self.send(m);
        Ok(())
    }
    pub fn save_card(&mut self) {
        let title = self.state.draft_title.trim().to_string();
        if title.is_empty() {
            self.state.status = "נדרשת כותרת".into();
            return;
        }
        let body = self.state.draft_body.trim().to_string();
        let author = self.state.name();
        let code = self.state.code;
        let column = ["todo", "in_progress", "done"][self.state.draft_column];
        let edited = self.live.editing.clone();

        let result = self.update_board(move |list, now| {
            let mut value = if let Some(id) = edited {
                let old = list
                    .iter_mut()
                    .find(|x| x["id"] == id)
                    .ok_or_else(|| anyhow::anyhow!("הכרטיס כבר לא קיים"))?;
                old.clone()
            } else {
                json!({"id":format!("card-{now}-{}",uuid::Uuid::new_v4()),"column":"todo"})
            };
            value["column"] = json!(column);
            value["title"] = json!(title);
            value["body"] = json!(body);
            value["author"] = json!(author);
            value["updatedAt"] = json!(now);
            value["kind"] = json!(if code { "code" } else { "note" });
            if code {
                value["language"] = json!("ts");
            } else if let Some(obj) = value.as_object_mut() {
                obj.remove("language");
            }
            if let Some(old) = list.iter_mut().find(|v| v["id"] == value["id"]) {
                *old = value.clone()
            } else {
                list.insert(0, value.clone())
            }
            Ok(value)
        });
        if let Err(e) = result {
            self.state.status = e.to_string();
            return;
        }
        self.live.editing = None;
        self.state.clear_card_history();
        self.state.draft_title.clear();
        self.state.draft_body.clear();
        self.state.input = None;
        self.composer = false;
    }
    pub fn card_columns(&self, cx: &Context<Self>) -> Div {
        let names = if crate::locale::english() {
            ["To do", "In progress", "Done"]
        } else {
            ["לביצוע", "בתהליך", "הושלם"]
        };
        let mut board = row().flex_1().min_h_0().p(px(16.)).gap(px(16.));
        for i in (0..3).rev() {
            let count = self
                .state
                .store
                .cards
                .iter()
                .filter(|c| {
                    matches!(
                        (&c.column, i),
                        (Column::Todo, 0) | (Column::InProgress, 1) | (Column::Done, 2)
                    )
                })
                .count();
            let mut column = panel()
                .id(("column", i))
                .h_full()
                .min_w_0()
                .flex_1()
                .p(px(12.))
                .gap(px(12.))
                .overflow_y_scroll()
                .on_drop(cx.listener(move |v, drag: &DragCard, _, cx| {
                    let result = v.update_board(|list, now| {
                        let item = list
                            .iter_mut()
                            .find(|e| e["id"] == drag.id)
                            .ok_or_else(|| anyhow::anyhow!("card"))?;
                        item["column"] = json!(["todo", "in_progress", "done"][i]);
                        item["updatedAt"] = json!(now);
                        Ok(item.clone())
                    });
                    if let Err(e) = result {
                        v.state.status = e.to_string()
                    }
                    cx.notify();
                }))
                .child(
                    row()
                        .gap(px(8.))
                        .child(mono(count.to_string(), 11., SUBTLE))
                        .child(div().flex_1())
                        .child(bold(names[i], 13., TEXT))
                        .child(dot([MUTED, BLUE, GREEN][i], 7.)),
                );
            for (index, card) in self.state.store.cards.iter().enumerate() {
                let target = match card.column {
                    Column::Todo => 0,
                    Column::InProgress => 1,
                    Column::Done => 2,
                };
                if target != i {
                    continue;
                }
                let drag = DragCard {
                    id: card.id.clone(),
                    title: card.title.clone(),
                };
                let id = card.id.clone();
                let edit = id.clone();
                column = column.child(
                    group()
                        .flex_shrink_0()
                        .id(("card", index))
                        .bg(paint(FIELD))
                        .cursor_pointer()
                        .child(bold(card.title.clone(), 13., TEXT).max_w_full().truncate())
                        .child(label(card.body.clone(), 12., MUTED).max_w_full().truncate())
                        .child(row().gap(px(4.)).child(self.copy(("copy",index),card.body.clone(),cx)).child(self.action(("edit-card",index),"עריכה",cx,move|s,_|{if let Some(c)=s.state.store.cards.iter().find(|c|c.id==edit){s.state.column_menu=false;s.state.draft_column=i;s.state.draft_title=c.title.clone();s.state.draft_body=c.body.clone();s.state.code=matches!(c.kind,crate::storage::Kind::Code);s.state.clear_card_history();s.live.editing=Some(edit.clone());s.composer=true;s.state.input=Some(Field::Title)}})).child(self.action(("delete-card",index),"מחיקה",cx,move|s,_|{s.record(json!({"type":"BOARD_SYNC","timestamp":crate::engine::protocol::now(),"action":"delete","cardId":id}));}))).on_drag(drag, |d, _, _, cx| cx.new(|_| d.clone())),
                );
            }
            if count == 0 {
                column = column.child(
                    center()
                        .h(px(96.))
                        .border_dashed()
                        .rounded(px(12.))
                        .border_1()
                        .border_color(paint(LINE))
                        .child(label("גרור כרטיסים לכאן", 12., SUBTLE)),
                )
            }
            board = board.child(column);
        }
        board
    }
}
