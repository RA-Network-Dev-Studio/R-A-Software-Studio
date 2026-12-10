export type NotificationSoundPreset = "tactile-pulse" | "cyber-chime" | "minimal-soft" | "mute";

let sharedAudioCtx: AudioContext | null = null;

function getAudioContext(): AudioContext | null {
  try {
    if (!sharedAudioCtx) {
      const AudioCtx =
        window.AudioContext ||
        (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
      sharedAudioCtx = new AudioCtx();
    }
    if (sharedAudioCtx.state === "suspended") {
      void sharedAudioCtx.resume();
    }
    return sharedAudioCtx;
  } catch {
    return null;
  }
}

export function playNotificationPreset(preset: NotificationSoundPreset = "cyber-chime"): void {
  if (preset === "mute") return;
  const ctx = getAudioContext();
  if (!ctx) return;

  const now = ctx.currentTime;

  if (preset === "tactile-pulse") {
    const notes = [
      { freq: 440, delay: 0, dur: 0.08, type: "triangle" as OscillatorType, peak: 0.06 },
      { freq: 660, delay: 0.055, dur: 0.12, type: "sine" as OscillatorType, peak: 0.05 },
    ];
    notes.forEach((n) => {
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = n.type;
      osc.frequency.setValueAtTime(n.freq, now + n.delay);
      gain.gain.setValueAtTime(0.0001, now + n.delay);
      gain.gain.exponentialRampToValueAtTime(n.peak, now + n.delay + 0.01);
      gain.gain.exponentialRampToValueAtTime(0.0001, now + n.delay + n.dur);
      osc.connect(gain);
      gain.connect(ctx.destination);
      osc.start(now + n.delay);
      osc.stop(now + n.delay + n.dur + 0.02);
    });
    return;
  }

  if (preset === "minimal-soft") {
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    osc.type = "sine";
    osc.frequency.setValueAtTime(523.25, now);
    osc.frequency.exponentialRampToValueAtTime(587.33, now + 0.18);
    gain.gain.setValueAtTime(0.0001, now);
    gain.gain.exponentialRampToValueAtTime(0.038, now + 0.03);
    gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.28);
    osc.connect(gain);
    gain.connect(ctx.destination);
    osc.start(now);
    osc.stop(now + 0.3);
    return;
  }

  // Default: cyber-chime (airy ascending glass harmonic)
  const freqs = [587.33, 880.0, 1174.66];
  freqs.forEach((freq, idx) => {
    const start = now + idx * 0.06;
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    osc.type = "sine";
    osc.frequency.setValueAtTime(freq, start);
    gain.gain.setValueAtTime(0.0001, start);
    gain.gain.exponentialRampToValueAtTime(0.042 / (idx * 0.35 + 1), start + 0.014);
    gain.gain.exponentialRampToValueAtTime(0.0001, start + 0.24);
    osc.connect(gain);
    gain.connect(ctx.destination);
    osc.start(start);
    osc.stop(start + 0.26);
  });
}

export function playStudioChime(variant: "info" | "success" | "error" = "info"): void {
  if (variant === "success") {
    playNotificationPreset("cyber-chime");
  } else if (variant === "error") {
    playNotificationPreset("tactile-pulse");
  } else {
    playNotificationPreset("minimal-soft");
  }
}
