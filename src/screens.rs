use crate::{
    shell::{Page, Studio},
    ui::*,
};
use gpui::{prelude::*, *};

const SETTINGS: [(&str, Icon); 6] = [
    ("כללי ושפה", glyph!("globe")),
    ("התראות", glyph!("bell")),
    ("פרופיל ואבטחה", glyph!("shield-check")),
    ("רשת ו־Tailscale", glyph!("radio")),
    ("ביצועים", glyph!("cpu")),
    ("אודות", glyph!("info")),
];

pub(crate) fn empty(data: Icon, title: &'static str, desc: &'static str) -> Div {
    col()
        .items_center()
        .justify_center()
        .child(
            center()
                .size(px(56.))
                .rounded(px(16.))
                .bg(paint(0x15181c))
                .border_1()
                .border_color(paint(LINE))
                .child(icon(data, 24., BLUE)),
        )
        .child(bold(title, 16., TEXT).mt(px(16.)))
        .child(label(desc, 13., MUTED).mt(px(4.)))
}
fn strip() -> Div {
    row()
        .h(px(48.))
        .w_full()
        .flex_shrink_0()
        .px(px(20.))
        .gap(px(8.))
        .border_b_1()
        .border_color(paint(LINE))
        .bg(rgba(0xffffff04))
}
pub(crate) fn group() -> Div {
    panel()
        .p(px(16.))
        .gap(px(12.))
        .items_end()
        .when(crate::locale::english(), |s| s.items_start())
}
impl Studio {
    pub fn screen(&self, wide: bool, window: &Window, cx: &Context<Self>) -> Div {
        match self.page {
            Page::Board => self.board(window, cx),
            Page::Security => div().size_full().child(self.security(cx)),
            Page::Settings => self.settings(cx),
            Page::Voice => self.voice(cx),
            Page::Sync | Page::Vault | Page::Tools | Page::Timeline | Page::Diagnostics => {
                self.live_screen(wide, cx)
            }
            Page::Login | Page::Welcome => self.board(window, cx),
        }
    }
    fn create(&self, id: &'static str, cx: &Context<Self>) -> impl IntoElement {
        chip(glyph!("plus"), "כרטיס חדש", true)
            .id(id)
            .cursor_pointer()
            .when(id == "center-create", |s| {
                s.mt(px(20.)).h(px(36.)).px(px(16.))
            })
            .hover(|s| s.bg(paint(HOVER)))
            .on_click(cx.listener(|this, _, _, cx| {
                this.live.focus = None;
                this.live.editing = None;
                this.state.draft_column = 0;
                this.state.column_menu = false;
                this.state.code = false;
                this.state.clear_card_history();
                this.state.draft_title.clear();
                this.state.draft_body.clear();
                this.composer = !this.composer;
                this.state.input = this.composer.then_some(crate::account::Field::Title);
                cx.notify();
            }))
    }
    pub(crate) fn toggle_chat(&mut self) {
        self.chat = !self.chat;
        self.state.input = None;
        self.live.edits.remove("chat");
        self.finish_chat_edit();
        self.live.focus = self.chat.then_some("chat");
    }
    fn board(&self, window: &Window, cx: &Context<Self>) -> Div {
        let header = strip()
            .child(self.create("top-create", cx))
            .child(
                chip(glyph!("message-square-code"), "צ׳אט מהיר", false)
                    .id("chat-toggle")
                    .when(self.chat, |d| {
                        d.bg(glass(ACTIVE, 0.4)).border_color(paint(BLUE))
                    })
                    .cursor_pointer()
                    .hover(|s| s.bg(paint(BORDER)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.toggle_chat();
                        cx.notify();
                    })),
            )
            .child(div().flex_1())
            .child(label(
                format!(
                    "{} {}",
                    self.state.store.cards.len(),
                    crate::locale::translate("פריטים")
                ),
                11.,
                SUBTLE,
            ))
            .child(bold("לוח עבודה", 14.5, TEXT));
        let mut body = col().min_w_0().flex_1().h_full().child(header);
        if self.composer {
            body = body.child(self.new_card(cx));
        }
        if self.composer || !self.state.store.cards.is_empty() {
            body = body.child(self.card_columns(window, cx));
        } else {
            body = body.child(
                empty(
                    glyph!("layout-grid"),
                    "לוח העבודה שלך נקי",
                    "צור את המשימה, הפתק או קטע הקוד הראשון שלך כדי להתחיל לעבוד.",
                )
                .flex_1()
                .child(self.create("center-create", cx)),
            );
        }
        row()
            .size_full()
            .when(self.chat, |s| s.child(self.chat_view(cx)))
            .child(body)
    }

    fn voice(&self, cx: &Context<Self>) -> Div {
        let offline = self.live.own["online"] != true || !self.live.issue.is_empty();
        let connected = self.live.connected();
        let refresh = |id: &'static str| {
            chip(glyph!("refresh-cw"), "רענן", false)
                .id(id)
                .h(px(28.))
                .cursor_pointer()
                .hover(|s| s.bg(paint(BORDER)))
                .on_click(cx.listener(|s, _, _, cx| {
                    s.send(crate::engine::protocol::msg("PEER_LIST_REQUEST"));
                    cx.notify()
                }))
        };
        let disabled = |ic, title| {
            chip(ic, title, false)
                .h(px(38.))
                .px(px(18.))
                .rounded(px(10.))
                .opacity(if matches!(title, "השתקה מלאה" | "השתק מיקרופון") {
                    1.
                } else {
                    0.55
                })
        };
        let warning = row()
            .h(px(74.))
            .flex_shrink_0()
            .gap(px(10.))
            .px(px(16.))
            .rounded(px(16.))
            .bg(rgba(0xf59e0b1a))
            .border_1()
            .border_color(rgba(0xf59e0b60))
            .child(
                self.go(
                    "network",
                    chip(glyph!("radio"), "הגדרות רשת", false)
                        .bg(paint(0x573d16))
                        .border_color(paint(0x875315)),
                    Page::Settings,
                    cx,
                ),
            )
            .child(refresh("voice-refresh"))
            .child(div().flex_1())
            .child(stack(
                "נדרש חיבור פעיל ל־Tailscale",
                "לא ניתן לפתוח שיחת קול כשחיבור הרשת כבוי או מנותק.",
            ))
            .child(
                center()
                    .size(px(36.))
                    .rounded(px(12.))
                    .bg(paint(0x463111))
                    .child(icon(glyph!("triangle-alert"), 16., AMBER)),
            );
        let discovery = panel()
            .flex_shrink_0()
            .child(
                row()
                    .h(px(52.))
                    .gap(px(8.))
                    .px(px(16.))
                    .child(refresh("refresh-peers"))
                    .child(div().flex_1())
                    .child(
                        mono(self.live.peers.len().to_string(), 11., GREEN)
                            .rounded(px(4.))
                            .px(px(6.))
                            .bg(paint(0x12312d)),
                    )
                    .child(bold("מכשירים מחוברים ב־Tailscale", 13., TEXT))
                    .child(icon(glyph!("radio"), 15., BLUE)),
            )
            .child(rule())
            .when(self.live.peers.is_empty(), |s| {
                s.child(
                    col()
                        .h(px(134.))
                        .justify_center()
                        .items_center()
                        .gap(px(6.))
                        .child(bold("אין כרגע חברים מחוברים", 13., TEXT))
                        .child(label("מכשירי רשת פעילים יופיעו כאן אוטומטית.", 12., MUTED)),
                )
            })
            .when(!self.live.peers.is_empty(), |s| s.child(self.devices(cx)));
        col()
            .size_full()
            .p(px(24.))
            .pb(px(16.))
            .gap(px(20.))
            .child(
                row()
                    .justify_between()
                    .when(!connected, |r| {
                        r.child(
                            chip(glyph!("phone"), "התחל שיחת קול", true)
                                .h(px(40.))
                                .px(px(16.))
                                .when(offline, |d| d.opacity(0.5))
                                .when(!offline, |d| d.cursor_pointer())
                                .id("voice-needs-peer")
                                .hover(|d| d.bg(paint(HOVER)))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.state.status = "יש להתחבר למכשיר כדי להתחיל שיחה".into();
                                    s.send(crate::engine::protocol::msg("PEER_LIST_REQUEST"));
                                    cx.notify()
                                })),
                        )
                    })
                    .when(connected, |r| {
                        r.child(self.action("disconnect-voice", "ניתוק", cx, |s, _| {
                            s.send(crate::engine::protocol::msg("DISCONNECT_PEER"))
                        }))
                    })
                    .child(
                        col()
                            .items_end()
                            .gap(px(3.))
                            .child(bold("קול ושיתוף מסך", 18., TEXT))
                            .child(label(
                                "שיחת קול ישירה ושיתוף מסך חי מול חברי הצוות.",
                                13.,
                                MUTED,
                            )),
                    ),
            )
            .when(connected, |s| s.child(self.native_call(cx)))
            .when(!connected, |s| {
                s.child(
                    col()
                        .id("voice-devices")
                        .gap(px(20.))
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .when(offline, |s| s.child(warning))
                        .child(discovery),
                )
                .child(
                    center().child(
                        row()
                            .gap(px(8.))
                            .p(px(8.))
                            .rounded(px(16.))
                            .border_1()
                            .border_color(paint(BORDER))
                            .bg(paint(0x0b111a))
                            .child(
                                disabled(glyph!("phone"), "התחל שיחת קול")
                                    .bg(paint(0x0d3026))
                                    .when(!offline, |s| s.opacity(1.).border_color(paint(GREEN)))
                                    .id("voice-needs-peer-bottom")
                                    .cursor_pointer()
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.state.status = "יש להתחבר למכשיר כדי להתחיל שיחה".into();
                                        s.send(crate::engine::protocol::msg("PEER_LIST_REQUEST"));
                                        cx.notify()
                                    })),
                            )
                            .child(
                                center()
                                    .size(px(38.))
                                    .rounded(px(9.))
                                    .border_1()
                                    .border_color(paint(LINE))
                                    .bg(paint(FIELD))
                                    .opacity(0.55)
                                    .child(icon(glyph!("video-off"), 15., MUTED)),
                            )
                            .child(disabled(glyph!("monitor-up"), "שתף מסך"))
                            .child(disabled(glyph!("headphones"), "השתקה מלאה"))
                            .child(disabled(glyph!("mic"), "השתק מיקרופון")),
                    ),
                )
            })
    }
    fn settings(&self, cx: &Context<Self>) -> Div {
        let mut menu = panel()
            .relative()
            .bg(glass(0x13161b, 0.86))
            .w(px(224.))
            .p(px(12.))
            .gap(px(4.))
            .child(
                div()
                    .absolute()
                    .left(px(12.))
                    .right(px(12.))
                    .top(px(51. + 40. * self.settings_position()))
                    .h(px(36.))
                    .rounded(px(8.))
                    .bg(glass(BLUE, 0.12))
                    .border_1()
                    .border_color(glass(BLUE, 0.4)),
            )
            .child(
                bold("הגדרות", 14., TEXT)
                    .when(!crate::locale::english(), |d| d.text_right())
                    .mb(px(14.))
                    .px(px(12.)),
            );
        for (i, &(name, data)) in SETTINGS.iter().enumerate() {
            let active = self.tab == i;
            let color = if active { BLUE } else { MUTED };
            menu = menu.child(
                row()
                    .id(("section", i))
                    .justify_end()
                    .when(crate::locale::english(), |s| s.justify_start())
                    .gap(px(9.))
                    .h(px(36.))
                    .px(px(12.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(rgba(0))
                    .cursor_pointer()
                    .hover(|s| s.bg(glass(BLUE, 0.08)))
                    .child(label(name, 13., color))
                    .child(icon(data, 16., color))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.reset_fields();
                        this.settings_scroll.set_offset(Default::default());
                        this.tab_motion =
                            Some((std::time::Instant::now(), this.settings_position()));
                        this.tab = i;
                        this.live.focus = None;

                        cx.notify();
                    })),
            );
        }
        let content = self.settings_content(cx);
        div()
            .flex()
            .when(crate::locale::english(), |s| s.flex_row_reverse())
            .size_full()
            .justify_end()
            .when(crate::locale::english(), |s| s.justify_start())
            .p(px(20.))
            .gap(px(24.))
            .child(
                div()
                    .id(("settings-body", self.tab))
                    .track_scroll(&self.settings_scroll)
                    .flex_1()
                    .min_w_0()
                    .max_w(px(672.))
                    .h_full()
                    .pt(px(4.))
                    .overflow_y_scroll()
                    .child(content),
            )
            .child(div().flex_shrink_0().child(menu))
    }
    pub fn login(&self, window: &Window, cx: &Context<Self>) -> Div {
        let form = self.auth_form(cx).when(!self.state.status.is_empty(), |d| {
            d.child(
                label(self.state.status.clone(), 12., AMBER)
                    .whitespace_normal()
                    .max_w(px(376.)),
            )
        });
        let left = col()
            .h_full()
            .w(relative(0.5))
            .flex_shrink_0()
            .p(px(40.))
            .pt(px(54.))
            .justify_between()
            .child(
                row()
                    .gap(px(12.))
                    .child(self.logo(24.))
                    .child(bold("R&A Studio Velocity", 14., TEXT))
                    .child(brand_version()),
            )
            .child(center().relative().top(px(8.)).child(form))
            .child(self.language(cx));
        let right = col()
            .relative()
            .h_full()
            .flex_1()
            .items_center()
            .justify_center()
            .gap(px(22.))
            .bg(paint(0x090b0e))
            .border_l_1()
            .border_color(paint(LINE))
            .child(background(18.))
            .child(
                center()
                    .size(px(146.))
                    .shadow(vec![BoxShadow {
                        inset: false,
                        color: rgba(0x5b9bd51a).into(),
                        offset: point(px(0.), px(85.)),
                        blur_radius: px(170.),
                        spread_radius: px(88.),
                    }])
                    .rounded(px(28.))
                    .bg(paint(PANEL))
                    .border_1()
                    .border_color(paint(LINE))
                    .child(self.logo(112.)),
            )
            .child(bold("R&A Studio Velocity", 22., TEXT))
            .child(
                col().items_center().children(
                    if crate::locale::english() {
                        [
                            "A fast, secure local workspace for development teams",
                            "right on your computer.",
                        ]
                    } else {
                        [
                            "מרחב עבודה מקומי, מהיר ומאובטח לצוותי פיתוח – הכל ישירות על",
                            "המחשב שלך.",
                        ]
                    }
                    .map(|line| label(line, 14., MUTED).text_center().whitespace_normal()),
                ),
            )
            .child(
                label("חיבור ישיר בין מכשירים · ללא תלות בענן", 11., BLUE)
                    .px(px(14.))
                    .py(px(7.))
                    .rounded_full()
                    .border_1()
                    .border_color(paint(LINE)),
            );
        row()
            .flex_row()
            .size_full()
            .relative()
            .child(left)
            .child(right)
            .child(
                row()
                    .flex_row()
                    .absolute()
                    .top_0()
                    .w_full()
                    .h(px(44.))
                    .px(px(12.))
                    .child(
                        div()
                            .flex_1()
                            .h_full()
                            .window_control_area(WindowControlArea::Drag),
                    )
                    .child(
                        caption_buttons(window.is_maximized())
                            .flex_row_reverse()
                            .p(px(2.))
                            .bg(paint(CANVAS))
                            .border_1()
                            .border_color(paint(LINE))
                            .rounded(px(8.)),
                    ),
            )
    }
}
