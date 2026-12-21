use super::*;
use crate::locale::english;
fn tr(he: &'static str, en: &'static str) -> &'static str {
    if english() { en } else { he }
}
fn align() -> Div {
    col().items_end().when(english(), |d| d.items_start())
}
fn hint(s: &'static str) -> Div {
    label(s, 11.5, MUTED)
        .whitespace_normal()
        .when(!english(), |d| d.text_right())
}
fn message(e: Error) -> &'static str {
    match e {
        Error::Setup => tr(
            "ממסר המשוב אינו מוגדר בגרסה זו.",
            "Feedback relay is not configured for this build.",
        ),
        Error::Offline => tr(
            "אין חיבור לשירות או שזמן ההמתנה חלף. בדקו את החיבור.",
            "Service unavailable or timed out. Check your connection.",
        ),
        Error::Limited => tr(
            "נשלחו יותר מדי פניות. נסו שוב בעוד זמן קצר.",
            "Rate limited. Please try again later.",
        ),
        Error::Invalid => tr(
            "יש לבחור קובץ תמונה או וידאו מקומי בפורמט נתמך.",
            "Choose a supported local image or video.",
        ),
        Error::TooLarge => tr(
            "קובץ בודד חורג מהמגבלה של 10 MiB.",
            "A file exceeds 10 MiB.",
        ),
        Error::TooMany => tr("אפשר לצרף עד 10 קבצים.", "You can attach up to 10 files."),
        Error::Total => tr(
            "הבקשה כולל הטקסט והקבצים חורגת מ־25 MiB. הסירו קובץ.",
            "The full request exceeds 25 MiB. Remove an attachment.",
        ),
        Error::Changed => tr(
            "הקובץ השתנה או הוסר. בחרו אותו מחדש.",
            "A file changed or was removed. Select it again.",
        ),
        Error::Missing => tr(
            "יש להזין כותרת ותיאור.",
            "Enter both a title and a description.",
        ),
        Error::Rejected => tr(
            "השירות דחה את הפנייה. בדקו את התוכן והקבצים.",
            "The service rejected this report. Review the content and files.",
        ),
        Error::Busy => tr(
            "מנוע השליחה אינו זמין. סגרו ופתחו מחדש את הטופס.",
            "Delivery is unavailable. Reopen this form.",
        ),
        Error::Length => tr("הגעת למגבלת התווים בשדה.", "Character limit reached."),
    }
}
impl Studio {
    pub(crate) fn feedback_button(&self, cx: &Context<Self>) -> Stateful<Div> {
        center()
            .id("feedback-open")
            .size(px(21.))
            .rounded(px(4.))
            .border_1()
            .border_color(paint(BORDER))
            .bg(paint(FIELD))
            .cursor_pointer()
            .hover(|d| d.bg(paint(BORDER)).border_color(paint(ACTIVE)))
            .active(|d| d.opacity(0.76))
            .child(icon(glyph!("bug"), 14., BLUE))
            .on_click(cx.listener(|s, _, _, cx| s.open_feedback(cx)))
    }
}
impl Feedback {
    fn picker(&self, cx: &Context<Studio>) -> Div {
        let mut choices = col().gap(px(10.)).p(px(20.)).child(
            hint(tr(
                "בחרו את סוג הפנייה לצוות הסטודיו",
                "Select a category for your message to the Studio team.",
            ))
            .mb(px(4.)),
        );
        for (i, (c, tip)) in [
            (
                Category::Bug,
                tr(
                    "דיווח על תקלה, קריסה או התנהגות לא תקינה בתוכנה",
                    "Report an error, crash or unexpected behavior",
                ),
            ),
            (
                Category::Feature,
                tr(
                    "רעיון לכלי חדש או שיפור חוויית העבודה",
                    "Suggest a tool or an improvement to your workflow",
                ),
            ),
            (
                Category::Other,
                tr(
                    "כל פנייה, שאלה או הערה כללית לצוות",
                    "Ask a question or share general feedback",
                ),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let color = c.color();
            choices = choices.child(
                row()
                    .id(("feedback-option", i))
                    .p(px(14.))
                    .rounded(px(12.))
                    .gap(px(12.))
                    .bg(glass(FIELD, 0.85))
                    .border_1()
                    .border_color(paint(BORDER))
                    .cursor_pointer()
                    .hover(move |d| d.border_color(glass(color, 0.62)).bg(glass(color, 0.08)))
                    .active(|d| d.opacity(0.75))
                    .child(icon(
                        if english() {
                            glyph!("arrow-right")
                        } else {
                            glyph!("arrow-left")
                        },
                        15.,
                        MUTED,
                    ))
                    .child(
                        align()
                            .min_w_0()
                            .flex_1()
                            .gap(px(3.))
                            .child(bold(c.name(english()), 14., TEXT))
                            .child(hint(tip)),
                    )
                    .child(
                        center()
                            .size(px(40.))
                            .rounded(px(11.))
                            .border_1()
                            .border_color(glass(color, 0.26))
                            .bg(glass(color, 0.11))
                            .child(icon(c.symbol(), 19., color)),
                    )
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if let Some(f) = s.feedback.as_mut() {
                            f.select(Some(c))
                        }
                        cx.notify()
                    })),
            )
        }
        choices
    }
    fn input(&self, field: Field, w: &Window, cx: &Context<Studio>) -> Stateful<Div> {
        let body = field == Field::Body;
        let e = if body { &self.body } else { &self.title };
        let preview = body && self.preview;
        let active = self.field == field && !preview;
        let empty = e.text.is_empty();
        let hint = if body {
            tr(
                "מה קרה? מה ציפית שיקרה?",
                "What happened? What did you expect?",
            )
        } else {
            tr("נושא הפנייה", "Subject")
        };
        row()
            .id(if body {
                "feedback-description"
            } else {
                "feedback-title"
            })
            .h(px(if body { 138. } else { 38. }))
            .w_full()
            .flex_shrink_0()
            .px(px(9.))
            .py(px(8.))
            .rounded(px(9.))
            .border_1()
            .border_color(paint(if active { BLUE } else { BORDER }))
            .bg(paint(CANVAS))
            .when(preview, |r| {
                r.items_start()
                    .overflow_y_scroll()
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .whitespace_normal()
                    .when(!english(), |d| d.text_right())
                    .child(if empty {
                        label(hint, 13., MUTED).into_any_element()
                    } else {
                        div()
                            .w_full()
                            .child(preview::preview(&e.text, w))
                            .into_any_element()
                    })
            })
            .when(!preview, |r| {
                r.child(crate::editor::Target::Feedback(field).surface(
                    &e.text,
                    hint,
                    Some(e),
                    active,
                    crate::editor::Style {
                        multi: body,
                        right: !english(),
                        ..Default::default()
                    },
                    cx,
                ))
            })
    }
    fn toolbar(&self, cx: &Context<Studio>) -> Div {
        let mut r =
            row()
                .gap(px(5.))
                .child(
                    center()
                        .id("feedback-preview")
                        .gap(px(6.))
                        .h(px(29.))
                        .px(px(9.))
                        .rounded(px(7.))
                        .cursor_pointer()
                        .bg(if self.preview {
                            glass(BLUE, 0.17)
                        } else {
                            paint(FIELD)
                        })
                        .hover(|d| d.bg(paint(BORDER)))
                        .child(label(
                            if self.preview {
                                tr("עריכה", "Edit")
                            } else {
                                tr("תצוגה מקדימה", "Preview")
                            },
                            12.,
                            BLUE,
                        ))
                        .child(icon(glyph!("eye"), 14., BLUE))
                        .on_click(cx.listener(|s, _, _, cx| {
                            if let Some(f) = s.feedback.as_mut() {
                                f.preview = !f.preview;
                                f.field = Field::Body;
                            }
                            cx.notify()
                        })),
                )
                .child(center().min_w_0().flex_1().overflow_hidden().when_some(
                    self.hover,
                    |d, i| {
                        d.child(label(
                            [
                                tr("מודגש · Ctrl+B", "Bold · Ctrl+B"),
                                tr("נטוי · Ctrl+I", "Italic · Ctrl+I"),
                                tr("קו תחתון · Ctrl+U", "Underline · Ctrl+U"),
                                tr("קוד · Ctrl+E", "Code · Ctrl+E"),
                                tr("בלוק קוד · Ctrl+Shift+E", "Code block · Ctrl+Shift+E"),
                            ][i],
                            11.,
                            MUTED,
                        ))
                    },
                ));
        for (i, ic) in [
            glyph!("bold"),
            glyph!("italic"),
            glyph!("underline"),
            glyph!("code-xml"),
            glyph!("block"),
        ]
        .into_iter()
        .enumerate()
        .rev()
        {
            r = r.child(
                center()
                    .id(("markup", i))
                    .on_hover(cx.listener(move |s, over: &bool, _, cx| {
                        if let Some(f) = s.feedback.as_mut() {
                            if *over {
                                f.hover = Some(i)
                            } else if f.hover == Some(i) {
                                f.hover = None
                            }
                            cx.notify()
                        }
                    }))
                    .size(px(29.))
                    .rounded(px(7.))
                    .bg(paint(FIELD))
                    .cursor_pointer()
                    .hover(|d| d.bg(paint(BORDER)))
                    .active(|d| d.opacity(0.66))
                    .child(icon(ic, 15., TEXT))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if let Some(f) = s.feedback.as_mut() {
                            f.format(i)
                        }
                        cx.notify()
                    })),
            )
        }
        r
    }
    fn attachments(&self, cx: &Context<Studio>) -> Div {
        let size = self.files.iter().map(|f| f.size).sum::<usize>() as f32 / 1048576.;
        let mut area = col()
            .gap(px(7.))
            .child(
                row()
                    .justify_between()
                    .child(mono(
                        format!("{} / 10   ·   {size:.2} MiB", self.files.len()),
                        11.,
                        MUTED,
                    ))
                    .child(bold(
                        tr("קבצים מצורפים · רשות", "Attachments · optional"),
                        13.,
                        TEXT,
                    )),
            )
            .child(
                center()
                    .id("feedback-drop")
                    .flex_shrink_0()
                    .gap(px(8.))
                    .rounded(px(10.))
                    .h(px(52.))
                    .border_1()
                    .border_dashed()
                    .border_color(paint(ACTIVE))
                    .bg(glass(BLUE, 0.04))
                    .cursor_pointer()
                    .hover(|d| d.bg(glass(BLUE, 0.10)))
                    .drag_over::<ExternalPaths>(|d, _, _, _| {
                        d.bg(glass(BLUE, 0.2)).border_color(paint(BLUE))
                    })
                    .child(label(
                        tr(
                            "גררו לכאן תמונות וסרטונים או לחצו לבחירה",
                            "Drop images and videos here or click to browse",
                        ),
                        12.5,
                        BLUE,
                    ))
                    .child(icon(glyph!("clip"), 16., BLUE))
                    .on_drop(cx.listener(|s, p: &ExternalPaths, _, cx| {
                        s.attach(Some(p.paths().to_vec()), cx)
                    }))
                    .on_click(cx.listener(|s, _, _, cx| s.attach(None, cx))),
            )
            .child(
                row().gap(px(3.)).children(
                    crate::locale::feedback_attachment_limits()
                        .iter()
                        .copied()
                        .map(hint),
                ),
            )
            .child(hint("PNG · JPG · WEBP · GIF · MP4 · WEBM"));
        for (i, file) in self.files.iter().enumerate() {
            area = area.child(
                row()
                    .gap(px(8.))
                    .px(px(9.))
                    .h(px(34.))
                    .rounded(px(8.))
                    .bg(paint(FIELD))
                    .child(
                        center()
                            .id(("remove-file", i))
                            .size(px(24.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .hover(|d| d.bg(glass(RED, 0.16)))
                            .child(icon(glyph!("x"), 14., MUTED))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                if let Some(f) = s
                                    .feedback
                                    .as_mut()
                                    .filter(|f| f.phase == Phase::Idle && i < f.files.len())
                                {
                                    f.files.remove(i);
                                    f.error = None
                                }
                                cx.notify()
                            })),
                    )
                    .child(
                        mono(format!("{:.1} KiB", file.size as f32 / 1024.), 11., BLUE)
                            .rounded(px(5.))
                            .bg(glass(BLUE, 0.12))
                            .px(px(6.)),
                    )
                    .child(
                        label(
                            file.path
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .to_string(),
                            12.,
                            TEXT,
                        )
                        .flex_1()
                        .truncate(),
                    )
                    .child(icon(
                        if file.mime.starts_with("video") {
                            glyph!("camera")
                        } else {
                            glyph!("file-code-2")
                        },
                        15.,
                        MUTED,
                    )),
            )
        }
        area
    }
    fn form(&self, c: Category, w: &Window, cx: &Context<Studio>) -> Div {
        let count = |name: &'static str, n: usize, max| {
            row()
                .justify_between()
                .child(mono(
                    format!("{n} / {max}"),
                    11.,
                    if n == max { AMBER } else { MUTED },
                ))
                .child(bold(name, 13., TEXT))
        };
        let color = c.color();
        let fields=col().p(px(20.)).gap(px(7.)).flex_shrink_0()
.child(row().justify_end().when(english(),|d|d.justify_start()).child(center().id("switch-category").cursor_pointer().rounded_full().gap(px(7.)).px(px(12.)).h(px(30.)).bg(glass(color,0.1)).border_1().border_color(glass(color,0.4)).hover(move|d|d.bg(glass(color,0.2))).child(icon(glyph!("chevron-down"),13.,color)).child(bold(c.name(english()),12.,color)).child(icon(c.symbol(),14.,color)).on_click(cx.listener(|s,_,_,cx|{if let Some(f)=s.feedback.as_mut().filter(|f|f.phase==Phase::Idle){f.select(None)}cx.notify()}))))
.child(count(tr("כותרת","Title"),self.title.count(),150).mt(px(6.))).child(self.input(Field::Title,w,cx)).child(hint(tr("סכמו את הפנייה במשפט קצר.","Summarize your report in one sentence.")))
.child(count(tr("תיאור","Description"),self.body.count(),4096).mt(px(7.))).child(self.toolbar(cx)).child(self.input(Field::Body,w,cx))
.child(hint(tr("פרטו את השלבים או את הרעיון. סימני העיצוב נכללים במגבלה.","Describe the steps or idea. Formatting counts toward the limit."))).child(self.attachments(cx).mt(px(8.)))
.child(hint(tr("הפנייה נשלחת ישירות ובאופן מאובטח למערכות \u{2066}R&A Studio Velocity\u{2069}\u{200f}.","Your report is sent directly and securely to R&A Studio Velocity systems.")).mt(px(4.)));
        let status = match self.phase {
            Phase::Reading => tr("בודק קבצים…", "Checking files…"),
            Phase::Sending => tr("שולח…", "Sending…"),
            _ => tr("שליחה", "Send"),
        };
        col()
            .min_h_0()
            .child(
                div()
                    .id("feedback-scroll")
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(fields),
            )
            .child(rule())
            .child(
                row()
                    .flex_shrink_0()
                    .gap(px(12.))
                    .p(px(16.))
                    .child(
                        center()
                            .id("feedback-send")
                            .h(px(36.))
                            .px(px(18.))
                            .gap(px(7.))
                            .rounded(px(9.))
                            .bg(paint(BLUE))
                            .cursor_pointer()
                            .when(self.phase != Phase::Idle, |d| d.opacity(0.6))
                            .hover(|d| d.bg(paint(HOVER)))
                            .child(bold(status, 13., CANVAS))
                            .child(icon(glyph!("send"), 15., CANVAS))
                            .on_click(cx.listener(|s, _, _, cx| {
                                if let Some(f) = s.feedback.as_mut() {
                                    f.error = f.submit().err()
                                }
                                cx.notify()
                            })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(if let Some(error) = self.error {
                                label(message(error), 12., RED).whitespace_normal()
                            } else if !transport::configured() {
                                hint(message(Error::Setup))
                            } else {
                                mono("Ctrl + Enter", 11., SUBTLE)
                            }),
                    ),
            )
    }
    pub fn view(&self, w: &mut Window, cx: &Context<Studio>) -> Div {
        let a = ease_out(self.transition.elapsed().as_secs_f32() / 0.16);
        if a < 1. {
            w.request_animation_frame()
        }
        let content = if self.phase == Phase::Sent {
            col()
                .items_center()
                .p(px(38.))
                .gap(px(12.))
                .child(icon(glyph!("circle-check"), 34., GREEN))
                .child(bold(
                    tr("תודה, הפנייה התקבלה", "Thank you, your report was received"),
                    16.,
                    TEXT,
                ))
        } else if let Some(c) = self.category {
            self.form(c, w, cx)
        } else {
            self.picker(cx)
        };
        let close = |s: &mut Studio, _: &ClickEvent, _: &mut Window, cx: &mut Context<Studio>| {
            s.feedback = None;
            cx.notify()
        };
        let width = if self.category.is_some() { 586. } else { 478. };
        center()
            .absolute()
            .inset_0()
            .size_full()
            .occlude()
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .size_full()
                    .id("feedback-shade")
                    .bg(crate::ui::frost())
                    .on_click(cx.listener(close)),
            )
            .child(
                col()
                    .relative()
                    .top(px((1. - a) * 8.))
                    .opacity(a)
                    .occlude()
                    .w(px(width))
                    .max_h(px(f32::from(w.viewport_size().height) - 44.))
                    .bg(glass(PANEL, 0.975))
                    .rounded(px(16.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(paint(BORDER))
                    .shadow_2xl()
                    .child(
                        row()
                            .h(px(52.))
                            .flex_shrink_0()
                            .px(px(18.))
                            .gap(px(8.))
                            .child(
                                center()
                                    .id("feedback-close")
                                    .size(px(28.))
                                    .cursor_pointer()
                                    .rounded(px(7.))
                                    .hover(|d| d.bg(paint(BORDER)))
                                    .child(icon(glyph!("x"), 16., MUTED))
                                    .on_click(cx.listener(close)),
                            )
                            .child(div().flex_1())
                            .child(bold(
                                tr("משוב ודיווח תקלות", "Feedback & bug reports"),
                                15.,
                                TEXT,
                            ))
                            .child(icon(glyph!("bug"), 17., BLUE)),
                    )
                    .child(rule())
                    .child(content),
            )
    }
}
