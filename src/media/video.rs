use super::Event;
use anyhow::{Context, Result, ensure};
use async_channel::{Receiver, Sender};
use bytes::Bytes;
use nokhwa::{
    Camera,
    pixel_format::RgbFormat,
    utils::{
        CameraFormat, CameraIndex, FrameFormat, RequestedFormat, RequestedFormatType, Resolution,
    },
};
use openh264::{
    decoder::Decoder,
    encoder::{BitRate, Encoder, EncoderConfig, FrameRate, IntraFramePeriod},
    formats::{RgbSliceU8, YUVBuffer, YUVSource},
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};
use windows_capture::{
    dxgi_duplication_api::{DxgiDuplicationApi, DxgiDuplicationFormat, Error},
    monitor::Monitor,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Camera,
    Display(isize, String),
    Window(isize, u32),
}
pub struct Capture(Arc<AtomicBool>);
impl Drop for Capture {
    fn drop(&mut self) {
        self.0.store(true, Relaxed)
    }
}

fn texture(mut rgba: Vec<u8>, w: usize, h: usize) -> Result<Arc<gpui::RenderImage>> {
    for p in rgba.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        p[3] = 255;
    }
    let img = image::RgbaImage::from_raw(w as u32, h as u32, rgba).context("invalid frame")?;
    Ok(Arc::new(gpui::RenderImage::new([image::Frame::new(img)])))
}
pub(super) fn h264(screen: bool) -> Result<Encoder> {
    let cfg = EncoderConfig::new()
        .bitrate(BitRate::from_bps(if screen { 3500000 } else { 1400000 }))
        .max_frame_rate(FrameRate::from_hz(30.))
        .intra_frame_period(IntraFramePeriod::from_num_frames(45))
        .skip_frames(true);
    Ok(Encoder::with_api_config(
        openh264::OpenH264API::from_source(),
        cfg,
    )?)
}
pub fn start(
    source: Source,
    id: String,
    tx: Sender<Bytes>,
    events: Sender<Event>,
) -> Result<Capture> {
    let screen = source != Source::Camera;
    let handle = Capture(Default::default());
    let stop = handle.0.clone();
    std::thread::Builder::new()
        .name("studio-capture".into())
        .spawn(move || {
            let result = (|| -> Result<()> {
                let mut encoder = h264(screen)?;
                let mut clock = Instant::now();
                let mut preview = Instant::now();
                let mut submit = |rgb: &[u8], w: usize, h: usize| -> Result<()> {
                    ensure!(
                        w >= 2
                            && h >= 2
                            && w.is_multiple_of(2)
                            && h.is_multiple_of(2)
                            && rgb.len() == w * h * 3,
                        "invalid video dimensions"
                    );
                    let yuv = YUVBuffer::from_rgb8_source(RgbSliceU8::new(rgb, (w, h)));
                    let frame = encoder.encode(&yuv)?.to_vec();
                    if !frame.is_empty() && tx.try_send(Bytes::from(frame)).is_err() {
                        encoder.force_intra_frame();
                    }
                    if preview.elapsed() >= Duration::from_millis(66) && events.len() < 3 {
                        let rgba = rgb
                            .as_chunks::<3>()
                            .0
                            .iter()
                            .flat_map(|[r, g, b]| [*r, *g, *b, 255])
                            .collect();
                        let _ =
                            events.try_send(Event::Frame(id.clone(), true, texture(rgba, w, h)?));
                        preview = Instant::now();
                    }
                    Ok(())
                };
                if let Source::Window(hwnd, pid) = source {
                    capture_window(hwnd, pid, &stop, &tx, &mut submit)?;
                } else if let Source::Display(raw, device) = source {
                    let monitor = Monitor::enumerate()?
                        .into_iter()
                        .find(|m| {
                            m.as_raw_hmonitor() as isize == raw
                                && m.device_name().ok().as_ref() == Some(&device)
                        })
                        .context("המסך אינו זמין")?;
                    let mut cap =
                        DxgiDuplicationApi::new_options(monitor, &[DxgiDuplicationFormat::Bgra8])?;
                    let mut scratch = Vec::new();
                    let mut rgb = Vec::new();
                    let mut last = Instant::now();
                    while !stop.load(Relaxed) && !tx.is_closed() {
                        let elapsed = clock.elapsed();
                        std::thread::sleep(Duration::from_millis(33).saturating_sub(elapsed));
                        clock = Instant::now();
                        let (sw, sh) = (cap.width() as usize, cap.height() as usize);
                        let scale = (1280. / sw as f64).min(720. / sh as f64).min(1.);
                        let (w, h) = (
                            (sw as f64 * scale) as usize & !1,
                            (sh as f64 * scale) as usize & !1,
                        );
                        match cap.acquire_next_frame(40) {
                            Ok(mut frame) => {
                                let buffer = frame.buffer()?;
                                let src = buffer.as_nopadding_buffer(&mut scratch);
                                ensure!(src.len() >= sw * sh * 4, "DXGI frame truncated");
                                rgb.resize(w * h * 3, 0);
                                for y in 0..h {
                                    let base = (y * sh / h) * sw;
                                    for x in 0..w {
                                        let i = (base + x * sw / w) * 4;
                                        let o = (y * w + x) * 3;
                                        rgb[o..o + 3].copy_from_slice(&[
                                            src[i + 2],
                                            src[i + 1],
                                            src[i],
                                        ]);
                                    }
                                }
                            }
                            Err(Error::Timeout)
                                if last.elapsed() < Duration::from_millis(250)
                                    || rgb.is_empty() =>
                            {
                                continue;
                            }
                            Err(Error::Timeout) => {}
                            Err(e) => return Err(e.into()),
                        }
                        submit(&rgb, w, h)?;
                        last = Instant::now();
                    }
                } else {
                    let desired =
                        CameraFormat::new(Resolution::new(640, 480), FrameFormat::MJPEG, 30);
                    let fmt =
                        RequestedFormat::new::<RgbFormat>(RequestedFormatType::Closest(desired));
                    let mut cam = Camera::new(CameraIndex::Index(0), fmt)?;
                    cam.open_stream()?;
                    while !stop.load(Relaxed) && !tx.is_closed() {
                        let frame = cam.frame()?;
                        if clock.elapsed() < Duration::from_millis(30) {
                            continue;
                        }
                        clock = Instant::now();
                        let rgb = frame.decode_image::<RgbFormat>()?;
                        submit(rgb.as_raw(), rgb.width() as usize, rgb.height() as usize)?;
                    }
                    cam.stop_stream()?;
                }
                Ok(())
            })();
            if let Err(e) = result
                && !stop.load(Relaxed)
            {
                let _ = events.send_blocking(Event::CaptureFailed(id, e.to_string()));
            }
        })?;
    Ok(handle)
}
pub fn decode(id: String, rx: Receiver<Bytes>, events: Sender<Event>) -> Result<()> {
    let mut decoder = Decoder::new()?;
    while let Ok(data) = rx.recv_blocking() {
        let Some(frame) = decoder.decode(&data)? else {
            continue;
        };
        let (w, h) = frame.dimensions();
        ensure!(w <= 3840 && h <= 2160, "video too large");
        if events.len() > 3 {
            continue;
        }
        let mut rgba = vec![0; w * h * 4];
        frame.write_rgba8(&mut rgba);
        let _ = events.try_send(Event::Frame(id.clone(), false, texture(rgba, w, h)?));
    }
    Ok(())
}
#[cfg(test)]
#[test]
fn h264_texture_roundtrip() -> Result<()> {
    let mut enc = h264(false)?;
    let image = vec![96; 320 * 240 * 3];
    let yuv = YUVBuffer::from_rgb8_source(RgbSliceU8::new(&image, (320, 240)));
    let (tx, rx) = async_channel::bounded(4);
    let (events, stream) = async_channel::bounded(4);
    for _ in 0..3 {
        tx.try_send(enc.encode(&yuv)?.to_vec().into())?
    }
    drop(tx);
    decode("cam".into(), rx, events)?;
    assert!(matches!(stream.try_recv(), Ok(Event::Frame(_, false, _))));
    Ok(())
}

use windows_capture::{
    capture::{Context as CaptureContext, GraphicsCaptureApiHandler},
    frame::Frame,
    graphics_capture_api::InternalCaptureControl,
    settings::*,
    window::Window as NativeWindow,
};
struct WindowFrames {
    sink: Sender<(Vec<u8>, usize, usize)>,
    last: Option<Instant>,
    scratch: Vec<u8>,
    size: Option<(usize, usize)>,
}
impl GraphicsCaptureApiHandler for WindowFrames {
    type Flags = Sender<(Vec<u8>, usize, usize)>;
    type Error = anyhow::Error;
    fn new(ctx: CaptureContext<Self::Flags>) -> Result<Self> {
        Ok(Self {
            sink: ctx.flags,
            last: None,
            scratch: Vec::new(),
            size: None,
        })
    }
    fn on_frame_arrived(
        &mut self,
        frame: &mut Frame,
        control: InternalCaptureControl,
    ) -> Result<()> {
        if self.sink.is_closed() {
            control.stop();
            return Ok(());
        }
        if self.sink.is_full()
            || self
                .last
                .is_some_and(|t| t.elapsed() < Duration::from_millis(30))
        {
            return Ok(());
        }
        let (sw, sh) = (frame.width() as usize, frame.height() as usize);
        if sw < 2 || sh < 2 {
            return Ok(());
        }
        self.last = Some(Instant::now());
        let (w, h) = *self.size.get_or_insert_with(|| {
            let scale = (1280. / sw as f64).min(720. / sh as f64).min(1.);
            (
                ((sw as f64 * scale) as usize & !1).max(16),
                ((sh as f64 * scale) as usize & !1).max(16),
            )
        });
        let buffer = frame.buffer()?;
        let src = buffer.as_nopadding_buffer(&mut self.scratch);
        ensure!(src.len() >= sw * sh * 4, "window buffer truncated");
        let mut rgb = vec![0; w * h * 3];
        let (dw, dh, x0, y0) = fit(sw, sh, w, h);
        for y in 0..dh {
            for x in 0..dw {
                let i = (y * sh / dh * sw + x * sw / dw) * 4;
                let o = ((y + y0) * w + x + x0) * 3;
                rgb[o..o + 3].copy_from_slice(&[src[i + 2], src[i + 1], src[i]])
            }
        }
        let _ = self.sink.try_send((rgb, w, h));
        Ok(())
    }
}
fn fit(sw: usize, sh: usize, w: usize, h: usize) -> (usize, usize, usize, usize) {
    let dw = w.min(h * sw / sh).max(1);
    let dh = h.min(w * sh / sw).max(1);
    (dw, dh, (w - dw) / 2, (h - dh) / 2)
}
fn capture_window(
    hwnd: isize,
    pid: u32,
    stop: &AtomicBool,
    tx: &Sender<Bytes>,
    submit: &mut impl FnMut(&[u8], usize, usize) -> Result<()>,
) -> Result<()> {
    let window = NativeWindow::from_raw_hwnd(hwnd as _);
    ensure!(
        window.is_valid() && window.process_id()? == pid && pid != std::process::id(),
        "החלון שנבחר כבר אינו זמין"
    );
    stream_window(window, stop, tx, submit)
}
fn stream_window(
    window: NativeWindow,
    stop: &AtomicBool,
    tx: &Sender<Bytes>,
    submit: &mut impl FnMut(&[u8], usize, usize) -> Result<()>,
) -> Result<()> {
    let (sink, rx) = async_channel::bounded(1);
    let settings = Settings::new(
        window,
        CursorCaptureSettings::Default,
        DrawBorderSettings::Default,
        SecondaryWindowSettings::Default,
        MinimumUpdateIntervalSettings::Default,
        DirtyRegionSettings::Default,
        ColorFormat::Bgra8,
        sink,
    );
    let session = WindowFrames::start_free_threaded(settings)?;
    let result = (|| -> Result<()> {
        let mut cached = None;
        let mut last = Instant::now();
        while !stop.load(Relaxed) && !tx.is_closed() && !session.is_finished() {
            if let Ok(frame) = rx.try_recv() {
                cached = Some(frame)
            } else if last.elapsed() < Duration::from_millis(250) || cached.is_none() {
                std::thread::sleep(Duration::from_millis(4));
                continue;
            }
            if let Some((rgb, w, h)) = &cached {
                submit(rgb, *w, *h)?;
                last = Instant::now()
            }
        }
        Ok(())
    })();
    if session.is_finished() {
        session.wait()?;
        ensure!(stop.load(Relaxed) || tx.is_closed(), "החלון ששיתפת נסגר");
    } else {
        session.stop()?;
    }
    result
}
#[test]
fn resize_preserves_window_aspect() {
    assert_eq!(fit(1920, 1080, 640, 480), (640, 360, 0, 60));
    assert_eq!(fit(600, 1200, 1280, 720), (360, 720, 460, 0));
}

#[cfg(test)]
#[test]
fn capture_only_test_owned_window() -> Result<()> {
    if std::env::var_os("RA_WINDOW_TEST").is_none() {
        return Ok(());
    }
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
    let title: Vec<u16> = "R&A Studio Velocity - native window capture test\0"
        .encode_utf16()
        .collect();
    // SAFETY: create a test-owned top-level static control and pump only its messages.
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_VISIBLE,
            64,
            64,
            480,
            270,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null(),
        )
    };
    ensure!(!hwnd.is_null(), "create fixture");
    let raw = hwnd as isize;
    let done = Arc::new(AtomicBool::new(false));
    let stop = done.clone();
    let task = std::thread::spawn(move || -> Result<usize> {
        let window = NativeWindow::from_raw_hwnd(raw as _);
        ensure!(window.process_id()? == std::process::id(), "wrong owner");
        let (tx, _rx) = async_channel::bounded(1);
        let mut enc = h264(true)?;
        let mut count = 0;
        stream_window(window, &stop, &tx, &mut |rgb, w, h| {
            ensure!((w, h) == (480, 270), "unexpected capture size {w}x{h}");
            let yuv = YUVBuffer::from_rgb8_source(RgbSliceU8::new(rgb, (w, h)));
            count += enc.encode(&yuv)?.to_vec().len();
            if count > 0 {
                stop.store(true, Relaxed)
            }
            Ok(())
        })?;
        Ok(count)
    });
    let start = Instant::now();
    while !task.is_finished() && start.elapsed() < Duration::from_secs(6) {
        let mut msg = MSG::default();
        unsafe {
            while PeekMessageW(&mut msg, hwnd, 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        std::thread::sleep(Duration::from_millis(10))
    }
    done.store(true, Relaxed);
    unsafe {
        DestroyWindow(hwnd);
    }
    let bytes = task
        .join()
        .map_err(|_| anyhow::anyhow!("capture worker failed"))??;
    ensure!(bytes > 0, "missing encoded frame");
    Ok(())
}
