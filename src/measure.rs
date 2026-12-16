// Explicit diagnostics mode only. Use a newly registered, isolated data directory.
use crate::shell::{Page, Studio};
use gpui::{Context, Window};
use serde_json::json;
use std::time::{Duration, Instant};

pub struct Measurement {
    start: Instant,
    last: Option<Instant>,
    samples: Vec<f64>,
    stage: u8,
    baseline: Option<gpui::profiler::FrameDurationSnapshot>,
}
impl Measurement {
    pub fn start(window: &Window, cx: &mut Context<Studio>) -> Option<Self> {
        if !std::env::args_os().any(|a| a == "--measure")
            || std::env::var_os("RA_STUDIO_DATA_DIR").is_none()
        {
            return None;
        }
        cx.spawn_in(window, async move |this, cx| {
            for millis in [12000, 5000, 4000, 8000, 1000, 1000] {
                cx.background_executor()
                    .timer(Duration::from_millis(millis))
                    .await;
                let result = cx.update(|w, app| this.update(app, |s, cx| Self::advance(s, w, cx)));
                if !matches!(result, Ok(Ok(()))) {
                    break;
                }
            }
        })
        .detach();
        Some(Self {
            start: Instant::now(),
            last: None,
            samples: Vec::new(),
            stage: 0,
            baseline: None,
        })
    }
    fn advance(s: &mut Studio, w: &Window, cx: &mut Context<Studio>) {
        let Some(probe) = s.measure.as_mut() else {
            return;
        };
        probe.stage += 1;
        match probe.stage {
            1 => {
                probe.baseline = Some(w.frame_duration_snapshot());
                probe.start = Instant::now()
            }
            2 | 3 => {
                let current = w.frame_duration_snapshot();
                let mut draw = current.draw_duration_histogram.clone();
                let mut present = current.present_interval_histogram.clone();
                if let Some(prev) = probe.baseline.replace(current) {
                    let _ = draw.subtract(&prev.draw_duration_histogram);
                    let _ = present.subtract(&prev.present_interval_histogram);
                }

                let mut samples = std::mem::take(&mut probe.samples);
                samples.sort_by(f64::total_cmp);
                let elapsed = probe.start.elapsed().as_secs_f64();
                let report = json!({
                    "draw_p95_ms": draw.value_at_quantile(0.95) as f64/1e6,
                    "present_p95_ms": present.value_at_quantile(0.95) as f64/1e6,
                    "draws": draw.len(),
                    "max_scroll": f32::from(s.settings_scroll.max_offset().y),
                    "frames": samples.len(),
                    "duration": elapsed,
                    "fps": samples.len() as f64/elapsed,
                    "p95_ms": samples.get(samples.len()*95/100),
                    "max_ms": samples.last(),
                    "tray": s.desktop.installed(),
                    "locked": s.state.locked()});
                let _ = std::fs::write(
                    s.state.store.dir.join(if probe.stage == 2 {
                        "frames.json"
                    } else {
                        "scroll.json"
                    }),
                    report.to_string(),
                );
                probe.last = None;
                probe.start = Instant::now();
                if probe.stage == 2 {
                    s.rail_width = 232.;
                    s.navigate(Page::Settings);
                    s.tab = 2;
                } else {
                    s.navigate(Page::Voice)
                }
            }
            4 => {
                let report = json!({"media_page":s.page==Page::Voice,"connected":s.live.connected(),"microphone":s.media.voice,"playing":s.media.playing});
                let _ = std::fs::write(s.state.store.dir.join("media.json"), report.to_string());
                s.navigate(Page::Board);
                s.desktop.toggle(cx);
            }
            5 => {
                let open = s.desktop.popup_visible(cx);
                let _ = std::fs::write(s.state.store.dir.join("popup.json"), open.to_string());
                if open {
                    s.desktop.toggle(cx)
                }
            }
            _ => {
                s.media.reset();
                cx.quit()
            }
        }
        cx.notify()
    }
    pub fn frame(&mut self, w: &Window, scroll: &gpui::ScrollHandle) -> Option<f32> {
        if !matches!(self.stage, 1 | 2) {
            return None;
        }
        let at = Instant::now();
        if let Some(prev) = self.last.replace(at) {
            self.samples.push((at - prev).as_secs_f64() * 1000.)
        }
        w.request_animation_frame();
        if self.stage == 2 {
            scroll.set_offset(gpui::point(
                gpui::px(0.),
                scroll.max_offset().y
                    * ((self.start.elapsed().as_secs_f32() * 5.).cos() - 1.)
                    * 0.5,
            ));
            return None;
        }
        Some(150. + 82. * (self.start.elapsed().as_secs_f32() * 6.).cos())
    }
}
