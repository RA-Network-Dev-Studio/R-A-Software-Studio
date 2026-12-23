pub(crate) mod payload;
mod uninstall;

use crate::ui::KeyboardControl;
use gpui::{prelude::*, *};
use payload::Options;
use std::{
    borrow::Cow,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

const PANEL: u32 = 0x14171c;
const BLUE: u32 = 0x58a6ff;
const TEXT: u32 = 0xecf0f6;
const MUTED: u32 = 0x96a2b2;
const BORDER: u32 = 0x303844;
const MARK: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/velocity-dark.png"
));

struct Wizard {
    step: usize,
    backwards: bool,
    grid: Entity<crate::ui::Grid>,
    en: bool,
    language_menu: bool,
    accepted: bool,
    destination: String,
    path_focused: bool,
    replace_path: bool,
    free_bytes: Option<u64>,
    desktop: bool,
    menu: bool,
    registration: bool,
    running: bool,
    percent: u8,
    done: Option<PathBuf>,
    launch: bool,
    error: Option<String>,
    focus: FocusHandle,
    logo: Arc<Image>,
    started: Instant,
}
fn button(id: &'static str, title: impl Into<SharedString>, primary: bool) -> Stateful<Div> {
    div()
        .id(id)
        .keyboard_control()
        .flex()
        .items_center()
        .justify_center()
        .px(px(16.))
        .h(px(36.))
        .rounded(px(8.))
        .bg(rgb(if primary { BLUE } else { 0x1a1e25 }))
        .border_1()
        .border_color(rgb(BORDER))
        .cursor_pointer()
        .hover(|d| d.opacity(0.83))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(if primary { 0x091523 } else { TEXT }))
        .child(title.into())
}
fn flag(en: bool) -> impl IntoElement {
    static ICONS: [std::sync::OnceLock<Arc<Image>>; 2] = [const { std::sync::OnceLock::new() }; 2];
    let image = ICONS[usize::from(en)].get_or_init(|| {
        let data: &[u8] = if en {
            include_bytes!("usa.svg")
        } else {
            include_bytes!("israel.svg")
        };
        Arc::new(Image::from_bytes(ImageFormat::Svg, data.to_vec()))
    });
    img(image.clone())
        .w(px(25.))
        .h(px(18.))
        .object_fit(ObjectFit::Contain)
}
fn glass() -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .p(px(16.))
        .rounded(px(14.))
        .relative()
        .bg(rgba(0x14171ca8))
        .border_1()
        .border_color(rgb(BORDER))
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(14.))
                .bg(crate::ui::frost()),
        )
}
impl Wizard {
    fn tr<'a>(&self, he: &'a str, en: &'a str) -> &'a str {
        if self.en { en } else { he }
    }
    fn free(&mut self) {
        self.free_bytes = payload::free(PathBuf::from(&self.destination).as_path());
    }
    fn check(
        &self,
        id: &'static str,
        title: &'static str,
        enabled: bool,
        event: impl Fn(&mut Self) + 'static,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let subtitle = match id {
            "desktop" => self.tr(
                "גישה ישירה מהשולחן לאחר ההתקנה.",
                "Open Velocity directly from your desktop.",
            ),
            "menu" => self.tr(
                "מוסיף את היישום לחיפוש ולתפריט התחלה.",
                "Find Velocity through Start and Windows search.",
            ),
            "registration" => self.tr(
                "מאפשר הסרה מאפליקציות מותקנות ומזהה את קיצורי הדרך.",
                "Enables removal from Installed Apps and uses the Velocity AppUserModelID.",
            ),
            _ => "",
        };
        crate::ui::row()
            .id(id)
            .keyboard_control()
            .w_full()
            .p(px(10.))
            .gap(px(10.))
            .rounded(px(9.))
            .when(!self.en, |d| d.flex_row_reverse())
            .border_1()
            .border_color(rgb(if enabled { 0x365472 } else { BORDER }))
            .bg(rgb(0x191e26))
            .hover(|d| d.bg(rgb(0x212e3d)).border_color(rgb(BLUE)))
            .cursor_pointer()
            .child(
                crate::ui::center()
                    .size(px(19.))
                    .rounded(px(5.))
                    .border_1()
                    .border_color(rgb(if enabled { BLUE } else { BORDER }))
                    .bg(rgb(if enabled { BLUE } else { 0x0d0f12 }))
                    .when(enabled, |d| {
                        d.child(crate::ui::icon(crate::ui::glyph!("check"), 13., 0x091523))
                    }),
            )
            .child(
                crate::ui::col()
                    .flex_1()
                    .min_w_0()
                    .child(if id == "registration" && !self.en {
                        crate::ui::row()
                            .justify_end()
                            .gap(px(5.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(div().text_left().child("Windows"))
                            .child("רישום ברשימת האפליקציות המותקנות של")
                    } else {
                        div().font_weight(FontWeight::SEMIBOLD).child(title)
                    })
                    .when(!subtitle.is_empty(), |d| {
                        d.child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(MUTED))
                                .child(self.prose(subtitle)),
                        )
                    }),
            )
            .on_click(cx.listener(move |s, _, _, cx| {
                event(s);
                cx.notify()
            }))
    }
    fn next(&mut self, cx: &mut Context<Self>) {
        if self.running {
            return;
        }
        if self.step == 5 {
            if let Some(app) = self.done.as_ref() {
                if self.launch
                    && let Err(e) = std::process::Command::new(app).spawn()
                {
                    self.error = Some(e.to_string());
                    cx.notify();
                    return;
                }
                cx.quit();
            } else {
                self.begin(cx);
            }
            return;
        }
        if self.step == 3 && !self.accepted {
            return;
        }
        self.backwards = false;
        self.step += 1;
        self.started = Instant::now();
        if self.step == 4 {
            self.free()
        }
        cx.notify();
    }
    fn begin(&mut self, cx: &mut Context<Self>) {
        if !self.accepted {
            return;
        }
        self.running = true;
        self.error = None;
        self.percent = 0;
        let options = Options {
            destination: PathBuf::from(self.destination.trim()),
            desktop: self.desktop,
            menu: self.menu,
            registration: self.registration,
        };
        let (send, rx) = async_channel::bounded(1);
        let job = cx.background_spawn(async move {
            let mut last = 255;
            payload::install(&options, |n| {
                if last != n {
                    let _ = send.force_send(n);
                    last = n;
                }
            })
        });
        cx.spawn(async move |this, cx| {
            while let Ok(n) = rx.recv().await {
                if this
                    .update(cx, |s, cx| {
                        s.percent = n;
                        cx.notify()
                    })
                    .is_err()
                {
                    break;
                }
            }
            let result = job.await;
            let _ = this.update(cx, |s, cx| {
                s.running = false;
                match result {
                    Ok(path) => {
                        s.percent = 100;
                        s.done = Some(path);
                    }
                    Err(e) => s.error = Some(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn stepper(&self, t: f32) -> Div {
        crate::ui::row()
            .gap(px(10.))
            .rounded_full()
            .px(px(12.))
            .py(px(5.))
            .bg(rgb(PANEL))
            .border_1()
            .border_color(rgb(BORDER))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(TEXT))
                    .child(format!("{} / 6", self.step + 1)),
            )
            .child(crate::ui::row().gap(px(4.)).children((0..6).map(|i| {
                div()
                    .h(px(5.))
                    .w(px(if i == self.step { 6. + 14. * t } else { 6. }))
                    .bg(rgb(if i <= self.step { BLUE } else { BORDER }))
                    .rounded_full()
            })))
    }
    fn prose(&self, text: &str) -> SharedString {
        if self.en {
            text.to_owned().into()
        } else {
            format!("\u{202b}{text}\u{202c}").into()
        }
    }
    fn detail(&self, text: &'static str, delay: f32) -> Div {
        let t = crate::ui::ease_out((self.started.elapsed().as_secs_f32() - delay) / 0.18);
        div()
            .relative()
            .top(px(4. * (1. - t)))
            .opacity(t)
            .text_size(px(13.))
            .text_color(rgb(MUTED))
            .whitespace_normal()
            .child(self.prose(text))
    }
    fn page(&self, cx: &Context<Self>) -> Div {
        match self.step {
            0 => {
                let lang = |en, id| {
                    div()
                        .id(id)
        .keyboard_control()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .h(px(36.))
                        .px(px(12.))
                        .rounded(px(7.))
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(0x253142)))
                        .child(flag(en))
                        .child(if en { "English" } else { "עברית" })
                };
                glass()
                    .w(px(350.))
                    .mx_auto()
                    .mt(px(48.))
                    .child(div().font_weight(FontWeight::BOLD).child(self.tr("בחרו את שפת ההתקנה", "Choose your installation language")))
                    .child(self.detail(self.tr("השפה תוחל על כל שלבי ההתקנה.", "Your selection applies to every setup step."), 0.05))
                    .child(div().text_size(px(12.)).text_color(rgb(BLUE)).child(self.tr("Welcome to Velocity", "ברוכים הבאים")),)
                    .child(
                        lang(self.en, "language")
                            .w_full()
                            .bg(rgb(0x1a1e25))
                            .child(div().flex_1())
                            .child("⌄")
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.language_menu = !s.language_menu;
                                cx.notify()
                            })),
                    )
                    .when(self.language_menu, |d| {
                        d.child(glass().p(px(4.)).children([false, true].map(|en| {
                            lang(en, if en { "en" } else { "he" }).on_click(cx.listener(
                                move |s, _, _, cx| {
                                    s.en = en;
                                    s.language_menu = false;
                                    cx.notify()
                                },
                            ))
                        })))
                    })
            }
            1 => glass()
                .items_center()
                .py(px(44.))
                .child(
                    div()
                        .size(px(105.))
                        .relative()
                        .top(px(10. * (1. - crate::ui::ease_out(self.started.elapsed().as_secs_f32() / 0.38))))
                        .rounded(px(24.))
                        .shadow(vec![BoxShadow {
                            inset: false,
                            color: rgba(0x5b9bd55c).into(),
                            offset: point(px(0.), px(0.)),
                            blur_radius: px(30. + 28. * crate::ui::ease_out(self.started.elapsed().as_secs_f32() / 0.42)),
                            spread_radius: px(5.),
                        }])
                        .child(img(self.logo.clone()).size_full()),
                )
                .child(
                    div()
                        .text_size(px(28.))
                        .font_weight(FontWeight::BOLD).child("R&A Studio Velocity"),
                )
                .child(crate::ui::row().gap(px(5.)).when(!self.en, |d|d.flex_row_reverse())
                    .child(self.tr("תודה שהורדתם את", "Thank you for downloading"))
                    .child(div().text_left().child("R&A Studio Velocity")))
                .child(self.detail(self.tr("סביבת עבודה מהירה, עם הצפנת נתונים מקומית וגישה ישירה לכלים ולקול.", "A responsive native workspace with encrypted local data and integrated collaboration."), 0.08))
                .child(crate::ui::row().gap(px(8.)).children(["Rust + GPUI","25–35 MB", "AES-256-GCM"].map(|t|
                    div().px(px(10.)).py(px(5.)).rounded_full().bg(rgba(0x58a6ff1c)).text_color(rgb(BLUE)).child(t)
                ))),
            2 => {
                let labels = [
                    self.tr("זיכרון במנוחה","Idle memory"), self.tr("מסך שיחה","Voice screen"),
                    self.tr("מעבד במנוחה","Idle CPU"),self.tr("עלייה קרה","Cold start"),
                ];
                let native = ["25–35 MB", "≈28 MB", "< 0.05%", self.tr("יעד של פחות משנייה","Sub-second target")];
                let alpha = ["250+ MB", "320+ MB", "—",self.tr("מספר שניות","Several seconds")];
                let elapsed = self.started.elapsed().as_secs_f32();
                let card = |name: &'static str, values: [&'static str;4], velocity| {
                    let color = rgb(if velocity {BLUE} else {MUTED});
                    glass().flex_1().min_w_0()
                        .border_color(rgb(if velocity {0x365472} else {BORDER}))
                        .child(div().font_weight(FontWeight::BOLD).text_color(color).text_left().child(name))
                        .children(labels.into_iter().zip(values).enumerate().map(|(i,(label,value))| {
                            let t = crate::ui::ease_out((elapsed - 0.04 * i as f32) / 0.26);
                            let ratio = if velocity { [0.14,0.09,0.0,0.0][i] } else if i<2 {1.} else {0.};
                            crate::ui::col().gap(px(5.)).opacity(t).relative().top(px(5.*(1.-t)))
                                .child(crate::ui::row().justify_between().when(!self.en, |d|d.flex_row_reverse())
                                    .child(div().text_size(px(12.)).text_color(rgb(MUTED)).child(label))
                                    .child(div().text_left().font_weight(FontWeight::SEMIBOLD).child(value)))
                                .when(i<2, |d| d.child(div().h(px(5.)).rounded_full().bg(rgb(0x26313d))
                                    .child(div().h_full().w(relative(ratio*t)).rounded_full().bg(color))))
                        }))
                };
                crate::ui::col().gap(px(16.))
                  .child(crate::ui::row().items_start().gap(px(12.)).when(!self.en, |d|d.flex_row_reverse())
                    .child(card("Velocity · Rust + GPUI",native,true))
                    .child(card("Electron Alpha",alpha,false)))
                  .child(self.detail(self.tr("נתוני האלפא משוערים. זיכרון מסך השיחה נמדד ללא שיחה פעילה. זמן האתחול ועומס המעבד הם יעדים.", "Alpha figures are estimates. Voice memory was sampled with the call view open. Startup time and idle CPU are targets."),0.16))
            }
            3 => {
                glass()
                    .child(self.detail(self.tr("קראו את הרישיון ואת זכויות המותג לפני המשך ההתקנה.", "Review the software license and brand rights before continuing."), 0.06))
                    .child(div().text_left().child("© 2026 R&A Network Dev Studio"))
                    .child(
                        div()
                            .id("terms")
                            .h(px(198.))
                            .overflow_y_scroll()
                            .text_left()
                            .p(px(10.))
                            .bg(rgb(0x0d0f12))
                            .child(div().font_weight(FontWeight::BOLD).child("Software license"))
                            .child(div().whitespace_normal().child(include_str!(concat!(
                                env!("CARGO_MANIFEST_DIR"),
                                "/LICENSE"
                            ))))
                            .child(div().mt(px(16.)).font_weight(FontWeight::BOLD).child("Brand and media rights"))
                            .child(div().whitespace_normal().child(include_str!(
                                concat!(
                                    env!("CARGO_MANIFEST_DIR"),
                                    "/TRADEMARKS_AND_MEDIA_RIGHTS.md"
                                )
                            ))),
                    )
                    .child(self.check(
                        "terms-check",
                        self.tr("אני מאשר/ת את תנאי השימוש", "I accept the Terms of Use"),
                        self.accepted,
                        |s| s.accepted = !s.accepted,
                        cx,
                    ))
            }
            4 => glass()
                .child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .items_center()
                        .child(
                            div()
                                .id("path").keyboard_control()
                                .on_key_down(cx.listener(|s, _, _, _| s.path_focused = true))
                                .flex_1()
                                .min_w_0()
                                .h(px(36.))
                                .px(px(8.))
                                .rounded(px(7.))
                                .bg(rgb(0x0d0f12))
                                .border_1()
                                .border_color(rgb(if self.path_focused { BLUE } else { BORDER }))
                                .cursor_text()
                                .text_left()
                                .font_family("Consolas")
                                .truncate()
                                .child(self.destination.clone())
                                .on_click(cx.listener(|s, _, w, cx| {
                                    s.path_focused = true;
                                    w.focus(&s.focus, cx);
                                    cx.notify()
                                })),
                        )
                        .child(button("browse", self.tr("עיון", "Browse"), false).on_click(
                            cx.listener(|s, _, _, cx| {
                                let current = PathBuf::from(&s.destination);
                                cx.spawn(async move |this, cx| {
                                    let dialog = rfd::AsyncFileDialog::new().set_directory(current);
                                    if let Some(path) = dialog.pick_folder().await {
                                        let _ = this.update(cx, |s, cx| {
                                            s.destination = path.path().display().to_string();
                                            s.free();
                                            cx.notify()
                                        });
                                    }
                                })
                                .detach();
                            }),
                        )),
                )
                .child(crate::ui::row().gap(px(9.)).when(!self.en, |d|d.flex_row_reverse())
                    .child(self.prose(self.tr("שטח פנוי בדיסק:", "Available disk space:")))
                    .child(div().text_left().text_color(rgb(BLUE)).child(self.free_bytes.map_or("—".into(), |n| format!("{:.1} GiB", n as f64 / (1u64 << 30) as f64))))
                    .child(self.tr("נדרשים", "Required"))
                    .child(div().text_left().text_color(rgb(MUTED)).child("100 MiB")))
                .child(self.check(
                    "desktop",
                    self.tr("קיצור דרך בשולחן העבודה", "Desktop shortcut"),
                    self.desktop,
                    |s| s.desktop = !s.desktop,
                    cx,
                ))
                .child(self.check(
                    "menu",
                    self.tr("קיצור דרך בתפריט התחלה", "Start menu shortcut"),
                    self.menu,
                    |s| s.menu = !s.menu,
                    cx,
                ))
                .child(self.check(
                    "registration",
                    self.tr(
                        "רישום ברשימת האפליקציות המותקנות של \u{2066}Windows\u{2069}",
                        "Register in Windows Apps & Features",
                    ),
                    self.registration,
                    |s| s.registration = !s.registration,
                    cx,
                )),
            _ => glass()
                .child(self.detail(self.tr("הקבצים נכתבים לנתיב שבחרתם ומאומתים לפני השלמת ההתקנה.", "Files are written to your selected folder and checked before setup finishes."), 0.06))
                .child(self.prose(&format!(
                    "{}  \u{2066}{}%\u{2069}",
                    if self.done.is_some() {
                        self.tr("ההתקנה הושלמה", "Installation complete")
                    } else if self.running {
                        match self.percent {
                            0..=84 => self.tr("מחלץ קובצי מערכת…", "Extracting application files…"),
                            85..=93 => self.tr("מאמת שלמות באמצעות \u{2066}SHA-256\u{2069}…", "Verifying SHA-256 integrity…"),
                            _ => self.tr("מגדיר קיצורי דרך ורישום…", "Creating shortcuts and registration…"),
                        }
                    } else {
                        self.tr("מוכן להתקנה", "Ready to install")
                    },
                    self.percent
                )))
                .child(
                    div().h(px(10.)).rounded_full().bg(rgb(0x253142)).child(
                        div()
                            .h_full()
                            .w(relative(f32::from(self.percent) / 100.))
                            .rounded_full()
                            .relative()
                            .overflow_hidden()
                            .bg(rgb(BLUE))
                            .when(self.running, |d| d.child(
                                div().absolute().h_full().w(px(42.))
                                    .left(relative((self.started.elapsed().as_secs_f32() * 0.9).fract()))
                                    .rounded_full().bg(rgba(0xffffff50))
                            )),
                    ),
                )
                .when(self.done.is_some(), |d| {
                    d.child(self.check(
                        "launch",
                        self.tr(
                            "הפעל את \u{2066}R&A Studio Velocity\u{2069} כעת",
                            "Launch R&A Studio Velocity now",
                        ),
                        self.launch,
                        |s| s.launch = !s.launch,
                        cx,
                    ))
                }),
        }
    }
}
impl Render for Wizard {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let progress = crate::ui::ease_out(self.started.elapsed().as_secs_f32() / 0.18);
        if self.running || progress < 1. || self.started.elapsed() < Duration::from_millis(420) {
            w.request_animation_frame()
        }
        let heading = [
            self.tr("בחירת שפה", "Language"),
            self.tr("ברוכים הבאים", "Welcome"),
            self.tr("השוואת ביצועים", "Performance"),
            self.tr("תנאי שימוש וזכויות", "Terms and rights"),
            self.tr("אפשרויות התקנה", "Installation options"),
            self.tr("התקנה", "Installation"),
        ][self.step];
        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(0x0d0f12))
            .text_color(rgb(TEXT))
            .font_family("Heebo")
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(14.))
            .relative()
            .child(self.grid.clone().cached(StyleRefinement::default().absolute().inset_0().size_full()))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|s, ev: &KeyDownEvent, window, cx| {
                if ev.keystroke.key == "tab" {
                    s.path_focused = false;
                    if ev.keystroke.modifiers.shift { window.focus_prev(cx); } else { window.focus_next(cx); }
                    cx.stop_propagation();
                    cx.notify();
                    return;
                }
                if ev.keystroke.key == "escape" && !s.path_focused && !s.running { cx.quit(); return; }
                if !s.path_focused || s.step != 4 {
                    return;
                }
                let k = &ev.keystroke;
                match (k.modifiers.control, k.key.as_str()) {
                    (true, "a") => s.replace_path = true,
                    (true, "v") => {
                        if let Some(text) = cx.read_from_clipboard().and_then(|p| p.text()) {
                            if s.replace_path {
                                s.destination.clear();
                            }
                            s.destination.push_str(
                                &text
                                    .chars()
                                    .filter(|c| !c.is_control())
                                    .take(1024)
                                    .collect::<String>(),
                            );
                            s.replace_path = false;
                        }
                    }
                    (false, "backspace") => {
                        if s.replace_path {
                            s.destination.clear();
                            s.replace_path = false;
                        } else {
                            s.destination.pop();
                        }
                    }
                    (false, "enter" | "escape") => {
                        s.path_focused = false;
                        s.free();
                    }
                    (false, _) => {
                        if let Some(text) = &k.key_char
                            && !text.chars().any(char::is_control)
                            && s.destination.len() < 1024
                        {
                            if s.replace_path {
                                s.destination.clear();
                                s.replace_path = false;
                            }
                            s.destination.push_str(text);
                        }
                    }
                    _ => {}
                }
                cx.notify();
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(42.))
                    .px(px(12.))
                    .bg(rgb(PANEL))
                    .child(
                        div()
                            .flex_1()
                            .h_full()
                            .flex()
                            .items_center()
                            .window_control_area(WindowControlArea::Drag)
                            .child("R&A Studio Velocity"),
                    )
                    .child(crate::ui::row().gap(px(6.))
                        .child(button("minimize", "−", false).h(px(28.)).on_click(|_,w,_| {
                            if let Some(hwnd) = crate::audit::handle(w) {
                                // SAFETY: HWND is borrowed from this live installer window.
                                unsafe { windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow(hwnd as _, windows_sys::Win32::UI::WindowsAndMessaging::SW_MINIMIZE); }
                            }
                        }))
                        .child(button("close", "×", false).h(px(28.)).on_click(cx.listener(|s,_,_,cx| {
                            if !s.running { cx.quit(); }
                        }))))
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .p(px(24.))
                    .gap(px(16.))
                    .when(!self.en, |d| d.text_right())
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .when(!self.en, |d| d.flex_row_reverse())
                            .text_size(px(19.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(heading)
                            .child(self.stepper(progress)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .relative()
                            .left(px(16. * (1. - progress) * if self.en == self.backwards { -1. } else { 1. }))
                            .opacity(progress)
                            .px(px(7. * (1. - progress)))
                            .child(self.page(cx)),
                    )
                    .when_some(self.error.as_ref(), |d, e| {
                        d.child(div().text_color(rgb(0xf87171)).child(e.clone()))
                    })
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .when(!self.en, |d| d.flex_row_reverse())
                            .child(
                                button(
                                    "back",
                                    if self.step == 0 {
                                        self.tr("ביטול", "Cancel")
                                    } else {
                                        self.tr("חזרה", "Back")
                                    },
                                    false,
                                )
                                .when(self.running || self.done.is_some(), |d| d.opacity(0.4))
                                .on_click(cx.listener(
                                    |s, _, _, cx| {
                                        if s.running || s.done.is_some() {
                                            return;
                                        }
                                        if s.step == 0 {
                                            cx.quit()
                                        } else {
                                            s.backwards = true;
                                            s.step -= 1;
                                            s.started = Instant::now();
                                            cx.notify()
                                        }
                                    },
                                )),
                            )
                            .child(
                                button(
                                    "next",
                                    if self.done.is_some() {
                                        self.tr("סיום", "Finish")
                                    } else if self.step == 5 {
                                        self.tr("התקנה", "Install")
                                    } else {
                                        self.tr("הבא", "Next")
                                    },
                                    true,
                                )
                                .when(self.running || (self.step == 3 && !self.accepted), |d| {
                                    d.opacity(0.5)
                                })
                                .on_click(cx.listener(|s, _, _, cx| s.next(cx))),
                            ),
                    ),
            )
    }
}
pub fn run() {
    use windows::Win32::UI::Shell::FOLDERID_LocalAppData;
    let destination = payload::registered_destination().unwrap_or_else(|| {
        payload::known(&FOLDERID_LocalAppData)
            .unwrap_or_default()
            .join("R&A Studio Velocity")
    });
    gpui_platform::application().run(move |cx| {
        let _ = cx
            .text_system()
            .add_fonts(vec![Cow::Borrowed(include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/assets/Heebo.ttf"
            )))]);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let bounds = Bounds::centered(None, size(px(715.), px(570.)), cx);
        let window = cx.open_window(
            WindowOptions {
                titlebar: Some(TitlebarOptions {
                    appears_transparent: true,
                    ..Default::default()
                }),
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                is_resizable: false,
                ..Default::default()
            },
            move |w, cx| {
                let focus = cx.focus_handle();
                w.focus(&focus, cx);
                let grid = cx.new(|_| crate::ui::Grid);
                cx.new(|_| Wizard {
                    step: 0,
                    backwards: false,
                    grid,
                    en: false,
                    language_menu: false,
                    accepted: false,
                    destination: destination.display().to_string(),
                    path_focused: false,
                    replace_path: false,
                    free_bytes: None,
                    desktop: false,
                    menu: true,
                    registration: true,
                    running: false,
                    percent: 0,
                    done: None,
                    launch: true,
                    error: None,
                    focus,
                    logo: Arc::new(Image::from_bytes(ImageFormat::Png, MARK.to_vec())),
                    started: Instant::now(),
                })
            },
        );
        cx.spawn(async move |cx| {
            if window.await.is_err() {
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    });
}
