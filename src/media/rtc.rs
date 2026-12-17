use super::{Event, dsp::Packet};
use crate::engine::protocol::now;
use anyhow::{Context, Result, ensure};
use async_channel::{Receiver, Sender};
use bytes::Bytes;
use serde_json::{Value, json};
use std::{net::IpAddr, sync::Arc, time::Duration};
use tokio::time::timeout;
use webrtc::{
    api::{
        APIBuilder,
        interceptor_registry::register_default_interceptors,
        media_engine::{MIME_TYPE_H264, MIME_TYPE_OPUS, MediaEngine},
        setting_engine::SettingEngine,
    },
    interceptor::registry::Registry,
    media::Sample,
    peer_connection::{
        RTCPeerConnection, peer_connection_state::RTCPeerConnectionState,
        sdp::session_description::RTCSessionDescription,
    },
    rtp::{codecs::h264::H264Packet, packetizer::Depacketizer},
    rtp_transceiver::rtp_codec::{RTCRtpCodecCapability, RTCRtpCodecParameters, RTPCodecType},
    track::{
        track_local::track_local_static_sample::TrackLocalStaticSample, track_remote::TrackRemote,
    },
};

pub fn message(id: &str, kind: &str) -> Value {
    let mut v = json!({"type":"WEBRTC_SIGNAL","mediaKind":if id=="screen"{"screen"}else{"voice"},"signalType":kind,"timestamp":now()});
    if id == "voice" {
        v["cameraSupported"] = json!(true)
    } else if id != "screen" {
        v["cameraId"] = json!(id)
    }
    v
}
pub struct Link {
    pub pc: Arc<RTCPeerConnection>,
    pub generation: uuid::Uuid,
    pub offerer: bool,
    pub input: Sender<Bytes>,
    pub output: Receiver<Packet>,
    pub jobs: Vec<tokio::task::JoinHandle<()>>,
}
impl Link {
    pub async fn close(self) {
        for j in self.jobs {
            j.abort()
        }
        let _ = self.pc.close().await;
    }
    pub async fn new(id: String, ip: IpAddr, offerer: bool, events: Sender<Event>) -> Result<Self> {
        let audio = id == "voice";
        let generation = uuid::Uuid::new_v4();
        let mut engine = MediaEngine::default();
        let codec = if audio {
            RTCRtpCodecCapability {
                mime_type: MIME_TYPE_OPUS.into(),
                clock_rate: 48000,
                channels: 2,
                sdp_fmtp_line:
                    "minptime=10;useinbandfec=1;usedtx=1;stereo=0;maxaveragebitrate=96000".into(),
                ..Default::default()
            }
        } else {
            RTCRtpCodecCapability {
                mime_type: MIME_TYPE_H264.into(),
                clock_rate: 90000,
                sdp_fmtp_line:
                    "level-asymmetry-allowed=1;packetization-mode=1;profile-level-id=42e01f".into(),
                ..Default::default()
            }
        };
        engine.register_codec(
            RTCRtpCodecParameters {
                capability: codec.clone(),
                payload_type: if audio { 111 } else { 102 },
                ..Default::default()
            },
            if audio {
                RTPCodecType::Audio
            } else {
                RTPCodecType::Video
            },
        )?;
        let registry = register_default_interceptors(Registry::new(), &mut engine)?;
        let mut se = SettingEngine::default();
        se.set_include_loopback_candidate(ip.is_loopback());
        se.set_ip_filter(Box::new(move |candidate| candidate == ip));
        let api = APIBuilder::new()
            .with_setting_engine(se)
            .with_media_engine(engine)
            .with_interceptor_registry(registry)
            .build();
        let pc = Arc::new(api.new_peer_connection(Default::default()).await?);
        let mut jobs = Vec::new();
        let (input, rx) = async_channel::bounded::<Bytes>(if audio { 4 } else { 2 });
        let (sink, output) = async_channel::bounded(12);
        if audio || offerer {
            let track = Arc::new(TrackLocalStaticSample::new(
                codec,
                id.clone(),
                "studio".into(),
            ));
            let sender = pc.add_track(track.clone()).await?;
            jobs.push(tokio::spawn(async move {
                let mut buf = [0; 1600];
                while sender.read(&mut buf).await.is_ok() {}
            }));
            let transport = Arc::downgrade(&pc);
            jobs.push(tokio::spawn(async move {
                // Preserve the first IDR until DTLS is ready. Capture applies
                // backpressure by dropping intermediate frames and forcing IDR.
                if !audio {
                    loop {
                        match transport.upgrade().map(|p| p.connection_state()) {
                            Some(RTCPeerConnectionState::Connected) => break,
                            None
                            | Some(
                                RTCPeerConnectionState::Closed | RTCPeerConnectionState::Failed,
                            ) => return,
                            _ => tokio::time::sleep(Duration::from_millis(10)).await,
                        }
                    }
                }
                let mut last = std::time::Instant::now();
                while let Ok(data) = rx.recv().await {
                    let duration = if audio {
                        Duration::from_millis(20)
                    } else {
                        last.elapsed()
                            .clamp(Duration::from_millis(1), Duration::from_secs(1))
                    };
                    last = std::time::Instant::now();
                    if track
                        .write_sample(&Sample {
                            data,
                            duration,
                            ..Default::default()
                        })
                        .await
                        .is_err()
                    {
                        break;
                    }
                }
            }));
        }
        let state_events = events.clone();
        let key = id.clone();
        pc.on_peer_connection_state_change(Box::new(move |state| {
            let ev = state_events.clone();
            let key = key.clone();
            Box::pin(async move {
                if matches!(
                    state,
                    RTCPeerConnectionState::Connected
                        | RTCPeerConnectionState::Failed
                        | RTCPeerConnectionState::Disconnected
                ) {
                    let _ = ev.send(Event::Connection(key, generation, state)).await;
                }
            })
        }));
        pc.on_track(Box::new(move |track, _, _| {
            let ev = events.clone();
            let key = id.clone();
            let sink = sink.clone();
            Box::pin(async move {
                if audio && track.kind() == RTPCodecType::Audio {
                    while let Ok((packet, _)) = track.read_rtp().await {
                        if sink.is_closed() {
                            break;
                        }
                        let _ = sink.try_send(Packet {
                            seq: packet.header.sequence_number,
                            timestamp: packet.header.timestamp,
                            data: packet.payload,
                        });
                    }
                } else if !audio && !offerer && track.kind() == RTPCodecType::Video {
                    receive_video(track, key, ev).await
                }
            })
        }));
        Ok(Self {
            pc,
            generation,
            offerer,
            input,
            output,
            jobs,
        })
    }
    pub async fn describe(&self, id: &str, remote: Option<RTCSessionDescription>) -> Result<Value> {
        let desc = if let Some(offer) = remote {
            self.pc.set_remote_description(offer).await?;
            self.pc.create_answer(None).await?
        } else {
            self.pc.create_offer(None).await?
        };
        let mut done = self.pc.gathering_complete_promise().await;
        self.pc.set_local_description(desc).await?;
        timeout(Duration::from_secs(4), done.recv()).await?;
        let desc = self.pc.local_description().await.context("missing SDP")?;
        ensure!(
            desc.sdp.contains("a=candidate:"),
            "לא נמצאה כתובת זמינה לחיבור מדיה"
        );
        let mut v = message(id, if self.offerer { "offer" } else { "answer" });
        v["sdp"] = serde_json::to_value(desc)?;
        Ok(v)
    }
}
async fn receive_video(track: Arc<TrackRemote>, id: String, events: Sender<Event>) {
    let (tx, rx) = async_channel::bounded(3);
    tokio::task::spawn_blocking(move || {
        if let Err(e) = super::video::decode(id, rx, events.clone()) {
            let _ = events.try_send(Event::Error(e.to_string()));
        }
    });
    let mut dep = H264Packet::default();
    let mut buf = Vec::new();
    let mut prev = None;
    let mut bad = false;
    let mut fragments = 0;
    while let Ok((pkt, _)) = track.read_rtp().await {
        if tx.is_closed() {
            break;
        }
        let seq = pkt.header.sequence_number;
        if prev.is_some_and(|n| n != seq) {
            bad = true
        }
        prev = Some(seq.wrapping_add(1));
        fragments += 1;
        if fragments > 4096 || buf.len() > 4 * 1024 * 1024 {
            break;
        }
        if !bad {
            match dep.depacketize(&pkt.payload) {
                Ok(bytes) => buf.extend_from_slice(&bytes),
                Err(_) => bad = true,
            }
        }
        if pkt.header.marker {
            if !bad && !buf.is_empty() {
                let _ = tx.try_send(Bytes::from(std::mem::take(&mut buf)));
            }
            dep = H264Packet::default();
            bad = false;
            buf.clear();
            fragments = 0;
        }
    }
}

#[cfg(test)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_opus_over_srtp() -> Result<()> {
    timeout(Duration::from_secs(12), async {
        let (events, rx) = async_channel::bounded(16);
        let ip = "127.0.0.1".parse()?;
        let a = Link::new("voice".into(), ip, true, events.clone()).await?;
        let b = Link::new("voice".into(), ip, false, events).await?;
        let offer = a.describe("voice", None).await?;
        let answer = b
            .describe("voice", Some(serde_json::from_value(offer["sdp"].clone())?))
            .await?;
        a.pc.set_remote_description(serde_json::from_value(answer["sdp"].clone())?)
            .await?;
        let mut connected = 0;
        while connected < 2 {
            if matches!(
                rx.recv().await?,
                Event::Connection(_, _, RTCPeerConnectionState::Connected)
            ) {
                connected += 1
            }
        }
        let mut encoder = super::dsp::encoder()?;
        let mut bytes = [0; 1275];
        for _ in 0..4 {
            let samples: [f32; 960] = std::array::from_fn(|i| 0.25 * (i as f32 * 0.05).sin());
            let n = encoder.encode_float(&samples, &mut bytes)?;
            a.input.send(Bytes::copy_from_slice(&bytes[..n])).await?;
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let packet = b.output.recv().await?;
        let mut decoded = [0.; 960];
        let mut d = opus::Decoder::new(48000, opus::Channels::Mono)?;
        assert_eq!(d.decode_float(&packet.data, &mut decoded, false)?, 960);
        assert!(super::dsp::rms(&decoded) > 0.001);
        a.close().await;
        b.close().await;
        Ok::<_, anyhow::Error>(())
    })
    .await?
}

#[cfg(test)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_h264_over_srtp() -> Result<()> {
    use openh264::formats::{RgbSliceU8, YUVBuffer};
    timeout(Duration::from_secs(15), async {
        let (events, rx) = async_channel::bounded(16);
        let ip = "127.0.0.1".parse()?;
        let a = Link::new("screen".into(), ip, true, events.clone()).await?;
        let b = Link::new("screen".into(), ip, false, events).await?;
        let offer = a.describe("screen", None).await?;
        let answer = b
            .describe(
                "screen",
                Some(serde_json::from_value(offer["sdp"].clone())?),
            )
            .await?;
        a.pc.set_remote_description(serde_json::from_value(answer["sdp"].clone())?)
            .await?;
        let mut connected = 0;
        while connected < 2 {
            if matches!(
                rx.recv().await?,
                Event::Connection(_, _, RTCPeerConnectionState::Connected)
            ) {
                connected += 1
            }
        }
        let mut enc = super::video::h264(true)?;
        let rgb: Vec<u8> = (0..320 * 240 * 3).map(|x| (x % 193) as u8).collect();
        let yuv = YUVBuffer::from_rgb8_source(RgbSliceU8::new(&rgb, (320, 240)));
        for _ in 0..4 {
            a.input
                .send(Bytes::from(enc.encode(&yuv)?.to_vec()))
                .await?;
            tokio::time::sleep(Duration::from_millis(34)).await;
        }
        let frame = rx.recv().await?;
        assert!(matches!(frame, Event::Frame(_, false, _)));
        a.close().await;
        b.close().await;
        Ok::<_, anyhow::Error>(())
    })
    .await?
}
