use crate::{account::Account, ui::*};
use gpui::{prelude::*, *};
use std::{sync::Arc, time::Instant};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Board,
    Sync,
    Voice,
    Vault,
    Timeline,
    Tools,
    Settings,
    Diagnostics,
    Security,
    Login,
    Welcome,
}

pub const PAGES: [(Page, &str, Icon); 11] = [
    (Page::Board, "לוח עבודה", glyph!("layout-grid")),
    (Page::Sync, "סנכרון קוד חי", glyph!("folder-git-2")),
    (Page::Voice, "קול ושיתוף מסך", glyph!("headphones")),
    (Page::Vault, "כספת קוד ופקודות", glyph!("code-xml")),
    (Page::Timeline, "ציר זמן וגרסאות", glyph!("history")),
    (Page::Tools, "כלים מהירים למפתחים", glyph!("wrench")),
    (Page::Settings, "הגדרות", glyph!("settings")),
    (Page::Diagnostics, "יומן פעילות ואבחון", glyph!("activity")),
    (Page::Security, "מרכז אבטחה", glyph!("shield-check")),
    (Page::Login, "כניסה לסטודיו", glyph!("lock-keyhole")),
    (Page::Welcome, "מסך פתיחה", glyph!("sparkles")),
];
pub struct Studio {
    pub(crate) update_state: crate::updater::UpdateState,
    pub(crate) update_checks: crate::updater::UpdateChecks,
    pub(crate) auto_lock: Option<Task<()>>,
    pub(crate) pending_session_lock: bool,
    pub(crate) feedback: Option<Box<crate::feedback::Feedback>>,
    grid: Entity<Grid>,
    pub settings_scroll: ScrollHandle,
    search_start: Option<Instant>,
    pub measure: Option<crate::measure::Measurement>,
    pub page: Page,
    pub tab: usize,
    pub compact: bool,
    pub composer: bool,
    pub welcome: Option<Instant>,
    pub tab_motion: Option<(Instant, f32)>,
    pub chat: bool,
    pub state: Account,
    pub engine: crate::engine::Engine,
    pub live: crate::live::Live,
    pub desktop: crate::desktop::Desktop,
    pub media: crate::media::Media,
    logos: [Arc<Image>; 2],
    pub scan: Option<Box<crate::security::Scan>>,
    focus: FocusHandle,
    hover: Option<usize>,
    last_hover: Option<usize>,
    hover_time: Instant,
    rail_time: Option<Instant>,
    rail_start: f32,
    pub(crate) rail_width: f32,
    pub search: bool,
    pub query: String,
    pub search_edit: crate::editor::Editor,
    search_from: f32,
    pub selected: usize,
    indicator_from: f32,
    pub transition: Option<Instant>,
}
impl Studio {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        crate::audit::start(window, cx);
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        cx.observe_window_appearance(window, |_, _, cx| cx.notify())
            .detach();
        cx.observe_window_activation(window, |s, w, _| {
            if s.page == Page::Diagnostics {
                s.send(serde_json::json!({"type":"DIAGNOSTICS","active":w.is_window_active()}));
            }
        })
        .detach();
        let mut state = Account::new();
        let desktop = crate::desktop::Desktop::new(window, cx);
        if !desktop.installed() {
            state.status = "מגש המערכת אינו זמין. סגירת החלון תסיים את התוכנית.".into()
        }
        let mut studio = Self {
            update_state: crate::updater::UpdateState::Idle,
            update_checks: Default::default(),
            grid: cx.new(|_| Grid),
            settings_scroll: Default::default(),
            search_start: None,
            measure: crate::measure::Measurement::start(window, cx),
            engine: Self::start_engine(&state, cx),
            live: Default::default(),
            focus,
            page: if state.locked() {
                Page::Login
            } else {
                Page::Board
            },
            tab: 0,
            compact: false,
            composer: false,
            welcome: (!state.locked() && state.store.get(crate::storage::TOUR, "").is_empty())
                .then(Instant::now),
            tab_motion: None,
            chat: false,
            state,
            desktop,
            media: Default::default(),
            search: false,
            query: String::new(),
            search_edit: Default::default(),
            search_from: 0.,
            selected: 0,
            hover: None,
            last_hover: None,
            hover_time: Instant::now(),
            rail_time: None,
            rail_start: 232.,
            rail_width: 232.,
            auto_lock: None,
            pending_session_lock: false,
            feedback: None,
            indicator_from: 0.,
            transition: None,
            scan: None,
            logos: [
                include_bytes!("../assets/velocity-dark.png").as_slice(),
                include_bytes!("../assets/velocity-light.png").as_slice(),
            ]
            .map(|data| Arc::new(Image::from_bytes(ImageFormat::Png, data.to_vec()))),
        };
        if !studio.state.locked() {
            studio.start_storage_writer(cx);
        }
        studio.schedule_update_check(cx);
        studio
    }
    pub(crate) fn start_storage_writer(&mut self, cx: &mut Context<Self>) {
        self.arm_auto_lock(cx);
        self.schedule_update_check(cx);
        match self.state.store.background() {
            Ok(rx) => cx
                .spawn(async move |this, cx| {
                    while let Ok(msg) = rx.recv().await {
                        if this
                            .update(cx, |s, cx| {
                                s.state.status = msg;
                                cx.notify()
                            })
                            .is_err()
                        {
                            break;
                        }
                    }
                })
                .detach(),
            Err(e) => self.state.report_error(&e),
        }
    }
    pub fn navigate(&mut self, page: Page) {
        if self.state.locked() || self.state.busy {
            return;
        }
        if page != Page::Security {
            self.scan = None;
        }
        if page == Page::Login {
            self.feedback = None;
            if self.media.voice || self.media.playing {
                self.send(serde_json::json!({"type":"WEBRTC_SIGNAL","mediaKind":"voice","signalType":"hangup"}))
            }
            self.media.reset();
            self.live.preview = None;
            self.live.preview_id += 1;
            self.live.fields.clear();
            self.live.edits.clear();
            zeroize::Zeroize::zeroize(&mut self.live.output[1]);
            self.live.output = Default::default();
            self.live.vault_editor = false;
            self.live.alerts.clear();
            self.live.suggested = None;
        }
        self.live.focus = None;
        self.live.editing = None;
        if page == Page::Diagnostics {
            self.live.diag.record("OPEN", false);
        }
        if self.page == Page::Diagnostics || page == Page::Diagnostics {
            self.send(serde_json::json!({"type":"DIAGNOSTICS","active":page==Page::Diagnostics}));
        }
        if page == Page::Welcome {
            self.close_search();
            self.welcome = Some(Instant::now());
            return;
        }
        self.tab_motion = None;
        let mut lock_error = None;
        if page == Page::Login {
            lock_error = self.state.lock().err();
            self.stop_session();
            self.tab = 0;
            self.welcome = None;
            self.composer = false;
            self.chat = false;
        }
        self.state.reset_fields();
        if let Some(error) = lock_error {
            self.state.report_error(&error);
        }
        self.composer = false;
        self.indicator_from = self.indicator();
        self.page = page;
        self.close_search();
        self.transition = Some(Instant::now());
    }
    pub(crate) fn request_session_lock(&mut self, cx: &mut Context<Self>) {
        if self.state.busy {
            self.pending_session_lock = true;
        } else if !self.state.locked() {
            self.navigate(Page::Login);
            cx.notify();
        }
    }
    pub(crate) fn arm_auto_lock(&mut self, cx: &mut Context<Self>) {
        self.auto_lock = None;
        let minutes = match self.state.store.get(crate::storage::AUTO_LOCK, "off") {
            "5" => 5,
            "15" => 15,
            "30" => 30,
            _ => return,
        };
        let timeout = std::time::Duration::from_secs(minutes * 60);
        self.auto_lock = Some(cx.spawn(async move |this, cx| {
            loop {
                let remaining = crate::session_guard::idle_remaining(timeout);
                if remaining.is_zero() {
                    let _ = this.update(cx, |studio, cx| studio.request_session_lock(cx));
                    return;
                }
                cx.background_executor().timer(remaining).await;
            }
        }));
    }
    fn search_progress(&self) -> f32 {
        let to = if self.search { 1. } else { 0. };
        self.search_start.map_or(to, |at| {
            self.search_from
                + (to - self.search_from) * ease_out((at.elapsed().as_secs_f32() / 0.14).min(1.))
        })
    }
    pub(crate) fn close_search(&mut self) {
        if self.search {
            self.search_from = self.search_progress();
            self.search = false;
            self.search_start = Some(Instant::now());
        }
    }
    pub(crate) fn open_search(&mut self) {
        if self.search {
            return;
        }
        self.search_from = self.search_progress();
        self.search_edit = Default::default();
        self.state.input = None;
        self.state.language_open = false;
        self.state.column_menu = false;
        self.query.clear();
        self.selected = 0;
        self.live.focus = None;
        self.search_start = Some(Instant::now());
        self.search = true;
    }
    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if key.modifiers.control
            && key.modifiers.shift
            && key.key.eq_ignore_ascii_case("r")
            && !key.modifiers.alt
        {
            if !event.is_held && !self.state.busy {
                self.exit_studio(true, cx)
            }
            cx.stop_propagation();
            return;
        }
        if self.welcome.is_some() {
            if matches!(key.key.as_str(), "escape" | "enter") {
                self.finish_welcome();
                cx.notify();
            }
            return;
        }
        if key.key == "escape"
            && (self.state.language_open || self.state.column_menu)
            && self.feedback.is_none()
        {
            self.state.language_open = false;
            self.state.column_menu = false;
            cx.notify();
            return;
        }
        if self.feedback.is_some() {
            self.feedback_key(key, cx);
            cx.stop_propagation();
            return;
        }
        if self.media.picker.is_some() {
            if key.key == "escape" {
                self.dismiss_picker(None, cx)
            }
            return;
        }
        if self.state.busy {
            return;
        }
        if key.key == "escape"
            && self.page == Page::Board
            && self.chat
            && self.live.focus == Some("chat")
            && !self.search
        {
            self.toggle_chat();
            cx.notify();
            return;
        }
        if key.key == "tab" && !key.modifiers.control && !key.modifiers.alt {
            if self.search {
                let count = self.results().len().max(1);
                self.selected = if key.modifiers.shift {
                    (self.selected + count - 1) % count
                } else {
                    (self.selected + 1) % count
                };
            } else {
                self.live.focus = None;
                self.state.input = None;
                if key.modifiers.shift {
                    window.focus_prev(cx);
                } else {
                    window.focus_next(cx);
                }
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if !self.search && !self.state.locked() && self.live_key(event, cx) {
            cx.notify();
            return;
        }
        if !self.search
            && !(key.modifiers.control && key.key == "k" && !self.state.locked())
            && self.form_key(event, cx)
        {
            cx.notify();
            return;
        }
        if self.state.locked() {
            return;
        }
        if key.modifiers.control && key.key == "k" {
            self.open_search();
        } else if key.key == "escape" {
            if self.search {
                self.close_search();
            } else if self.page as usize >= 9 {
                self.navigate(Page::Board);
            } else {
                self.composer = false;
                self.chat = false;
            }
        } else if self.search {
            let matches = self.results();
            let count = matches.len().max(1);
            match key.key.as_str() {
                "enter" => {
                    if let Some(i) = matches.get(self.selected) {
                        self.hit(i, cx)
                    }
                }
                "down" => self.selected = (self.selected + 1) % count,
                "up" => self.selected = (self.selected + count - 1) % count,
                _ => {
                    self.search_edit.external(&mut self.query, |e| {
                        let _ = e.key(key, 128, false, cx);
                    });
                    self.selected = 0;
                }
            }
        } else {
            return;
        }
        cx.notify();
    }
    pub fn logo(&self, n: f32) -> impl IntoElement {
        img(self.logos[crate::locale::light() as usize].clone())
            .size(px(n))
            .flex_shrink_0()
            .object_fit(ObjectFit::Contain)
    }
    pub fn go(
        &self,
        id: &'static str,
        view: Div,
        page: Page,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        view.id(id)
            .keyboard_control()
            .cursor_pointer()
            .hover(|s| s.opacity(0.8))
            .on_click(cx.listener(move |this, _, _, cx| {
                if id == "network" {
                    this.tab = 3;
                }
                this.navigate(page);
                cx.notify();
            }))
    }
    fn header(&self, window: &Window, cx: &Context<Self>) -> Div {
        let drag = || {
            div()
                .h_full()
                .flex_1()
                .window_control_area(WindowControlArea::Drag)
        };
        row()
            .flex_row()
            .w_full()
            .h(px(48.))
            .flex_shrink_0()
            .px(px(14.))
            .bg(paint(PANEL))
            .border_b_1()
            .border_color(paint(LINE))
            .child(
                row()
                    .flex_row()
                    .gap(px(9.))
                    .child(caption_buttons(window.is_maximized()))
                    .child(div().h(px(18.)).w(px(1.)).bg(paint(LINE)))
                    .child(chip_status(&self.live)),
            )
            .child(drag())
            .child(self.header_brand(cx))
            .child(
                center().absolute().inset_0().child(
                    row()
                        .id("find")
                        .occlude()
                        .w(px(308. + 112. * self.search_progress()))
                        .flex_shrink_0()
                        .h(px(32.))
                        .px(px(10.))
                        .gap(px(8.))
                        .rounded(px(8.))
                        .bg(paint(FIELD))
                        .border_1()
                        .border_color(paint(if self.search { BLUE } else { 0x34383e }))
                        .cursor_text()
                        .hover(|s| s.border_color(paint(ACTIVE)))
                        .child(
                            mono("Ctrl + K", 10., MUTED)
                                .flex_shrink_0()
                                .px(px(6.))
                                .py(px(2.))
                                .rounded(px(4.))
                                .bg(paint(PANEL)),
                        )
                        .child(crate::editor::Target::Search.surface(
                            if self.search { &self.query } else { "" },
                            if crate::locale::english() {
                                "Search files, tasks and actions…"
                            } else {
                                "חיפוש קבצים, משימות ופעולות…\u{200f}"
                            },
                            Some(&self.search_edit),
                            self.search,
                            crate::editor::Style {
                                right: !crate::locale::english(),
                                ..Default::default()
                            },
                            cx,
                        ))
                        .child(icon(glyph!("search"), 14., BLUE))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_search();
                            cx.notify();
                        })),
                ),
            )
    }
    fn header_brand(&self, cx: &Context<Self>) -> Div {
        row()
            .flex_row()
            .gap(px(8.))
            .child(self.feedback_button(cx))
            .child(
                self.go(
                    "brand",
                    row()
                        .flex_row()
                        .gap(px(10.))
                        .child(brand_version())
                        .child(bold("R&A Studio Velocity", 13., TEXT))
                        .child(self.logo(28.))
                        .pr(px(4.)),
                    Page::Board,
                    cx,
                ),
            )
    }
    pub fn settings_position(&self) -> f32 {
        let target = self.tab as f32;
        self.tab_motion.map_or(target, |(start, from)| {
            from + (target - from) * ease_out(start.elapsed().as_secs_f32() / 0.15)
        })
    }
    fn indicator(&self) -> f32 {
        let to = (self.page as usize).min(8) as f32;
        let t = self.transition.map_or(1., |at| 1. - spring(at, 17., 460.));
        self.indicator_from + (to - self.indicator_from) * t
    }
    fn rail(&self, cx: &Context<Self>) -> Div {
        let compact = self.rail_width < 180.;
        let index = self.indicator();
        let offset = 14.
            + 40. * index
            + (if compact { 0. } else { 20. })
            + (index - 5.).clamp(0., 1.) * if compact { 29. } else { 49. };
        let mut rail = col()
            .relative()
            .h_full()
            .w(px(self.rail_width))
            .flex_shrink_0()
            .overflow_hidden()
            .p(px(10.))
            .bg(glass(0x13161b, 0.86))
            .child(
                div()
                    .absolute()
                    .top(px(offset))
                    .left(px(10.))
                    .right(px(10.))
                    .h(px(36.))
                    .border_1()
                    .rounded(px(8.))
                    .border_color(paint(ACTIVE))
                    .bg(rgba(0x5b9bd51f)),
            )
            .border_l_1()
            .border_color(paint(LINE));
        let section = |title| {
            row()
                .h(px(20.))
                .justify_end()
                .when(crate::locale::english(), |s| s.justify_start())
                .px(px(10.))
                .child(label(title, 10., SUBTLE))
        };
        for (i, &(page, name, data)) in PAGES[..9].iter().enumerate() {
            if i == 6 {
                rail = rail.child(div().my(px(14.)).child(rule()));
            }
            if !compact && (i == 0 || i == 6) {
                rail = rail.child(section(if i == 0 {
                    "ס ט ו ד י ו"
                } else {
                    "מ ע ר כ ת"
                }));
            }
            let active = self.page == page;
            let t = (self.hover_time.elapsed().as_secs_f32() / 0.13).min(1.);
            let a = if self.hover == Some(i) {
                t
            } else if self.last_hover == Some(i) {
                1. - t
            } else {
                0.
            };
            let color = if active {
                BLUE
            } else if self.hover == Some(i) {
                TEXT
            } else {
                MUTED
            };
            rail = rail.child(
                row()
                    .id(("nav", i))
                    .mt(px(4.))
                    .h(px(36.))
                    .flex_shrink_0()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(rgba(0))
                    .px(px(12.))
                    .gap(px(10.))
                    .justify_end()
                    .when(crate::locale::english(), |s| s.justify_start())
                    .when(compact, |s| s.justify_center().px_0())
                    .bg(rgba(0xffffff00 | (a * 14.) as u32))
                    .cursor_pointer()
                    .when(!compact, |s| {
                        s.child(label(name, 13., color).font_weight(FontWeight::MEDIUM))
                    })
                    .child(icon(data, 16., color))
                    .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                        if *over {
                            this.hover = Some(i)
                        } else {
                            this.last_hover = Some(i);
                            if this.hover == Some(i) {
                                this.hover = None;
                            }
                        }
                        this.hover_time = Instant::now();
                        cx.notify();
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.navigate(page);
                        cx.notify();
                    })),
            );
        }
        rail.child(div().flex_1())
            .child(
                row()
                    .id("collapse")
                    .h(px(32.))
                    .when(compact, |d| d.size(px(36.)).self_center().justify_center())
                    .when(!compact, |d| d.px(px(10.)))
                    .rounded(px(8.))
                    .bg(paint(FIELD))
                    .border_1()
                    .border_color(paint(BORDER))
                    .cursor_pointer()
                    .hover(|s| s.bg(paint(BORDER)))
                    .child(icon(
                        if self.compact {
                            glyph!("panel-right-open")
                        } else {
                            glyph!("panel-right-close")
                        },
                        16.,
                        MUTED,
                    ))
                    .when(!compact, |s| {
                        s.child(div().flex_1())
                            .child(label("מזער סרגל ניווט", 11.5, MUTED))
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.compact = !this.compact;
                        this.rail_start = this.rail_width;
                        this.rail_time = Some(Instant::now());
                        cx.notify();
                    })),
            )
            .child(div().my(px(10.)).child(rule()))
            .child(
                row()
                    .h(px(34.))
                    .justify_end()
                    .when(crate::locale::english(), |s| s.justify_start())
                    .when(compact, |s| s.justify_center())
                    .px(px(10.))
                    .gap(px(6.))
                    .bg(paint(FIELD))
                    .border_1()
                    .border_color(paint(LINE))
                    .rounded(px(12.))
                    .when(!compact, |s| {
                        s.child(label(
                            if self.live.connected() || self.live.status == "connecting" {
                                self.live.display()
                            } else {
                                "אין חיבור פעיל".into()
                            },
                            11.,
                            SUBTLE,
                        ))
                    })
                    .child(dot(if self.live.connected() { GREEN } else { SUBTLE }, 6.)),
            )
            .child(
                self.go(
                    "lock",
                    row()
                        .mt(px(8.))
                        .h(px(46.))
                        .gap(px(8.))
                        .justify_center()
                        .px(px(11.))
                        .bg(paint(FIELD))
                        .rounded(px(12.))
                        .border_1()
                        .border_color(paint(LINE))
                        .child(icon(glyph!("lock-keyhole"), 14., MUTED))
                        .when(!compact, |s| {
                            s.child(div().flex_1())
                                .child(
                                    bold(self.state.name(), 12., TEXT)
                                        .max_w(px(132.))
                                        .truncate(),
                                )
                                .child(self.avatar(28.))
                        }),
                    Page::Login,
                    cx,
                ),
            )
            .when(!compact, |s| {
                s.child(
                    center()
                        .gap(px(6.))
                        .mt(px(7.))
                        .child(
                            label(crate::engine::VERSION, 11., MUTED)
                                .font_family("Segoe UI")
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(self.logo(20.)),
                )
            })
    }
    fn palette(&self, cx: &Context<Self>) -> Div {
        let results = self.results();
        let offset = self.selected.saturating_sub(8);
        let mut list = panel()
            .w(px(308. + 112. * self.search_progress()))
            .bg(glass(PANEL, 0.86))
            .p(px(6.))
            .shadow_lg();
        if results.is_empty() {
            list = list.child(center().h(px(52.)).child(label("אין תוצאות", 13., MUTED)));
        }
        for (pos, hit) in results.iter().enumerate().skip(offset).take(9) {
            let hit = hit.clone();
            let data = PAGES[hit.page as usize].2;
            let title = hit.title.clone();
            list = list.child(
                row()
                    .id(("hit", pos))
                    .h(px(38.))
                    .rounded(px(8.))
                    .justify_end()
                    .when(crate::locale::english(), |s| s.justify_start())
                    .px(px(12.))
                    .gap(px(10.))
                    .when(pos == self.selected, |s| {
                        s.bg(paint(0x203044)).border_2().border_color(rgb(0x58a6ff))
                    })
                    .cursor_pointer()
                    .hover(|s| s.bg(paint(BORDER)))
                    .when(hit.action == "restart", |r| {
                        r.child(mono("Ctrl + Shift + R", 11., MUTED))
                            .child(div().flex_1())
                    })
                    .child(label(title, 13., TEXT))
                    .child(icon(data, 15., BLUE))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.search {
                            this.hit(&hit, cx);
                        }
                        cx.notify();
                    })),
            );
        }
        col()
            .absolute()
            .inset_0()
            .top(px(48.))
            .items_center()
            .child(div().absolute().inset_0().occlude().on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.close_search();
                    cx.notify();
                }),
            ))
            .child(
                div()
                    .relative()
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .rounded(px(16.))
                            .bg(crate::ui::frost()),
                    )
                    .child(list.occlude()),
            )
    }
}
fn chip_status(l: &crate::live::Live) -> Div {
    center()
        .gap(px(7.))
        .h(px(28.))
        .px(px(10.))
        .bg(paint(FIELD))
        .rounded(px(8.))
        .border_1()
        .border_color(paint(BORDER))
        .child(dot(
            if l.connected() || (l.own["online"] == true && l.issue.is_empty()) {
                GREEN
            } else {
                RED
            },
            8.,
        ))
        .child(bold(
            if l.own["online"] == true && l.issue.is_empty() {
                "מחובר".to_owned()
            } else {
                l.display()
            },
            11.5,
            TEXT,
        ))
}
fn spring(at: Instant, d: f32, stiffness: f32) -> f32 {
    let t = at.elapsed().as_secs_f32();
    if t >= 0.45 {
        return 0.;
    }
    let w = (stiffness - d * d).sqrt();
    (-d * t).exp() * ((w * t).cos() + d / w * (w * t).sin())
}
impl Render for Studio {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::locale::configure(&self.state.store, window.appearance());
        self.desktop.sync_icons(crate::locale::light());
        if self.page == Page::Security && self.scan.is_none() && !self.state.locked() {
            self.start_scan(cx);
        }
        if self.page == Page::Security && self.scan.as_ref().is_some_and(|s| s.animating()) {
            window.request_animation_frame()
        }
        if let Some(at) = self.live.spin {
            if self.page == Page::Tools && at.elapsed().as_millis() < 320 {
                window.request_animation_frame();
            } else {
                self.live.spin = None;
            }
        }
        if self
            .welcome
            .is_some_and(|at| at.elapsed().as_millis() < 540)
        {
            window.request_animation_frame();
        }
        if let Some((at, _)) = self.tab_motion {
            if at.elapsed().as_millis() < 150 {
                window.request_animation_frame();
            } else {
                self.tab_motion = None;
            }
        }
        if let Some(start) = self.rail_time {
            let residual = spring(start, 17., 420.);
            let end = if self.compact { 68. } else { 232. };
            self.rail_width = end + (self.rail_start - end) * residual;
            if start.elapsed().as_millis() >= 450 {
                self.rail_time = None;
            } else {
                window.request_animation_frame();
            }
        }
        if let Some(t) = self.search_start {
            if t.elapsed().as_millis() < 140 {
                window.request_animation_frame()
            } else {
                self.search_start = None;
                if !self.search {
                    self.query.clear();
                    self.search_edit = Default::default();
                }
            }
        }
        if self.hover_time.elapsed().as_millis() < 130 {
            window.request_animation_frame();
        }
        let t = self
            .transition
            .map_or(1., |at| (at.elapsed().as_secs_f32() / 0.16).min(1.));
        if self
            .transition
            .is_some_and(|at| at.elapsed().as_millis() < 450)
        {
            window.request_animation_frame();
        }
        if let Some(width) = self
            .measure
            .as_mut()
            .and_then(|p| p.frame(window, &self.settings_scroll))
        {
            self.rail_width = width;
        }
        if self.page == Page::Tools && self.live.tool_tab == 2 {
            self.live
                .fields
                .entry("timestamp")
                .or_insert_with(|| (crate::engine::protocol::now() / 1000).to_string());
        }
        self.media_frame(window, cx);
        let t = ease_out(t);
        let root = col()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(paint(CANVAS))
            .font_family("Heebo")
            .text_color(paint(TEXT))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key));
        let content =
            if self.state.busy {
                root.child(
                    center()
                        .size_full()
                        .child(label("בודק את הפרופיל…", 14., MUTED)),
                )
            } else if self.state.locked() {
                root.child(self.login(window, cx))
            } else {
                root.child(self.header(window, cx))
                    .when(
                        matches!(self.update_state, crate::updater::UpdateState::Available(_))
                            && self.page != Page::Settings,
                        |root| root.child(self.update_banner(cx)),
                    )
                    .child(
                        row()
                            .relative()
                            .w_full()
                            .flex_1()
                            .min_h_0()
                            .child(self.grid.clone().cached(
                                StyleRefinement::default().absolute().size_full().inset_0(),
                            ))
                            .child(
                                col()
                                    .relative()
                                    .flex_1()
                                    .min_w_0()
                                    .h_full()
                                    .overflow_hidden()
                                    .opacity(t)
                                    .top(px(6. * (1. - t)))
                                    .left(px((if crate::locale::english() { -4. } else { 4. })
                                        * (1. - t)))
                                    .child(self.screen(
                                        window.viewport_size().width >= px(1024.),
                                        window,
                                        cx,
                                    )),
                            )
                            .child(self.rail(cx)),
                    )
            };
        let picker = self.picker_panel(window, cx);
        content
            .when(
                self.media.voice
                    && !self.state.locked()
                    && self.page != Page::Voice
                    && self.state.store.get(crate::storage::FLOAT, "1") == "1",
                |s| s.child(self.floating_call(cx)),
            )
            .when(!self.state.locked() && self.welcome.is_some(), |s| {
                s.child(self.welcome_panel(cx))
            })
            .when(
                self.welcome.is_none()
                    && !self.state.locked()
                    && !self.search
                    && !self.live.connected(),
                |s| {
                    s.when_some(self.live.suggested.as_ref(), |s, p| {
                        s.child(self.peer_prompt(p, cx))
                    })
                },
            )
            .when(
                !self.state.locked() && (self.search || self.search_start.is_some()),
                |s| {
                    let a = self.search_progress();
                    s.child(self.palette(cx).opacity(a).top(px(48. - 10. * (1. - a))))
                },
            )
            .when(!self.state.status.is_empty() && !self.state.locked(), |s| {
                s.child(
                    row()
                        .flex_shrink_0()
                        .w_full()
                        .min_h(px(28.))
                        .border_t_1()
                        .border_color(paint(LINE))
                        .px(px(12.))
                        .bg(paint(PANEL))
                        .child(icon(glyph!("x"), 12., MUTED))
                        .child(div().flex_1())
                        .child(self.status_view(cx))
                        .id("status-line")
                        .cursor_pointer()
                        .on_click(cx.listener(|s, _, _, cx| {
                            if s.state.status
                                != crate::locale::typed(crate::locale::Message::ErrorFailed)
                            {
                                s.state.status.clear();
                            }
                            cx.notify()
                        })),
                )
            })
            .when_some(
                self.live.pairing.as_ref().filter(|_| !self.state.locked()),
                |s, p| s.child(self.pair_prompt(p, cx)),
            )
            .when_some(
                self.live
                    .forget_confirmation
                    .as_ref()
                    .filter(|_| !self.state.locked()),
                |s, p| s.child(self.forget_device_prompt(p, cx)),
            )
            .when_some(picker, |s, p| s.child(p))
            .when_some(self.feedback.as_deref(), |s, f| s.child(f.view(window, cx)))
    }
}
