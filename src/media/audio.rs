use super::{Event, dsp::*};
use anyhow::{Context, Result, bail};
use async_channel::{Receiver, Sender};
use cpal::{
    Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use ringbuf::{
    HeapCons, HeapProd, HeapRb,
    traits::{Consumer, Observer, Producer, Split},
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Controls {
    pub mute: AtomicBool,
    pub deaf: AtomicBool,
    pub stop: AtomicBool,
}
pub struct Audio(pub Arc<Controls>);
impl Drop for Audio {
    fn drop(&mut self) {
        self.0.stop.store(true, Relaxed)
    }
}
fn devices(input: bool) -> Result<Vec<Device>> {
    let host = cpal::default_host();
    let list = if input {
        host.input_devices()?
    } else {
        host.output_devices()?
    };
    Ok(list.collect())
}
pub fn names(input: bool) -> Vec<String> {
    devices(input)
        .unwrap_or_default()
        .iter()
        .filter_map(|d| d.name().ok())
        .collect()
}
fn device(input: bool, name: &str) -> Result<Device> {
    if !name.is_empty() {
        return devices(input)?
            .into_iter()
            .find(|d| d.name().ok().as_deref() == Some(name))
            .context("התקן השמע אינו מחובר");
    }
    let host = cpal::default_host();
    if input {
        host.default_input_device()
    } else {
        host.default_output_device()
    }
    .context(if input {
        "לא נמצא מיקרופון"
    } else {
        "לא נמצא התקן פלט"
    })
}
fn low_latency(cfg: &cpal::SupportedStreamConfig) -> StreamConfig {
    let mut config = cfg.config();
    if let cpal::SupportedBufferSize::Range { min, max } = *cfg.buffer_size() {
        config.buffer_size = cpal::BufferSize::Fixed((config.sample_rate.0 / 100).clamp(min, max));
    }
    config
}
fn input<T: SizedSample>(
    d: &Device,
    c: &StreamConfig,
    mut tx: HeapProd<f32>,
    ctl: Arc<Controls>,
    events: Sender<Event>,
) -> Result<Stream>
where
    f32: FromSample<T>,
{
    let channels = c.channels as usize;
    let rate = c.sample_rate.0 as f64;
    let mut prev = 0.;
    let mut phase = 0.;
    Ok(d.build_input_stream(
        c,
        move |data: &[T], _| {
            let mute = ctl.mute.load(Relaxed) || ctl.deaf.load(Relaxed) || ctl.stop.load(Relaxed);
            for frame in data.chunks_exact(channels) {
                let x = if mute {
                    0.
                } else {
                    frame.iter().map(|v| v.to_sample::<f32>()).sum::<f32>() / channels as f32
                };
                while phase < 1. {
                    let _ = tx.try_push(prev + (x - prev) * phase as f32);
                    phase += rate / 48000.;
                }
                phase -= 1.;
                prev = x;
            }
        },
        move |e| {
            let _ = events.try_send(Event::Error(e.to_string()));
        },
        None,
    )?)
}
fn output<T: SizedSample + FromSample<f32>>(
    d: &Device,
    c: &StreamConfig,
    mut rx: HeapCons<f32>,
    ctl: Arc<Controls>,
    events: Sender<Event>,
) -> Result<Stream> {
    let channels = c.channels as usize;
    let step = 48000. / c.sample_rate.0 as f64;
    let (mut a, mut b, mut phase) = (0., 0., 0.);
    Ok(d.build_output_stream(
        c,
        move |data: &mut [T], _| {
            let quiet = ctl.deaf.load(Relaxed) || ctl.stop.load(Relaxed);
            for frame in data.chunks_exact_mut(channels) {
                while phase >= 1. {
                    a = b;
                    b = rx.try_pop().unwrap_or(0.);
                    phase -= 1.;
                }
                frame.fill(T::from_sample(if quiet {
                    0.
                } else {
                    a + (b - a) * phase as f32
                }));
                phase += step;
            }
        },
        move |e| {
            let _ = events.try_send(Event::Error(e.to_string()));
        },
        None,
    )?)
}
pub struct Session {
    pub mic: Option<String>,
    pub speakers: Option<String>,
    pub controls: Arc<Controls>,
    pub incoming: Receiver<Packet>,
    pub outgoing: Sender<bytes::Bytes>,
    pub events: Sender<Event>,
    pub monitor: bool,
}
impl Session {
    pub fn start(self) -> Result<Audio> {
        let handle = Audio(self.controls.clone());
        let events = self.events.clone();
        std::thread::Builder::new()
            .name("studio-wasapi".into())
            .spawn(move || {
                if let Err(e) = self.run() {
                    let _ = events.try_send(Event::AudioFailed(e.to_string()));
                }
            })?;
        Ok(handle)
    }
    fn run(self) -> Result<()> {
        let ctl = self.controls;
        let events = self.events;
        let (itx, mut irx) = HeapRb::<f32>::new(N * 5).split();
        let (mut otx, orx) = HeapRb::<f32>::new(N * 5).split();
        let out = if let Some(speakers) = self.speakers {
            let speaker = device(false, &speakers)?;
            let cfg = speaker.default_output_config()?;
            let c = low_latency(&cfg);
            Some(match cfg.sample_format() {
                SampleFormat::F32 => output::<f32>(&speaker, &c, orx, ctl.clone(), events.clone())?,
                SampleFormat::I16 => output::<i16>(&speaker, &c, orx, ctl.clone(), events.clone())?,
                SampleFormat::U16 => output::<u16>(&speaker, &c, orx, ctl.clone(), events.clone())?,
                _ => bail!("פורמט הפלט אינו נתמך"),
            })
        } else {
            None
        };
        let mic = if let Some(name) = self.mic {
            let d = device(true, &name)?;
            let cfg = d.default_input_config()?;
            let c = low_latency(&cfg);
            Some(match cfg.sample_format() {
                SampleFormat::F32 => input::<f32>(&d, &c, itx, ctl.clone(), events.clone())?,
                SampleFormat::I16 => input::<i16>(&d, &c, itx, ctl.clone(), events.clone())?,
                SampleFormat::U16 => input::<u16>(&d, &c, itx, ctl.clone(), events.clone())?,
                _ => bail!("פורמט הקלט אינו נתמך"),
            })
        } else {
            None
        };
        let mut jitter = Jitter::new()?;
        let mut encoder = (out.is_some() && !self.monitor).then(encoder).transpose()?;
        let mut dsp = Processor::new();
        if let Some(out) = &out {
            out.play()?;
        }
        if let Some(m) = &mic {
            m.play()?
        }
        let mut render = [0.; N];
        let mut capture = [0.; N];
        let mut last = Instant::now();
        let mut level = 0f32;
        let mut vad = false;
        let mut was_muted = false;
        let _ = events.try_send(Event::AudioReady(mic.is_some()));
        while !ctl.stop.load(Relaxed) {
            while let Ok(p) = self.incoming.try_recv() {
                jitter.push(p)
            }
            if !self.monitor && out.is_some() && otx.occupied_len() < N {
                render = jitter.pull();
                if ctl.deaf.load(Relaxed) {
                    render.fill(0.)
                }
                otx.push_slice(&render);
            }
            if irx.occupied_len() >= N {
                irx.pop_slice(&mut capture);
                let muted = ctl.mute.load(Relaxed) || ctl.deaf.load(Relaxed);
                if muted {
                    capture.fill(0.);
                    vad = false;
                } else {
                    if was_muted {
                        dsp = Processor::new()
                    }
                    vad = dsp.run(&mut capture, &render) > 0.45;
                }
                was_muted = muted;
                level = rms(&capture);
                if self.monitor && otx.occupied_len() < N {
                    // Attenuate local monitoring to limit acoustic feedback on speakers.
                    render = capture.map(|sample| sample.clamp(-0.7, 0.7) * 0.35);
                    otx.push_slice(&render);
                }
                if let Some(encoder) = &mut encoder {
                    let mut bytes = [0; 1275];
                    let n = encoder.encode_float(&capture, &mut bytes)?;
                    let _ = self
                        .outgoing
                        .try_send(bytes::Bytes::copy_from_slice(&bytes[..n]));
                }
            }
            if last.elapsed() >= Duration::from_millis(50) {
                last = Instant::now();
                let _ = events.try_send(Event::Level(level, rms(&render), vad));
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn wasapi_receive_only_does_not_activate_mic() -> Result<()> {
    if std::env::var_os("RA_AUDIO_DEVICE_TEST").is_none() {
        return Ok(());
    }
    let (events, stream) = async_channel::bounded(12);
    let (_sender, incoming) = async_channel::bounded(2);
    let (outgoing, packets) = async_channel::bounded(2);
    let handle = Session {
        mic: None,
        speakers: Some(String::new()),
        monitor: false,
        controls: Default::default(),
        incoming,
        outgoing,
        events,
    }
    .start()?;
    let start = Instant::now();
    let mut ready = false;
    while start.elapsed() < Duration::from_secs(3) {
        while let Ok(event) = stream.try_recv() {
            match event {
                Event::AudioReady(mic) => {
                    assert!(!mic);
                    ready = true;
                }
                Event::AudioFailed(e) | Event::Error(e) => bail!("{e}"),
                Event::Level(input, output, _) if ready => {
                    assert_eq!((input, output), (0., 0.));
                    assert!(packets.is_empty());
                    drop(handle);
                    return Ok(());
                }
                _ => {}
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    bail!("WASAPI receive test timed out")
}
