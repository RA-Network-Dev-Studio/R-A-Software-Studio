#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod payload;

use gpui::{prelude::*, *};
use payload::Options;
use std::{
    borrow::Cow,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

const PANEL: u32 = 0x14171c;
const BLUE: u32 = 0x5b9bd5;
const TEXT: u32 = 0xecf0f6;
const MUTED: u32 = 0x96a2b2;
const BORDER: u32 = 0x303844;
const MARK: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/branding/ra-velocity-dark.png"
));

struct Wizard {
    step: usize,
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
        .bg(rgba(0x14171cf4))
        .border_1()
        .border_color(rgb(BORDER))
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
        button(
            id,
            format!("{}  {title}", if enabled { "☑" } else { "☐" }),
            false,
        )
        .justify_start()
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
    fn page(&self, cx: &Context<Self>) -> Div {
        match self.step {
            0 => {
                let lang = |en, id| {
                    div()
                        .id(id)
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
                    .child(self.tr("בחרו את שפת ההתקנה", "Choose your installation language"))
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
                        .rounded(px(24.))
                        .shadow(vec![BoxShadow {
                            inset: false,
                            color: rgba(0x5b9bd55c).into(),
                            offset: point(px(0.), px(0.)),
                            blur_radius: px(58.),
                            spread_radius: px(5.),
                        }])
                        .child(img(self.logo.clone()).size_full()),
                )
                .child(
                    div()
                        .text_size(px(28.))
                        .font_weight(FontWeight::BOLD)
                        .child("R&A Studio Velocity"),
                )
                .child(self.tr(
                    "תודה שהורדתם את R&A Studio Velocity",
                    "Thank you for downloading R&A Studio Velocity",
                )),
            2 => glass()
                .children(
                    [
                        (
                            self.tr("זיכרון במנוחה", "Idle RAM"),
                            "25–35 MB",
                            "250+ MB",
                            0.12,
                        ),
                        (
                            self.tr("מסך שיחה", "Voice screen"),
                            "≈28 MB",
                            "320+ MB",
                            0.09,
                        ),
                        (self.tr("מעבד במנוחה", "Idle CPU"), "≈0.03%", "—", 0.22),
                        (
                            self.tr("זמן עלייה", "Startup"),
                            self.tr("יעד של פחות משנייה", "Sub-second target"),
                            self.tr("מספר שניות", "Several seconds"),
                            0.28,
                        ),
                    ]
                    .into_iter()
                    .map(|(name, native, alpha, bar)| {
                        let t = (self.started.elapsed().as_secs_f32() / 0.42).clamp(0., 1.);
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .child(name)
                                    .child(format!("Velocity   {native}    /    Alpha   {alpha}")),
                            )
                            .child(
                                div().h(px(6.)).bg(rgb(0x26313d)).rounded_full().child(
                                    div()
                                        .h_full()
                                        .w(relative(bar * (1. - (1. - t).powi(3))))
                                        .bg(rgb(BLUE))
                                        .rounded_full(),
                                ),
                            )
                    }),
                )
                .child(div().text_color(rgb(MUTED)).child(self.tr(
                    "אומדני Alpha. מדידת מסך שיחה בוצעה ללא שיחה פעילה.",
                    "Alpha estimates. Voice-screen measurements were taken without an active call.",
                ))),
            3 => {
                glass()
                    .child(
                        div()
                            .id("terms")
                            .h(px(246.))
                            .overflow_y_scroll()
                            .p(px(10.))
                            .bg(rgb(0x0d0f12))
                            .child(div().whitespace_normal().child(include_str!(concat!(
                                env!("CARGO_MANIFEST_DIR"),
                                "/LICENSE"
                            ))))
                            .child(div().whitespace_normal().mt(px(16.)).child(include_str!(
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
                                .id("path")
                                .flex_1()
                                .min_w_0()
                                .h(px(36.))
                                .px(px(8.))
                                .rounded(px(7.))
                                .bg(rgb(0x0d0f12))
                                .border_1()
                                .border_color(rgb(if self.path_focused { BLUE } else { BORDER }))
                                .cursor_text()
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
                .child(format!(
                    "{}  {}",
                    self.tr("שטח פנוי", "Available space"),
                    self.free_bytes.map_or("—".into(), |n| format!(
                        "{:.1} GiB",
                        n as f64 / (1u64 << 30) as f64
                    ))
                ))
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
                        "רישום ברשימת האפליקציות של Windows",
                        "Register in Windows Apps & Features",
                    ),
                    self.registration,
                    |s| s.registration = !s.registration,
                    cx,
                )),
            _ => glass()
                .child(format!(
                    "{}  {}%",
                    if self.done.is_some() {
                        self.tr("ההתקנה הושלמה", "Installation complete")
                    } else if self.running {
                        self.tr("מחלץ ומאמת קבצים", "Extracting and verifying files")
                    } else {
                        self.tr("מוכן להתקנה", "Ready to install")
                    },
                    self.percent
                ))
                .child(
                    div().h(px(10.)).rounded_full().bg(rgb(0x253142)).child(
                        div()
                            .h_full()
                            .w(relative(f32::from(self.percent) / 100.))
                            .rounded_full()
                            .bg(rgb(BLUE)),
                    ),
                )
                .when(self.done.is_some(), |d| {
                    d.child(self.check(
                        "launch",
                        self.tr(
                            "הפעל את R&A Studio Velocity כעת",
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
        let progress = (self.started.elapsed().as_secs_f32() / 0.24).min(1.);
        if progress < 1. || (self.step == 2 && self.started.elapsed() < Duration::from_millis(420))
        {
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
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|s, ev: &KeyDownEvent, _, cx| {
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
                    .child(button("close", "×", false).h(px(28.)).on_click(cx.listener(
                        |s, _, _, cx| {
                            if !s.running {
                                cx.quit()
                            }
                        },
                    ))),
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
                            .child(heading)
                            .child(format!("{} / 6", self.step + 1)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .relative()
                            .top(px(7. * (1. - progress)))
                            .opacity(1. - (1. - progress).powi(3))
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
fn main() {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref().is_some_and(|s| s == "--pack") {
        let status = args.next().zip(args.next()).is_some_and(|(input, output)| {
            payload::pack(
                PathBuf::from(input).as_path(),
                PathBuf::from(output).as_path(),
            )
            .is_ok()
        });
        std::process::exit(i32::from(!status));
    }
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--verify-payload")
    {
        std::process::exit(i32::from(payload::verify().is_err()));
    }
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--uninstall")
    {
        if payload::uninstall().is_err() {
            std::process::exit(1);
        }
        return;
    }
    use windows::Win32::UI::Shell::FOLDERID_LocalAppData;
    let destination = payload::known(&FOLDERID_LocalAppData)
        .unwrap_or_default()
        .join("R&A Studio Velocity");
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
                cx.new(|_| Wizard {
                    step: 0,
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
