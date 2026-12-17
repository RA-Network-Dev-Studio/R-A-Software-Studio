use anyhow::Result;
use opus::{Application, Bitrate, Channels, Decoder, Encoder};
use std::collections::HashMap;
use std::time::Instant;
pub const N: usize = 960;
pub fn encoder() -> Result<Encoder> {
    let mut e = Encoder::new(48000, Channels::Mono, Application::Voip)?;
    e.set_bitrate(Bitrate::Bits(96000))?;
    e.set_signal(opus::Signal::Voice)?;
    e.set_inband_fec(true)?;
    e.set_packet_loss_perc(15)?;
    e.set_dtx(true)?;
    e.set_complexity(10)?;
    Ok(e)
}
pub fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|x| x * x).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

// Estimate the speaker-to-mic delay over the last 200 ms, then track the
// short acoustic path with a normalized LMS filter. Freeze during double talk.
struct Echo {
    reference: Vec<f32>,
    weights: [f32; 128],
    delay: usize,
    counter: usize,
}
impl Echo {
    fn new() -> Self {
        Self {
            reference: vec![0.; N * 12],
            weights: [0.; 128],
            delay: 0,
            counter: 0,
        }
    }
    fn remove(&mut self, input: &mut [f32; N], render: &[f32; N]) {
        let r = &mut self.reference;
        r.copy_within(N.., 0);
        let base = N * 11;
        r[base..].copy_from_slice(render);
        self.counter += 1;
        if self.counter.is_multiple_of(5) {
            let energy = input.iter().step_by(8).map(|x| x * x).sum::<f32>();
            let mut best = 0.25;
            let mut offset = None;
            if energy > 0.00001 {
                for d in (0..=N * 10).step_by(4) {
                    let (mut cross, mut power) = (0., 1e-9);
                    for i in (0..N).step_by(8) {
                        let v = r[base + i - d];
                        cross += input[i] * v;
                        power += v * v
                    }
                    let score = cross.abs() / (power * energy).sqrt();
                    if score > best {
                        best = score;
                        offset = Some(d.saturating_sub(32))
                    }
                }
            }
            if let Some(d) = offset
                && d.abs_diff(self.delay) > 24
            {
                self.delay = d;
                self.weights.fill(0.);
            }
        }
        let ref_rms = rms(&r[base - self.delay..base - self.delay + N]);
        if ref_rms < 0.0002 {
            return;
        }
        let adapt = rms(input) < ref_rms * 2.;
        for (i, x) in input.iter_mut().enumerate() {
            let end = base + i - self.delay + 1;
            let taps = &r[end - 128..end];
            let mut y = 0.;
            let mut norm = 0.001;
            for (w, t) in self.weights.iter().zip(taps) {
                y += w * t;
                norm += t * t
            }
            *x = (*x - y).clamp(-1., 1.);
            if adapt {
                let scale = 0.14 * *x / norm;
                for (w, t) in self.weights.iter_mut().zip(taps) {
                    *w += scale * t
                }
            }
        }
    }
}
pub struct Processor {
    echo: Echo,
    denoise: Box<nnnoiseless::DenoiseState<'static>>,
    gain: f32,
    highpass_input: f32,
    highpass_output: f32,
    noise_floor: f32,
    gate: f32,
}
impl Processor {
    pub fn new() -> Self {
        Self {
            echo: Echo::new(),
            denoise: nnnoiseless::DenoiseState::new(),
            gain: 1.,
            highpass_input: 0.,
            highpass_output: 0.,
            noise_floor: 0.001,
            gate: 1.,
        }
    }
    pub fn run(&mut self, buf: &mut [f32; N], render: &[f32; N]) -> f32 {
        self.echo.remove(buf, render);

        // Remove DC and low-frequency handling noise before neural suppression.
        for sample in buf.iter_mut() {
            let input = *sample;
            let filtered = input - self.highpass_input + 0.995 * self.highpass_output;
            self.highpass_input = input;
            self.highpass_output = filtered;
            *sample = filtered;
        }

        let mut voice = 0f32;
        for frame in buf.as_chunks_mut::<480>().0 {
            let mut raw = [0.; 480];
            for (r, x) in raw.iter_mut().zip(frame.iter()) {
                *r = *x * 32768.;
            }
            voice = voice.max(self.denoise.process_frame(frame, &raw));
            for x in frame {
                *x /= 32768.;
            }
        }

        let raw_level = rms(buf);
        if voice < 0.30 && raw_level < 0.04 {
            self.noise_floor += (raw_level.min(0.02) - self.noise_floor) * 0.025;
        }
        let threshold = (self.noise_floor * 1.8).max(0.00035);
        let target_gate = if voice > 0.35 || raw_level > threshold * 3.0 {
            1.0
        } else {
            0.16
        };
        let gate_rate = if target_gate < self.gate { 0.16 } else { 0.45 };
        for sample in buf.iter_mut() {
            self.gate += (target_gate - self.gate) * gate_rate;
            *sample *= self.gate;
        }

        let level = rms(buf);
        let target = if level > 0.003 && voice > 0.35 {
            (0.10 / level).clamp(0.25, 4.)
        } else {
            1.
        };
        let rate = if target < self.gain { 0.45 } else { 0.035 };
        let delta = (target - self.gain) * rate / N as f32;
        for x in buf {
            self.gain += delta;
            *x = (*x * self.gain).clamp(-0.98, 0.98)
        }
        voice
    }
}

pub struct Packet {
    pub seq: u16,
    pub timestamp: u32,
    pub data: bytes::Bytes,
}
pub struct Jitter {
    decoder: Decoder,
    packets: HashMap<u16, bytes::Bytes>,
    next: Option<u16>,
    last: Option<(Instant, u32)>,
    jitter: f32,
    wait: usize,
    missed: usize,
    depth: usize,
}
impl Jitter {
    pub fn new() -> Result<Self> {
        Ok(Self {
            decoder: Decoder::new(48000, Channels::Mono)?,
            packets: HashMap::new(),
            next: None,
            last: None,
            jitter: 0.,
            wait: 0,
            missed: 0,
            depth: 2,
        })
    }
    pub fn push(&mut self, p: Packet) {
        let now = Instant::now();
        if let Some((t, ts)) = self.last.replace((now, p.timestamp)) {
            let gap = p.timestamp.wrapping_sub(ts) as i32;
            if gap > 0 && gap < 48000 {
                let variation =
                    (now.duration_since(t).as_secs_f32() * 1000. - gap as f32 / 48.).abs();
                self.jitter += (variation - self.jitter) / 16.;
            }
        }
        if let Some(n) = self.next {
            let delta = p.seq.wrapping_sub(n) as i16;
            if delta < 0 {
                return;
            }
            if delta > 12 {
                self.packets.clear();
                self.next = None;
            }
        }
        if self.next.is_none() {
            self.next = Some(p.seq);
            self.depth = self.target();
            self.wait = self.depth - 1;
        }
        self.packets.insert(p.seq, p.data);
    }
    fn target(&self) -> usize {
        2 + (self.jitter / 6.).min(4.) as usize
    }
    pub fn pull(&mut self) -> [f32; N] {
        let mut out = [0.; N];
        let Some(mut seq) = self.next else { return out };
        if self.wait > 0 {
            self.wait -= 1;
            return out;
        }
        let target = self.target();
        if self.depth < target && !self.packets.contains_key(&seq) {
            self.depth += 1;
            let _ = self.decoder.decode_float(&[], &mut out, false);
            return out;
        }
        if self.packets.len() > target + 2 {
            self.packets.remove(&seq);
            seq = seq.wrapping_add(1);
            self.depth = target;
        }
        let next = seq.wrapping_add(1);
        self.next = Some(next);
        let packet = self.packets.remove(&seq);
        let fec = packet.is_none() && self.packets.contains_key(&next);
        let payload = packet
            .as_ref()
            .or_else(|| self.packets.get(&next))
            .map_or(&[][..], |v| v.as_ref());
        if payload.is_empty() {
            self.missed += 1;
            if self.missed > 5 {
                self.next = None;
                self.packets.clear();
                return out;
            }
        } else {
            self.missed = 0
        }
        if self.decoder.decode_float(payload, &mut out, fec).is_err() {
            let _ = self.decoder.decode_float(&[], &mut out, false);
        }
        out
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opus_loss_wrap_and_reordering() -> Result<()> {
        let mut enc = encoder()?;
        assert!(enc.get_dtx()? && enc.get_inband_fec()?);
        let mut j = Jitter::new()?;
        let mut pkts = Vec::new();
        for n in 0..10 {
            let x: [f32; N] = std::array::from_fn(|i| 0.2 * ((i + n * N) as f32 * 0.058).sin());
            let mut b = [0; 1275];
            let len = enc.encode_float(&x, &mut b)?;
            pkts.push(Packet {
                seq: 65532u16.wrapping_add(n as u16),
                timestamp: (n * N) as u32,
                data: bytes::Bytes::copy_from_slice(&b[..len]),
            })
        }
        pkts.swap(2, 3);
        pkts.remove(5);
        let mut loud = 0;
        for p in pkts {
            j.push(p);
            let out = j.pull();
            assert!(out.iter().all(|x| x.is_finite()));
            if rms(&out) > 0.01 {
                loud += 1
            }
        }
        assert!(loud >= 5);
        for _ in 0..20 {
            j.pull();
        }
        assert!(j.next.is_none());
        Ok(())
    }
    #[test]
    fn processor_keeps_silence_finite() {
        let mut processor = Processor::new();
        let mut silence = [0.0; N];
        let render = [0.0; N];
        for _ in 0..12 {
            let voice = processor.run(&mut silence, &render);
            assert!(voice.is_finite());
            assert!(silence.iter().all(|sample| sample.is_finite()));
        }
    }

    #[test]
    fn delayed_echo_is_attenuated() {
        let mut e = Echo::new();
        let mut prev = [0.; N];
        let mut seed = 123u32;
        for _ in 0..24 {
            let wave = std::array::from_fn(|_| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                seed as i32 as f32 / 1e10
            });
            let mut capture = prev.map(|v| v * 0.5);
            e.remove(&mut capture, &wave);
            prev = wave;
            if e.counter > 18 {
                assert!(rms(&capture) < 0.02)
            }
        }
    }
}
