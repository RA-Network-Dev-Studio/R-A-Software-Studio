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
                self.joined = true;
                self.ctl.mic = true;
                self.status = "מתחבר…".into()
            }
            "end" => {
                self.joined = false;
                self.ctl.mic = false;
                self.queue(Command::End);
                return;
            }
            "mute" => {
                self.ctl.muted = !self.ctl.muted;
                self.muted = self.ctl.muted;
            }
            "deaf" => self.ctl.deaf = !self.ctl.deaf,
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
                m.queue(Command::End)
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
                m.meters = (input, output, active);
                if self.page != Page::Voice && now() / 1000 == (now() - 50) / 1000 {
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
        let mut devices = row().gap(px(8.)).flex_wrap();
        for (i, (label_text, name)) in [("מיקרופון", &m.ctl.input), ("רמקולים", &m.ctl.output)]
            .into_iter()
            .enumerate()
        {
            devices = devices
                .child(self.action(("device", i), label_text, cx, move |s, _| {
                    s.media.select = if s.media.select == Some(i) {
                        None
                    } else {
                        Some(i)
                    };
                    s.media.devices = None;
                }))
                .child(
                    label(
                        if name.is_empty() {
                            "ברירת מחדל".to_owned()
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
                            label(
                                if crate::locale::english() {
                                    "Waiting for peers to join…"
                                } else {
                                    "ממתין לעמיתים להצטרף…"
                                },
                                13.,
                                BLUE,
                            )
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
            .flex_wrap()
            .gap(px(8.))
            .p(px(8.))
            .rounded(px(16.))
            .border_1()
            .border_color(paint(BORDER))
            .bg(paint(0x0b111a));
        for (key, title, on) in [
            ("call", "התחל שיחת קול", !m.joined),
            (
                "mute",
                if m.muted {
                    "הפעל מיקרופון"
                } else {
                    "השתק מיקרופון"
                },
                m.voice,
            ),
            (
                "deaf",
                if m.ctl.deaf {
                    "הפעל שמע"
                } else {
                    "השתקה מלאה"
                },
                m.playing,
            ),
            (
                "camera",
                if m.camera.is_some() {
                    "כבה מצלמה"
                } else {
                    "מצלמה"
                },
                m.playing && self.live.connected(),
            ),
            (
                "screen",
                if m.sharing {
                    "הפסק שיתוף"
                } else {
                    "שתף מסך"
                },
                self.live.connected(),
            ),
            (
                "end",
                "סיום",
                m.playing || m.joined || m.sharing || !m.frames.is_empty(),
            ),
        ] {
            if on {
                let (symbol, tint, background) = match key {
                    "call" => (glyph!("phone"), GREEN, 0x0d3026),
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
                actions = actions.child(
                    center()
                        .id(key)
                        .cursor_pointer()
                        .gap(px(7.))
                        .px(px(12.))
                        .h(px(36.))
                        .rounded(px(9.))
                        .border_1()
                        .border_color(paint(if tint == TEXT || tint == MUTED {
                            BORDER
                        } else {
                            tint
                        }))
                        .bg(paint(background))
                        .hover(|s| s.bg(paint(BORDER)))
                        .active(|s| s.opacity(0.74))
                        .when(key != "camera", |d| d.child(bold(title, 12., tint)))
                        .when(key == "camera", |d| d.w(px(38.)).px_0().gap_0())
                        .child(icon(symbol, 15., tint))
                        .on_click(cx.listener(move |s, _, _, cx| {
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
                        "ברירת מחדל",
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
                    m.status.clone(),
                    12.,
                    if m.status == "מחובר" {
                        GREEN
                    } else {
                        AMBER
                    },
                )
                .truncate(),
            )
            .child(center().child(actions))
    }
    pub fn floating_call(&self, cx: &Context<Self>) -> Div {
        let elapsed = (now() - self.media.started).max(0) / 1000;
        center()
            .absolute()
            .bottom(px(20.))
            .when(locale::english(), |s| s.right(px(20.)))
            .when(!locale::english(), |s| s.left(px(20.)))
            .w(px(328.))
            .child(
                row()
                    .rounded(px(14.))
                    .border_1()
                    .border_color(paint(BORDER))
                    .bg(paint(PANEL))
                    .p(px(8.))
                    .gap(px(8.))
                    .child(dot(if self.media.muted { AMBER } else { GREEN }, 8.))
                    .child(mono(
                        format!("{:02}:{:02}", elapsed / 60, elapsed % 60),
                        12.,
                        TEXT,
                    ))
                    .child(self.action("go-call", "שיחה", cx, |v, _| v.navigate(Page::Voice)))
                    .child(self.action(
                        "mute-call",
                        if self.media.muted {
                            "הפעל מיקרופון"
                        } else {
                            "השתקה"
                        },
                        cx,
                        |v, _| v.media.command("mute"),
                    ))
                    .child(self.action("end-call", "סיום", cx, |v, _| v.media.command("end"))),
            )
    }
}
