//! NSIS launches the same release payload in a dedicated mode before any install writes.
//! Only an explicit Continue returns the private hand-off code 42.
use crate::ui::*;
use gpui::{prelude::*, *};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

struct Intro {
    started: Instant,
    accepted: Arc<AtomicBool>,
    mark: Arc<Image>,
    en: bool,
}
impl Render for Intro {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let seconds = self.started.elapsed().as_secs_f32();
        if seconds < 0.68 {
            w.request_animation_frame();
        }
        let enter = |d: Div, delay: f32| {
            let t = ease_out((seconds - delay) / 0.32);
            d.relative().top(px(10. * (1. - t))).opacity(t)
        };
        let en = self.en;
        let tr = |he: &'static str, eng: &'static str| if en { eng } else { he };
        let items = [
            (tr("זיכרון במנוחה", "Idle memory"), "250+ MB", "≈26 MiB"),
            (tr("מסך שיחה", "Voice screen"), "320+ MB", "≈28 MiB"),
            (tr("מעבד במנוחה", "Idle CPU"), "—", "≈0.04–0.08%"),
            (
                tr("הפעלה מחדש", "Restart"),
                tr("מספר שניות", "Several seconds"),
                tr("יעד של פחות משנייה", "Sub-second target"),
            ),
        ];
        let line = |a: &'static str, b: &'static str, c: &'static str, head: bool| {
            row()
                .h(px(45.))
                .px(px(18.))
                .border_b_1()
                .border_color(paint(LINE))
                .child(label(a, 13., MUTED).w(px(174.)))
                .child(label(b, 13., if head { TEXT } else { MUTED }).w(px(166.)))
                .child(bold(c, 13., if head { TEXT } else { HOVER }))
        };
        let mut table = panel().child(
            line(
                tr("מדד", "Metric"),
                "Electron Alpha",
                "Velocity · Rust",
                true,
            )
            .bg(paint(FIELD)),
        );
        for (i, (a, b, c)) in items.into_iter().enumerate() {
            table = table.child(enter(line(a, b, c, false), 0.09 + i as f32 * 0.05));
        }
        col()
            .size_full()
            .bg(paint(CANVAS))
            .font_family("Heebo")
            .p(px(30.))
            .gap(px(17.))
            .child(enter(
                row()
                    .gap(px(16.))
                    .child(
                        img(self.mark.clone())
                            .size(px(70.))
                            .object_fit(ObjectFit::Contain),
                    )
                    .child(
                        col()
                            .gap(px(3.))
                            .child(bold("R&A Studio Velocity", 24., TEXT))
                            .child(label("Windows x64   /   Rust + GPUI", 13., MUTED)),
                    )
                    .child(div().flex_1())
                    .child(brand_version()),
                0.,
            ))
            .child(
                row()
                    .justify_between()
                    .child(label(
                        tr(
                            "כ־90% פחות זיכרון במנוחה לפי אומדני ההשוואה",
                            "About 90% less idle memory by comparison estimates",
                        ),
                        14.,
                        TEXT,
                    ))
                    .child(
                        label(tr("English", "עברית"), 13., HOVER)
                            .id("lang")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.en = !this.en;
                                cx.notify()
                            })),
                    ),
            )
            .child(table)
            .child(enter(
                col()
                    .gap(px(4.))
                    .when(!en, |d| d.items_end())
                    .child(label(
                        tr(
                            "נתוני אלפא משוערים. נתוני הבטא נמדדו ללא שיחה פעילה.",
                            "Alpha estimates. Beta private memory measured without a live call.",
                        ),
                        12.,
                        MUTED,
                    ))
                    .child(label(
                        tr(
                            "התקנה נפרדת במחשב זה. גרסת האלפא נשארת מותקנת.",
                            "Side-by-side installation. Your Alpha installation stays in place.",
                        ),
                        13.,
                        TEXT,
                    )),
                0.24,
            ))
            .child(div().flex_1())
            .child(enter(
                row()
                    .justify_between()
                    .child(
                        label(tr("ביטול", "Cancel"), 14., MUTED)
                            .id("cancel")
                            .cursor_pointer()
                            .on_click(|_, _, cx| cx.quit()),
                    )
                    .child(
                        center()
                            .rounded(px(9.))
                            .h(px(40.))
                            .px(px(24.))
                            .bg(paint(BLUE))
                            .child(bold(tr("המשך להתקנה", "Continue to setup"), 14., CANVAS))
                            .id("install")
                            .cursor_pointer()
                            .hover(|s| s.bg(paint(HOVER)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.accepted.store(true, Ordering::Release);
                                cx.quit()
                            })),
                    ),
                0.29,
            ))
    }
}
pub fn run() -> ! {
    let accepted = Arc::new(AtomicBool::new(false));
    let flag = accepted.clone();
    gpui_platform::application().run(move |cx: &mut App| {
        let _ = cx
            .text_system()
            .add_fonts(vec![std::borrow::Cow::Borrowed(include_bytes!(
                "../assets/Heebo.ttf"
            ))]);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let bounds = Bounds::centered(None, size(px(650.), px(570.)), cx);
        let opened = cx.open_window(
            WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some("R&A Studio Velocity · Installer".into()),
                    ..Default::default()
                }),
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                is_resizable: false,
                ..Default::default()
            },
            move |_, cx| {
                cx.new(|_| Intro {
                    started: Instant::now(),
                    accepted: flag,
                    en: false,
                    mark: Arc::new(Image::from_bytes(
                        ImageFormat::Png,
                        include_bytes!("../assets/velocity-dark.png").to_vec(),
                    )),
                })
            },
        );
        cx.spawn(async move |cx| {
            if opened.await.is_err() {
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    });
    std::process::exit(if accepted.load(Ordering::Acquire) {
        42
    } else {
        1
    })
}
