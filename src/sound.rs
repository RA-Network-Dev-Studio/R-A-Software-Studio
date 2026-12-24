#[derive(Clone, Copy)]
pub(crate) enum Cue {
    Join,
    Leave,
    PeerJoin,
    PeerLeft,
    Mute,
    Unmute,
    Notice,
}

pub(crate) fn wave(cue: Cue, volume: u8) -> Vec<u8> {
    const RATE: u32 = 48_000;
    let notes: &[(u32, f32, u32)] = match cue {
        Cue::Join => &[
            (0, 392., 220),
            (35, 494., 200),
            (70, 587., 220),
            (105, 880., 220),
        ],
        Cue::Leave => &[(0, 587., 185), (95, 392., 240)],
        Cue::PeerJoin => &[(0, 784., 160), (86, 1047., 180)],
        Cue::PeerLeft => &[(0, 196., 145), (34, 294., 120)],
        Cue::Mute => &[(0, 418., 68), (16, 330., 62)],
        Cue::Unmute => &[(0, 494., 68), (16, 659., 62)],
        Cue::Notice => &[(0, 698., 245), (95, 1047., 230)],
    };
    let duration = notes
        .iter()
        .map(|&(start, _, len)| start + len)
        .max()
        .unwrap_or(0);
    let samples = RATE * duration / 1000;
    let bytes = samples * 4;
    let mut wav = Vec::with_capacity((44 + bytes) as usize);
    wav.extend(b"RIFF");
    wav.extend((36 + bytes).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(2u16.to_le_bytes());
    wav.extend(RATE.to_le_bytes());
    wav.extend((RATE * 4).to_le_bytes());
    wav.extend(4u16.to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(bytes.to_le_bytes());
    let gain = f32::from(volume.min(100)) * 0.0017;
    for frame in 0..samples {
        let mut stereo = [0.; 2];
        let elapsed = frame as f32 * 1000. / RATE as f32;
        for (i, &(start, hz, len)) in notes.iter().enumerate() {
            let t = elapsed - start as f32;
            if !(0. ..len as f32).contains(&t) {
                continue;
            }
            let attack = (t / 11.).min(1.);
            let release = ((len as f32 - t) / 64.).min(1.);
            let envelope = attack * attack * release * release * (-t / 135.).exp();
            let phase = std::f32::consts::TAU * hz * t / 1000.;
            let tone = (phase.sin() + (phase * 2.).sin() * 0.25 + (phase * 3.).sin() * 0.11)
                * envelope
                * gain;
            let pan = if i.is_multiple_of(2) { 0.44 } else { 0.56 };
            stereo[0] += tone * (1. - pan);
            stereo[1] += tone * pan;
        }
        for channel in stereo {
            wav.extend(((channel.clamp(-1., 1.) * 32767.) as i16).to_le_bytes());
        }
    }
    wav
}

#[test]
fn cues_are_distinct_and_silent_at_zero_volume() {
    let full = wave(Cue::Join, 100);
    assert_eq!(&full[8..12], b"WAVE");
    assert_eq!(&full[22..24], &2u16.to_le_bytes());
    assert_eq!(&full[24..28], &48_000u32.to_le_bytes());
    assert!(full[44..].iter().any(|&sample| sample != 0));
    assert!(wave(Cue::Join, 0)[44..].iter().all(|&sample| sample == 0));
    assert_ne!(wave(Cue::Mute, 80), wave(Cue::Unmute, 80));
}
