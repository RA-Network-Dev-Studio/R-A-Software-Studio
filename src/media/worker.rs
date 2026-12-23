use super::{Command, Controls, Event, audio, rtc, video};
use crate::engine::protocol::text;
use anyhow::{Context, Result, ensure};
use async_channel::{Receiver, Sender};
use serde_json::Value;
use std::{
    collections::{HashMap, VecDeque},
    net::IpAddr,
    sync::{Arc, atomic::Ordering::Relaxed},
    time::Duration,
};
use uuid::Uuid;
use webrtc::peer_connection::sdp::session_description::RTCSessionDescription;
struct Worker {
    local: IpAddr,
    remote: Option<IpAddr>,
    events: Sender<Event>,
    links: HashMap<String, rtc::Link>,
    capture: HashMap<String, video::Capture>,
    audio: Option<audio::Audio>,
    settings: Controls,
    early: HashMap<String, Vec<Value>>,
    closed: VecDeque<String>,
    camera_supported: bool,
}
pub fn spawn(
    own: String,
    remote: String,
    events: Sender<Event>,
    rx: Receiver<Command>,
) -> Result<()> {
    let mut worker = Worker {
        local: own
            .parse()
            .unwrap_or(std::net::Ipv4Addr::UNSPECIFIED.into()),
        remote: remote.parse().ok(),
        events: events.clone(),
        links: Default::default(),
        capture: Default::default(),
        audio: None,
        settings: Default::default(),
        early: Default::default(),
        closed: Default::default(),
        camera_supported: false,
    };
    std::thread::Builder::new()
        .name("studio-rtc".into())
        .spawn(move || {
            let rt = match tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
            {
                Ok(rt) => rt,
                Err(e) => {
                    let _ = events.try_send(Event::Error(e.to_string()));
                    return;
                }
            };
            rt.block_on(async move {
                while let Ok(cmd) = rx.recv().await {
                    if let Err(e) = worker.handle(cmd).await {
                        let _ = events.send(Event::Error(e.to_string())).await;
                    }
                }
                worker.end(false).await;
            });
            rt.shutdown_timeout(Duration::from_secs(1));
        })?;
    Ok(())
}
impl Worker {
    async fn emit(&self, e: Event) {
        let _ = self.events.send(e).await;
    }
    async fn stop(&mut self, id: &str, notify: bool) {
        self.early.remove(id);
        if id == "voice" {
            self.audio = None;
            self.camera_supported = false;
        }
        self.capture.remove(id);
        if let Some(link) = self.links.remove(id) {
            if notify {
                self.emit(Event::Signal(rtc::message(id, "hangup"))).await
            }
            if id != "voice" && id != "screen" {
                self.closed.push_back(id.into());
                if self.closed.len() > 32 {
                    self.closed.pop_front();
                }
            }
            self.emit(Event::Stopped(id.into())).await;
            link.close().await;
        }
    }
    async fn end(&mut self, notify: bool) {
        self.audio = None;
        self.capture.clear();
        self.early.clear();
        let voice_link = self.links.contains_key("voice");
        self.settings.mic = false;
        self.settings.monitor = false;
        for id in self.links.keys().cloned().collect::<Vec<_>>() {
            self.stop(&id, notify).await
        }
        if !voice_link {
            self.emit(Event::Stopped("voice".into())).await;
        }
    }
    fn update_audio(&mut self) -> Result<()> {
        self.audio = None;
        let link = self.links.get("voice");
        if link.is_none() && !self.settings.mic {
            return Ok(());
        }
        let ctl = Arc::new(audio::Controls::default());
        if self.settings.monitor {
            self.audio = Some(
                audio::Session {
                    mic: Some(self.settings.input.clone()),
                    speakers: Some(self.settings.output.clone()),
                    controls: ctl,
                    incoming: async_channel::bounded(1).1,
                    outgoing: async_channel::bounded(1).0,
                    events: self.events.clone(),
                    monitor: true,
                }
                .start()?,
            );
            return Ok(());
        }
        ctl.mute.store(self.settings.muted, Relaxed);
        ctl.deaf.store(self.settings.deaf, Relaxed);
        self.audio = Some(
            audio::Session {
                mic: self.settings.mic.then(|| self.settings.input.clone()),
                speakers: link.map(|_| self.settings.output.clone()),
                controls: ctl,
                incoming: link
                    .map_or_else(|| async_channel::bounded(1).1, |link| link.output.clone()),
                outgoing: link
                    .map_or_else(|| async_channel::bounded(1).0, |link| link.input.clone()),
                events: self.events.clone(),
                monitor: false,
            }
            .start()?,
        );
        Ok(())
    }
    async fn create(&mut self, id: &str, offer: Option<RTCSessionDescription>) -> Result<()> {
        let outgoing = offer.is_none();
        let mut link = rtc::Link::new(id.into(), self.local, outgoing, self.events.clone()).await?;
        let result = link.describe(id, offer).await;
        let mut v = match result {
            Ok(v) => v,
            Err(e) => {
                link.close().await;
                return Err(e);
            }
        };
        v["senderHost"] = self.local.to_string().into();
        if outgoing {
            let pc = Arc::downgrade(&link.pc);
            let events = self.events.clone();
            let key = id.to_owned();
            let generation = link.generation;
            link.jobs.push(tokio::spawn(async move{
 tokio::time::sleep(Duration::from_secs(20)).await;
 if let Some(pc)=pc.upgrade() && pc.remote_description().await.is_none(){
 let _=events.send(Event::Connection(key,generation,webrtc::peer_connection::peer_connection_state::RTCPeerConnectionState::Failed)).await;
 }
 }));
        }
        self.links.insert(id.into(), link);
        self.emit(Event::Signal(v)).await;
        if !outgoing {
            self.flush(id).await?
        }
        if id == "voice" {
            self.update_audio()?
        }
        Ok(())
    }
    async fn flush(&mut self, id: &str) -> Result<()> {
        if let Some(candidates) = self.early.remove(id)
            && let Some(link) = self.links.get(id)
        {
            for c in candidates {
                link.pc
                    .add_ice_candidate(serde_json::from_value(c)?)
                    .await?
            }
        }
        Ok(())
    }
    async fn signal(&mut self, v: Value) -> Result<()> {
        let cam = text(&v, "cameraId");
        let id = if cam.is_empty() {
            text(&v, "mediaKind")
        } else {
            cam
        };
        if !cam.is_empty() && (!self.camera_supported || self.closed.iter().any(|k| k == cam)) {
            return Ok(());
        }
        match text(&v, "signalType") {
            "hangup" => {
                if id == "voice" {
                    self.solo().await?
                } else {
                    self.stop(id, false).await
                }
            }
            "ice-candidate" => {
                let c = v["candidate"].clone();
                if let Some(link) = self.links.get(id)
                    && link.pc.remote_description().await.is_some()
                {
                    link.pc
                        .add_ice_candidate(serde_json::from_value(c)?)
                        .await?
                } else if self.early.len() < 8 {
                    let q = self.early.entry(id.into()).or_default();
                    if q.len() < 64 {
                        q.push(c)
                    }
                }
            }
            kind @ ("answer" | "offer") => {
                let sdp: RTCSessionDescription = serde_json::from_value(v["sdp"].clone())?;
                ensure!(
                    sdp.sdp.lines().filter(|l| l.starts_with("m=")).count() == 1,
                    "unexpected track count"
                );
                if kind == "offer" {
                    if let Some(old) = self.links.get(id) {
                        if !cam.is_empty()
                            || old.offerer && self.remote.is_some_and(|remote| self.local < remote)
                        {
                            return Ok(());
                        }
                        self.stop(id, false).await;
                    }
                    if !cam.is_empty()
                        && let Some(old) = self
                            .links
                            .iter()
                            .find(|(k, l)| k.len() == 36 && !l.offerer)
                            .map(|(k, _)| k.clone())
                    {
                        self.stop(&old, false).await
                    }
                    if id == "voice" {
                        self.camera_supported = v["cameraSupported"] == true;
                    }
                    self.create(id, Some(sdp)).await?;
                } else if let Some(link) = self.links.get(id)
                    && link.offerer
                    && link.pc.remote_description().await.is_none()
                {
                    link.pc.set_remote_description(sdp).await?;
                    if id == "voice" {
                        self.camera_supported = v["cameraSupported"] == true;
                    }
                    self.flush(id).await?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    async fn solo(&mut self) -> Result<()> {
        let joined = self.settings.mic;
        let monitor = self.settings.monitor;
        self.end(false).await;
        self.settings.mic = joined;
        self.settings.monitor = monitor;
        self.update_audio()
    }
    async fn handle(&mut self, cmd: Command) -> Result<()> {
        match cmd {
            Command::Signal(v) => self.signal(v).await?,
            Command::Set(settings) => {
                let restart = self.settings.input != settings.input
                    || self.settings.output != settings.output
                    || self.settings.monitor != settings.monitor
                    || self.settings.mic != settings.mic
                    || self.audio.is_none();
                self.settings = settings;
                if !self.settings.link && self.links.contains_key("voice") {
                    self.solo().await?;
                } else if self.settings.mic
                    && self.settings.link
                    && self.remote.is_some()
                    && !self.links.contains_key("voice")
                {
                    if let Err(e) = self.create("voice", None).await {
                        self.solo().await?;
                        return Err(e);
                    }
                } else if restart {
                    self.update_audio()?
                } else if !self.settings.monitor
                    && let Some(a) = &self.audio
                {
                    a.0.mute.store(self.settings.muted, Relaxed);
                    a.0.deaf.store(self.settings.deaf, Relaxed);
                }
            }
            Command::Share(source) => {
                let screen = source != video::Source::Camera;
                if !screen {
                    ensure!(
                        self.camera_supported && self.links.contains_key("voice"),
                        "המצלמה דורשת שיחת קול תואמת"
                    )
                }
                if let Some(id) = self
                    .capture
                    .keys()
                    .find(|k| (k.as_str() == "screen") == screen)
                    .cloned()
                {
                    self.stop(&id, true).await
                } else {
                    let id = if screen {
                        "screen".to_string()
                    } else {
                        Uuid::new_v4().to_string()
                    };
                    if self.links.contains_key(&id) {
                        self.stop(&id, true).await;
                    }
                    self.create(&id, None).await?;
                    let tx = self
                        .links
                        .get(&id)
                        .context("capture connection")?
                        .input
                        .clone();
                    match video::start(source, id.clone(), tx, self.events.clone()) {
                        Ok(cap) => {
                            self.capture.insert(id.clone(), cap);
                            self.emit(Event::Sharing(id)).await
                        }
                        Err(e) => {
                            self.stop(&id, true).await;
                            return Err(e);
                        }
                    }
                }
            }
            Command::Failed(id, generation) => {
                if self
                    .links
                    .get(&id)
                    .is_some_and(|l| generation.is_none_or(|g| g == l.generation))
                {
                    if id == "voice" {
                        self.solo().await?;
                    } else {
                        self.stop(&id, true).await
                    }
                }
            }
            Command::End => self.end(true).await,
        }
        Ok(())
    }
}

#[test]
fn removing_a_voice_link_preserves_private_monitoring() -> Result<()> {
    let (events, _) = async_channel::bounded(1);
    let mut worker = Worker {
        local: std::net::Ipv4Addr::UNSPECIFIED.into(),
        remote: None,
        events,
        links: Default::default(),
        capture: Default::default(),
        audio: None,
        settings: Controls {
            mic: true,
            monitor: true,
            ..Default::default()
        },
        early: Default::default(),
        closed: Default::default(),
        camera_supported: true,
    };
    tokio::runtime::Builder::new_current_thread()
        .build()?
        .block_on(worker.stop("voice", false));
    assert!(worker.settings.mic && worker.settings.monitor);
    assert!(!worker.camera_supported);
    Ok(())
}
