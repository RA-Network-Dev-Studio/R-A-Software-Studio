mod audio;
mod dsp;
mod picker;
mod rtc;
mod video;
mod worker;
use crate::{
    engine::protocol::{now, text},
    locale,
    shell::{Page, Studio},
    ui::*,
};
use gpui::{prelude::*, *};
use serde_json::Value;
use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
};
use uuid::Uuid;
use webrtc::peer_connection::peer_connection_state::RTCPeerConnectionState as State;

#[derive(Clone, Default)]
struct Controls {
    mic: bool,
    monitor: bool,
    link: bool,
    muted: bool,
    deaf: bool,
    input: String,
    output: String,
}
enum Command {
    Signal(Value),
    Set(Controls),
    Share(video::Source),
    End,
    Failed(String, Option<Uuid>),
}
enum Event {
    Signal(Value),
    Connection(String, Uuid, State),
    AudioReady(bool),
    AudioFailed(String),
    Level(f32, f32, bool),
    Error(String),
    Sharing(String),
    CaptureFailed(String, String),
    Stopped(String),
    Frame(String, bool, Arc<RenderImage>),
}
#[derive(Default)]
pub struct Media {
    pub voice: bool,
    pub muted: bool,
    pub playing: bool,
    pub started: i64,
    joined: bool,
    announced: bool,
    watching: bool,
    audible_peer: bool,
    cue: Option<crate::sound::Cue>,
    mini_drag: Option<Point<Pixels>>,
    dock_hover: Option<(&'static str, bool, std::time::Instant)>,
    ctl: Controls,
    tx: Option<async_channel::Sender<Command>>,
    pending: VecDeque<Command>,
    generation: u64,
    meters: (f32, f32, bool),
    frames: HashMap<String, (bool, Arc<RenderImage>)>,
    retired: Vec<Arc<RenderImage>>,
    camera: Option<String>,
    sharing: bool,
    status: String,
    devices: Option<[Vec<String>; 2]>,
    loading: bool,
    pub(crate) picker: Option<picker::Picker>,
    select: Option<usize>,
}
impl Media {
    pub fn reset(&mut self) {
        let generation = self.generation.wrapping_add(1);
        let mut retired = std::mem::take(&mut self.retired);
        if let Some(picker) = self.picker.take() {
            picker.retire(&mut retired);
        }
        retired.extend(self.frames.drain().map(|(_, (_, frame))| frame));
        *self = Self {
            generation,
            retired,
            ..Default::default()
        };
    }
    pub(crate) fn deafened(&self) -> bool {
        self.ctl.deaf
    }
    pub(crate) fn monitoring(&self) -> bool {
        self.ctl.monitor
    }
    pub(crate) fn speaking(&self) -> bool {
        self.meters.2 || self.meters.1 > 0.06
    }
    pub fn room(&self) -> bool {
        self.joined
    }
    pub fn rebind(&mut self) {
        let ctl = self.ctl.clone();
        let announced = self.announced;
        let watching = self.watching;
        let joined = self.joined;
        self.reset();
        self.ctl = Controls { link: false, ..ctl };
        self.muted = self.ctl.muted;
        self.announced = announced;
        self.watching = watching;
        self.joined = joined;
        if self.ctl.mic {
            self.queue(Command::Set(self.ctl.clone()));
        }
    }
    fn queue(&mut self, c: Command) {
        if self.pending.len() < 96 {
            self.pending.push_back(c)
        } else {
            self.status = "תור המדיה מלא".into()
        }
    }
    pub fn signal(&mut self, peer: &str, v: Value) {
        if !peer.is_empty() {
            self.queue(Command::Signal(v))
        }
    }
    pub fn command(&mut self, key: &str) {
        match key {
            "call" => {
                if !self.joined {
                    self.cue = Some(crate::sound::Cue::Join);
                }
                self.joined = true;
                self.ctl.mic = true;
                self.status = locale::message("voice.connecting").into()
            }
            "end" => {
                if self.joined {
                    self.cue = Some(crate::sound::Cue::Leave);
                }
                self.joined = false;
                self.ctl.mic = false;
                self.ctl.monitor = false;
                self.queue(Command::End);
                return;
            }
            "mic-test" if self.joined => self.ctl.monitor = !self.ctl.monitor,
            "mute" if !self.ctl.monitor => {
                self.ctl.muted = !self.ctl.muted;
                self.muted = self.ctl.muted;
                self.cue = Some(if self.muted {
                    crate::sound::Cue::Mute
                } else {
                    crate::sound::Cue::Unmute
                });
            }
            "deaf" if !self.ctl.monitor => self.ctl.deaf = !self.ctl.deaf,
            "camera" => {
                self.queue(Command::Share(video::Source::Camera));
                return;
            }
            "screen" if self.sharing => {
                self.queue(Command::Failed("screen".into(), None));
                return;
            }
            _ => return,
        }
        self.queue(Command::Set(self.ctl.clone()));
    }
    fn choose(&mut self, index: usize, name: String) {
        self.select = None;
        match index {
            0 => self.ctl.input = name,
            1 => self.ctl.output = name,
            _ => return,
        }
        if self.joined && index == 0 {
            self.ctl.mic = true;
        }
        if self.playing || self.ctl.mic {
            self.queue(Command::Set(self.ctl.clone()));
        }
    }
}
struct MiniDrag;

impl Render for MiniDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}
const MINI_POSITION: &str = "voice-mini-position";

impl Studio {
    fn media_event(&mut self, event: Event, cx: &mut Context<Self>) {
        let m = &mut self.media;
        match event {
            Event::Signal(v) => self.send(v),
            Event::AudioReady(mic) => {
                if mic && !m.voice {
                    m.started = now()
                }
                m.voice = mic;
                m.playing = true;
            }
            Event::AudioFailed(err) => {
                m.voice = false;
                m.playing = false;
                m.ctl.mic = false;
                m.status = err;
                if m.ctl.monitor {
                    m.ctl.monitor = false;
                    m.ctl.mic = m.joined;
                    m.queue(Command::Set(m.ctl.clone()));
                } else {
                    m.queue(Command::End)
                }
            }
            Event::Error(err) => {
                m.status = err;
                if !m.voice {
                    m.ctl.mic = false
                }
            }
            Event::Connection(id, g, state) => match state {
                State::Connected => {
                    m.status = "מחובר".into();
                }
                State::Disconnected => m.status = "החיבור נקטע, מנסה להתחבר מחדש".into(),
                State::Failed => {
                    m.status = "חיבור המדיה נכשל".into();
                    m.queue(Command::Failed(id, Some(g)))
                }
                _ => {}
            },
            Event::Level(input, output, active) => {
                let speaking = m.speaking();
                m.meters = (input, output, active);
                if self.page != Page::Voice
                    && speaking == m.speaking()
                    && now() / 1000 == (now() - 50) / 1000
                {
                    return;
                }
            }
            Event::Sharing(id) => {
                if id == "screen" {
                    m.sharing = true
                } else {
                    m.camera = Some(id)
                }
            }
            Event::CaptureFailed(id, err) => {
                m.status = err;
                m.queue(Command::Failed(id, None))
            }
            Event::Stopped(id) => {
                if id == "voice" {
                    m.playing = false;
                    m.voice = false;
                    m.meters = Default::default();
                }
                if id == "screen" {
                    m.sharing = false;
                }
                if m.camera.as_ref() == Some(&id) {
                    m.camera = None
                }
                if let Some((_, old)) = m.frames.remove(&id) {
                    cx.drop_image(old, None)
                }
                if !m.playing && !m.sharing && m.status == "מחובר" {
                    m.status.clear()
                }
            }
            Event::Frame(id, local, image) => {
                if self.page != Page::Voice {
                    return;
                }
                if let Some((_, old)) = m.frames.insert(id, (local, image)) {
                    cx.drop_image(old, None)
                }
            }
        }
        cx.notify()
    }
    pub fn media_frame(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        for frame in self.media.retired.drain(..) {
            let _ = w.drop_image(frame);
        }
        if self.state.locked() {
            return;
        }
        let linked = self.live.connected() && self.live.voice_peer;
        let watch = self.page == Page::Voice || self.media.room();
        let m = &mut self.media;
        let audible_peer = m.joined && linked;
        if m.audible_peer != audible_peer {
            m.audible_peer = audible_peer;
            if m.joined && m.cue.is_none() {
                m.cue = Some(if audible_peer {
                    crate::sound::Cue::PeerJoin
                } else {
                    crate::sound::Cue::PeerLeft
                });
            }
        }
        if let Some(cue) = m.cue.take()
            && self.state.store.notice.sound_preset != "mute"
        {
            crate::desktop::Desktop::play_cue(cue, self.state.store.notice.volume);
        }
        if (m.announced != m.joined || m.watching != watch)
            && self
                .engine
                .send(
                    serde_json::json!({"type":"LOCAL_VOICE_ROOM","joined":m.joined,"watch":watch}),
                )
                .is_ok()
        {
            m.announced = m.joined;
            m.watching = watch;
        }
        if m.ctl.link != linked {
            m.ctl.link = linked;
            if m.ctl.mic || m.tx.is_some() {
                m.queue(Command::Set(m.ctl.clone()));
            }
        }
        if self.page == Page::Voice && m.devices.is_none() && !m.loading {
            m.loading = true;
            let generation = m.generation;
            cx.spawn(async move |this, cx| {
                let devices = cx
                    .background_executor()
                    .spawn(async { [audio::names(true), audio::names(false)] })
                    .await;
                let _ = this.update(cx, |s, cx| {
                    if s.media.generation == generation {
                        s.media.devices = Some(devices);
                        s.media.loading = false;
                        cx.notify()
                    }
                });
            })
            .detach();
        }
        if m.dock_hover
            .is_some_and(|(_, _, start)| start.elapsed().as_millis() < 140)
        {
            w.request_animation_frame();
        }
        if m.pending.is_empty() {
            return;
        }
        if m.tx.is_none() {
            let (tx, commands) = async_channel::bounded(96);
            let (events, rx) = async_channel::bounded(32);
            if let Err(e) = worker::spawn(
                text(&self.live.own, "tailscaleIp").into(),
                text(&self.live.peer, "tailscaleIp").into(),
                events,
                commands,
            ) {
                m.status = e.to_string();
                m.pending.clear();
                m.ctl.mic = false;
                return;
            }
            m.tx = Some(tx);
            m.generation = m.generation.wrapping_add(1);
            m.loading = false;
            let generation = m.generation;
            cx.spawn(async move |this, cx| {
                while let Ok(event) = rx.recv().await {
                    if !matches!(
                        this.update(cx, |s, cx| {
                            if s.media.generation != generation || s.state.locked() {
                                return false;
                            }
                            s.media_event(event, cx);
                            true
                        }),
                        Ok(true)
                    ) {
                        break;
                    }
                }
            })
            .detach();
        }
        if let Some(tx) = &m.tx {
            let mut release = false;
            while let Some(cmd) = m.pending.pop_front() {
                release = matches!(&cmd, Command::End) && !m.joined;
                if tx.try_send(cmd).is_err() {
                    m.status = "שירות המדיה אינו זמין".into();
                    break;
                }
                if release {
                    break;
                }
            }
            if release {
                m.pending.clear();
                m.tx = None;
            }
        }
    }
    pub fn native_call(&self, cx: &Context<Self>) -> Div {
        let m = &self.media;
        let meter = |level: f32, active: bool| {
            div()
                .w(px(96.))
                .h(px(5.))
                .rounded_full()
                .bg(paint(BORDER))
                .child(
                    div()
                        .rounded_full()
                        .h_full()
                        .w(relative((level * 5.).sqrt().min(1.)))
                        .bg(paint(if active { GREEN } else { BLUE })),
                )
        };
        let mut devices = row()
            .gap(px(8.))
            .flex_wrap()
            .when(locale::english(), |d| d.flex_row())
            .when(!locale::english(), |d| d.flex_row_reverse());
        for (i, (label_text, name)) in [
            (locale::message("voice.mic"), &m.ctl.input),
            (locale::message("voice.speaker"), &m.ctl.output),
        ]
        .into_iter()
        .enumerate()
        {
            devices = devices
                .child(
                    self.button(
                        if i == 0 {
                            "mic-device"
                        } else {
                            "speaker-device"
                        },
                        center()
                            .rounded_full()
                            .bg(glass(BLUE, 0.10))
                            .gap(px(6.))
                            .px(px(11.))
                            .h(px(32.))
                            .child(icon(
                                if i == 0 {
                                    glyph!("mic")
                                } else {
                                    glyph!("headphones")
                                },
                                14.,
                                BLUE,
                            ))
                            .child(label(label_text, 12., TEXT)),
                        cx,
                        move |s, _| {
                            s.media.select = if s.media.select == Some(i) {
                                None
                            } else {
                                Some(i)
                            };
                            s.media.devices = None;
                            Ok(())
                        },
                    ),
                )
                .child(
                    label(
                        if name.is_empty() {
                            locale::message("voice.default_device").to_owned()
                        } else {
                            name.clone()
                        },
                        12.,
                        MUTED,
                    )
                    .max_w(px(148.))
                    .truncate(),
                );
            if i != 2 {
                devices = devices.child(if i == 0 {
                    meter(m.meters.0, m.meters.2)
                } else {
                    meter(m.meters.1, false)
                })
            }
        }
        let mut area = row().flex_1().min_h_0().gap(px(10.));
        let picture = |frame: &Arc<RenderImage>| {
            img(frame.clone())
                .size_full()
                .object_fit(ObjectFit::Contain)
        };
        let mut main = center()
            .flex_1()
            .min_w_0()
            .h_full()
            .bg(paint(0x060709))
            .rounded(px(16.))
            .overflow_hidden();
        if let Some((_, frame)) = m
            .frames
            .get("screen")
            .or_else(|| m.frames.values().find(|(local, _)| !*local))
            .or_else(|| m.frames.values().next())
        {
            main = main.child(picture(frame))
        } else {
            main = main.child(
                col()
                    .gap(px(12.))
                    .items_center()
                    .child(
                        center()
                            .size(px(74.))
                            .rounded_full()
                            .border_2()
                            .border_color(glass(
                                if m.meters.2 { GREEN } else { BLUE },
                                (0.25 + m.meters.0 * 2.).min(1.),
                            ))
                            .bg(glass(BLUE, 0.08))
                            .child(icon(
                                glyph!("headphones"),
                                34.,
                                if m.meters.2 { GREEN } else { BLUE },
                            )),
                    )
                    .child(bold(
                        if self.live.voice_peer {
                            self.live.display()
                        } else {
                            self.state.name()
                        },
                        18.,
                        TEXT,
                    ))
                    .when(m.joined && !self.live.voice_peer, |d| {
                        d.child(
                            label(locale::message("voice.waiting"), 13., BLUE)
                                .bg(glass(BLUE, 0.12))
                                .rounded_full()
                                .px(px(12.))
                                .py(px(5.)),
                        )
                    }),
            )
        }
        area = area.child(main);
        if m.frames.len() > 1 {
            let mut side = col().w(px(210.)).gap(px(8.));
            for (id, (local, frame)) in &m.frames {
                if id != "screen" && (*local || m.frames.contains_key("screen")) {
                    side = side.child(div().h(px(140.)).child(picture(frame)))
                }
            }
            area = area.child(side);
        }
        let mut actions = center()
            .flex_shrink_0()
            .when(locale::english(), |d| d.flex_row())
            .when(!locale::english(), |d| d.flex_row_reverse())
            .gap(px(6.))
            .p(px(8.))
            .rounded(px(16.))
            .border_1()
            .border_color(glass(BLUE, 0.39))
            .bg(frost());
        for (key, title, on) in [
            ("call", locale::message("voice.join"), !m.joined),
            (
                "mic-test",
                locale::message(if m.ctl.monitor {
                    "voice.test_stop"
                } else {
                    "voice.test"
                }),
                m.joined,
            ),
            (
                "mute",
                locale::message(if m.muted {
                    "voice.unmute"
                } else {
                    "voice.mute"
                }),
                m.voice && !m.ctl.monitor,
            ),
            (
                "deaf",
                locale::message(if m.ctl.deaf {
                    "voice.undeafen"
                } else {
                    "voice.deafen"
                }),
                m.playing && !m.ctl.monitor,
            ),
            (
                "camera",
                locale::message("voice.camera"),
                m.playing && self.live.connected(),
            ),
            (
                "screen",
                locale::message(if m.sharing {
                    "voice.unshare"
                } else {
                    "voice.share"
                }),
                self.live.connected(),
            ),
            (
                "end",
                locale::message("voice.end"),
                m.playing || m.joined || m.sharing || !m.frames.is_empty(),
            ),
        ] {
            if on || key != "call" {
                let (symbol, tint, background) = match key {
                    "call" => (glyph!("phone"), GREEN, 0x0d3026),
                    "mic-test" => (
                        glyph!("activity"),
                        if m.ctl.monitor { BLUE } else { TEXT },
                        FIELD,
                    ),
                    "mute" => (glyph!("mic"), if m.muted { RED } else { TEXT }, FIELD),
                    "deaf" => (
                        glyph!("headphones"),
                        if m.ctl.deaf { RED } else { TEXT },
                        FIELD,
                    ),
                    "screen" => (
                        glyph!("monitor-up"),
                        if m.sharing { BLUE } else { TEXT },
                        FIELD,
                    ),
                    "camera" => (
                        if m.camera.is_some() {
                            glyph!("camera")
                        } else {
                            glyph!("video-off")
                        },
                        if m.camera.is_some() { BLUE } else { MUTED },
                        FIELD,
                    ),
                    _ => (glyph!("phone"), RED, 0x371a20),
                };
                let hover = m.dock_hover.filter(|(id, _, _)| *id == key).map_or(
                    0.,
                    |(_, hovered, started)| {
                        let t = ease_out(started.elapsed().as_secs_f32() / 0.14);
                        if hovered { t } else { 1. - t }
                    },
                );
                actions = actions.child(
                    center()
                        .id(key)
                        .when(on, |d| d.cursor_pointer())
                        .when(!on, |d| d.opacity(0.42))
                        .gap(px(5.))
                        .px(px(9.))
                        .h(px(36.))
                        .rounded_full()
                        .border_1()
                        .border_color(paint(if tint == TEXT || tint == MUTED {
                            BORDER
                        } else {
                            tint
                        }))
                        .bg(paint(background))
                        .child(
                            div()
                                .absolute()
                                .inset_0()
                                .rounded_full()
                                .bg(glass(BLUE, 0.17 * hover)),
                        )
                        .on_hover(cx.listener(move |s, hovered, _, cx| {
                            if on {
                                s.media.dock_hover =
                                    Some((key, *hovered, std::time::Instant::now()));
                                cx.notify();
                            }
                        }))
                        .active(|s| s.opacity(0.74))
                        .when(key != "camera", |d| {
                            d.w(px(if key == "end" { 63. } else { 105. }))
                                .child(bold(title, 11., tint))
                        })
                        .when(key == "camera", |d| d.w(px(38.)).px_0().gap_0())
                        .child(icon(symbol, 15., tint))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            if !on {
                                return;
                            }
                            s.live.focus = None;
                            if key == "screen" && !s.media.sharing {
                                s.open_picker(cx)
                            } else {
                                s.media.command(key)
                            }
                            cx.notify()
                        })),
                )
            }
        }
        col()
            .flex_1()
            .min_h_0()
            .gap(px(12.))
            .child(devices)
            .when_some(m.select, |s, i| {
                let mut list = col()
                    .id("device-choices")
                    .max_h(px(130.))
                    .gap(px(4.))
                    .overflow_y_scroll();
                if i != 2 {
                    list = list.child(self.action(
                        "system-device",
                        locale::message("voice.default_device"),
                        cx,
                        move |s, _| s.media.choose(i, String::new()),
                    ))
                }
                if let Some(options) = &m.devices {
                    for (j, name) in options[i].iter().enumerate() {
                        let value = name.clone();
                        list = list.child(
                            row()
                                .id(("choice", j))
                                .cursor_pointer()
                                .p(px(6.))
                                .hover(|s| s.bg(paint(FIELD)))
                                .child(label(name.clone(), 13., TEXT))
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    s.media.choose(i, value.clone());
                                    cx.notify()
                                })),
                        )
                    }
                }
                s.child(list)
            })
            .child(area)
            .child(
                label(
                    if m.ctl.monitor {
                        locale::message("voice.monitor_status").to_owned()
                    } else {
                        m.status.clone()
                    },
                    12.,
                    if m.status == "מחובר" {
                        GREEN
                    } else {
                        AMBER
                    },
                )
                .truncate(),
            )
            .child(center().child(actions.with_animation(
                "voice-dock-enter",
                Animation::new(std::time::Duration::from_millis(140)),
                |d, t| d.opacity(0.68 + 0.32 * ease_out(t)),
            )))
    }
    pub fn floating_call(&self, cx: &Context<Self>) -> impl IntoElement {
        let elapsed = (now() - self.media.started).max(0) / 1000;
        let corner = self
            .state
            .store
            .get(MINI_POSITION, if locale::english() { "br" } else { "bl" });
        let dragging = self.media.mini_drag;
        let (left_rail, right_rail) = if locale::english() {
            (px(self.rail_width), px(0.))
        } else {
            (px(0.), px(self.rail_width))
        };
        let controls = [
            ("voice.return", glyph!("headphones"), "return"),
            ("voice.mute", glyph!("mic"), "mute"),
            ("voice.deafen", glyph!("headphones"), "deaf"),
            ("voice.end", glyph!("phone"), "end"),
        ];
        div()
            .absolute()
            .inset_0()
            .id("mini-drag-area")
            .on_drop(cx.listener(move |s, _: &MiniDrag, w, cx| {
                if let Some(point) = s.media.mini_drag.take() {
                    let size = w.viewport_size();
                    let corner = match (
                        point.x + px(164.) >= (size.width + left_rail - right_rail) / 2.,
                        point.y + px(25.) >= size.height / 2.,
                    ) {
                        (true, true) => "br",
                        (true, false) => "tr",
                        (false, true) => "bl",
                        (false, false) => "tl",
                    };
                    let _ = s.state.store.put(MINI_POSITION, corner);
                    cx.notify();
                }
            }))
            .child(
                row()
                    .absolute()
                    .w(px(328.))
                    .h(px(52.))
                    .justify_between()
                    .when_some(dragging, |d, p| d.top(p.y).left(p.x))
                    .when(dragging.is_none(), |d| {
                        d.when(corner.starts_with('t'), |d| d.top(px(62.)))
                            .when(!corner.starts_with('t'), |d| d.bottom(px(20.)))
                            .when(corner.ends_with('r'), |d| d.right(px(20.) + right_rail))
                            .when(!corner.ends_with('r'), |d| d.left(px(20.) + left_rail))
                    })
                    .rounded(px(18.))
                    .border_1()
                    .border_color(glass(BLUE, 0.48))
                    .bg(glass(PANEL, 0.96))
                    .px(px(8.))
                    .child(
                        center()
                            .id("mini-grip")
                            .cursor_move()
                            .size(px(34.))
                            .rounded_full()
                            .border_1()
                            .border_color(glass(
                                BLUE,
                                if self.media.speaking() { 1. } else { 0.26 },
                            ))
                            .child(self.avatar(25.))
                            .on_drag(MiniDrag, |_, _, _, cx| cx.new(|_| MiniDrag))
                            .on_drag_move(cx.listener(
                                move |s, drag: &DragMoveEvent<MiniDrag>, w, cx| {
                                    let size = w.viewport_size();
                                    let cursor = drag.event.position;
                                    s.media.mini_drag = Some(point(
                                        (cursor.x - px(24.)).clamp(
                                            left_rail + px(6.),
                                            (size.width - right_rail - px(334.))
                                                .max(left_rail + px(6.)),
                                        ),
                                        (cursor.y - px(25.))
                                            .clamp(px(62.), (size.height - px(58.)).max(px(62.))),
                                    ));
                                    cx.notify();
                                },
                            )),
                    )
                    .child(mono(
                        format!("{:02}:{:02}", elapsed / 60, elapsed % 60),
                        11.,
                        TEXT,
                    ))
                    .children(controls.map(|(id, symbol, command)| {
                        let tint = if command == "end"
                            || (command == "mute" && self.media.muted)
                            || (command == "deaf" && self.media.ctl.deaf)
                        {
                            RED
                        } else {
                            BLUE
                        };
                        self.button(
                            id,
                            center()
                                .gap(px(4.))
                                .px(px(7.))
                                .h(px(32.))
                                .rounded_full()
                                .bg(glass(tint, 0.09))
                                .child(icon(symbol, 13., tint))
                                .child(label(locale::message(id), 10., TEXT)),
                            cx,
                            move |s, _| {
                                if command == "return" {
                                    s.navigate(Page::Voice);
                                } else {
                                    s.media.command(command);
                                }
                                Ok(())
                            },
                        )
                    })),
            )
    }
}

#[core::prelude::v1::test]
fn microphone_monitor_preserves_room_controls() {
    let mut media = Media::default();
    media.command("mic-test");
    assert!(!media.ctl.monitor);
    media.command("call");
    media.command("mute");
    media.command("deaf");
    media.command("mic-test");
    assert!(media.ctl.monitor && media.ctl.muted && media.ctl.deaf);
    media.command("mute");
    media.command("deaf");
    media.command("mic-test");
    assert!(!media.ctl.monitor && media.ctl.muted && media.ctl.deaf);
    media.command("mic-test");
    media.command("end");
    assert!(!media.room() && !media.ctl.monitor);
}
