use super::{Command, video::Source};
use crate::{shell::Studio, ui::*};
use gpui::{prelude::*, *};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use windows_capture::{monitor::Monitor, window::Window as NativeWindow};
use windows_sys::Win32::{
    Foundation::{HWND, RECT, SIZE},
    Graphics::{Dwm::*, Gdi::*},
    UI::WindowsAndMessaging::IsIconic,
};

struct Thumbnail(isize);
impl Drop for Thumbnail {
    fn drop(&mut self) {
        // SAFETY: each successful registration has one owner on the GPUI thread.
        unsafe {
            DwmUnregisterThumbnail(self.0);
        }
    }
}
impl Thumbnail {
    fn new(dst: isize, src: isize) -> Option<Self> {
        let mut id = 0;
        // SAFETY: DWM validates both top-level Windows handles before registering.
        (unsafe { DwmRegisterThumbnail(dst as HWND, src as HWND, &mut id) } >= 0).then(|| Self(id))
    }
    fn hide(&self) {
        let props = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_VISIBLE,
            ..Default::default()
        };
        unsafe {
            DwmUpdateThumbnailProperties(self.0, &props);
        }
    }
}
fn draw_window(id: isize, bounds: Bounds<Pixels>, w: &Window, alpha: f32, zoom: f32) {
    let visible = bounds.intersect(&w.content_mask().bounds);
    if visible.size.width <= px(0.) || visible.size.height <= px(0.) {
        return;
    }
    let scale = w.scale_factor();
    let physical = |v: Pixels| (f32::from(v) * scale).round() as i32;
    let mut size = SIZE::default();
    // SAFETY: DWM only writes the size of the registered source. An expired
    // handle is rejected if the source was closed during this frame.
    if unsafe { DwmQueryThumbnailSourceSize(id, &mut size) } < 0 || size.cx <= 0 || size.cy <= 0 {
        return;
    }
    let (bw, bh) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let ratio = (bw / size.cx as f32).max(bh / size.cy as f32) * zoom;
    let sx = |x: Pixels| {
        ((f32::from(x - bounds.origin.x) - bw / 2.) / ratio + size.cx as f32 / 2.)
            .round()
            .clamp(0., size.cx as f32) as i32
    };
    let sy = |y: Pixels| {
        ((f32::from(y - bounds.origin.y) - bh / 2.) / ratio + size.cy as f32 / 2.)
            .round()
            .clamp(0., size.cy as f32) as i32
    };
    let a = visible.origin;
    let b = visible.bottom_right();
    let props = DWM_THUMBNAIL_PROPERTIES {
        dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_VISIBLE | DWM_TNP_OPACITY,
        rcDestination: RECT {
            left: physical(a.x),
            top: physical(a.y),
            right: physical(b.x),
            bottom: physical(b.y),
        },
        rcSource: RECT {
            left: sx(a.x),
            top: sy(a.y),
            right: sx(b.x),
            bottom: sy(b.y),
        },
        opacity: (255. * alpha) as u8,
        fVisible: 1,
        ..Default::default()
    };
    unsafe {
        DwmUpdateThumbnailProperties(id, &props);
    }
}
struct Entry {
    source: Source,
    name: String,
    image: Option<Arc<RenderImage>>,
}
struct Tile {
    entry: Entry,
    thumb: Option<Thumbnail>,
}
pub struct Picker {
    audit: bool,
    items: Vec<Tile>,
    started: Instant,
    closing: Option<Instant>,
    loaded: bool,
    hover: Option<(Source, Instant)>,
    selected: Option<Source>,
}
// Read one downscaled monitor thumbnail on the background executor. No image
// is written to disk or sent to the peer while the chooser is open.
fn display_image(raw: isize) -> Option<Arc<RenderImage>> {
    const W: i32 = 400;
    const H: i32 = 225;
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let mut data = vec![0u8; (W * H * 4) as usize];
    // SAFETY: dimensions match the 32-bit DIB. Restore the original bitmap
    // before readback and release all owned handles even on capture failure.
    unsafe {
        if GetMonitorInfoW(raw as _, &mut info) == 0 {
            return None;
        }
        let r = info.rcMonitor;
        let dc = GetDC(std::ptr::null_mut());
        if dc.is_null() {
            return None;
        }
        let mem = CreateCompatibleDC(dc);
        let bmp = CreateCompatibleBitmap(dc, W, H);
        let mut ok = false;
        if !mem.is_null() && !bmp.is_null() {
            let old = SelectObject(mem, bmp);
            SetStretchBltMode(mem, HALFTONE);
            let copied = StretchBlt(
                mem,
                0,
                0,
                W,
                H,
                dc,
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SRCCOPY,
            );
            SelectObject(mem, old);
            let mut header = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: W,
                    biHeight: -H,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            ok = copied != 0
                && GetDIBits(
                    mem,
                    bmp,
                    0,
                    H as u32,
                    data.as_mut_ptr().cast(),
                    &mut header,
                    DIB_RGB_COLORS,
                ) == H;
        }
        if !bmp.is_null() {
            DeleteObject(bmp);
        }
        if !mem.is_null() {
            DeleteDC(mem);
        }
        ReleaseDC(std::ptr::null_mut(), dc);
        if !ok {
            return None;
        }
    }
    for pixel in data.as_chunks_mut::<4>().0 {
        pixel[3] = 255
    }
    Some(Arc::new(RenderImage::new([image::Frame::new(
        image::RgbaImage::from_raw(W as u32, H as u32, data)?,
    )])))
}
fn discover(english: bool) -> Vec<Entry> {
    let mut out = Vec::new();
    for (i, m) in Monitor::enumerate()
        .unwrap_or_default()
        .into_iter()
        .enumerate()
    {
        let raw = m.as_raw_hmonitor() as isize;
        let Ok(device) = m.device_name() else {
            continue;
        };
        let name = format!(
            "{} {} · {}",
            if english { "Screen" } else { "מסך" },
            i + 1,
            m.name().unwrap_or_else(|_| device.clone())
        );
        out.push(Entry {
            source: Source::Display(raw, device),
            name,
            image: display_image(raw),
        });
    }
    for window in NativeWindow::enumerate().unwrap_or_default() {
        let (Ok(pid), Ok(name)) = (window.process_id(), window.title()) else {
            continue;
        };
        let raw = window.as_raw_hwnd();
        if pid == std::process::id()
            || name.trim().is_empty()
            || unsafe { IsIconic(raw as HWND) } != 0
        {
            continue;
        }
        let mut cloaked = 0u32;
        unsafe {
            DwmGetWindowAttribute(
                raw as HWND,
                DWMWA_CLOAKED as u32,
                (&mut cloaked as *mut u32).cast(),
                4,
            );
        }
        if cloaked == 0 {
            out.push(Entry {
                source: Source::Window(raw as isize, pid),
                name,
                image: None,
            });
        }
    }
    out
}
impl Picker {
    pub(super) fn retire(self, images: &mut Vec<Arc<RenderImage>>) {
        images.extend(self.items.into_iter().filter_map(|tile| tile.entry.image));
    }
}
impl Studio {
    // The isolated visual audit uses only images of its own application.
    pub(crate) fn audit_picker(&mut self, name: &str, dir: &std::path::Path) {
        let mut items = Vec::new();
        if name == "picker-grid" {
            for (title, page) in [
                ("לוח עבודה", "board"),
                ("כרטיס חדש", "compose"),
                ("סנכרון קוד חי", "sync"),
                ("כללי ושפה", "general"),
            ] {
                if let Ok(img) = image::open(dir.join(format!("{page}.png"))) {
                    let mut pixels = img.thumbnail(400, 225).into_rgba8();
                    for pixel in pixels.pixels_mut() {
                        pixel.0.swap(0, 2)
                    }
                    let image = Some(Arc::new(RenderImage::new([image::Frame::new(pixels)])));
                    items.push(Tile {
                        entry: Entry {
                            name: title.to_owned(),
                            source: Source::Window(0, 0),
                            image,
                        },
                        thumb: None,
                    })
                }
            }
        }
        self.media.picker = Some(Picker {
            audit: true,
            started: Instant::now(),
            items,
            loaded: name != "picker-loading",
            closing: None,
            hover: None,
            selected: None,
        })
    }
    pub fn open_picker(&mut self, cx: &mut Context<Self>) {
        if self.media.picker.is_some() || !self.live.connected() || self.state.locked() {
            return;
        }
        let started = Instant::now();
        self.media.select = None;
        self.media.picker = Some(Picker {
            audit: false,
            started,
            closing: None,
            items: vec![],
            loaded: false,
            hover: None,
            selected: None,
        });
        let english = crate::locale::english();
        cx.spawn(async move |this, cx| {
            loop {
                let entries = cx
                    .background_executor()
                    .spawn(async move { discover(english) })
                    .await;
                if !matches!(
                    this.update(cx, |s, cx| {
                        let Some(p) = s
                            .media
                            .picker
                            .as_mut()
                            .filter(|p| p.started == started && p.closing.is_none())
                        else {
                            return false;
                        };
                        let mut old = std::mem::take(&mut p.items);
                        p.items = entries
                            .into_iter()
                            .map(|entry| {
                                let thumb = old
                                    .iter_mut()
                                    .find(|t| t.entry.source == entry.source)
                                    .and_then(|t| t.thumb.take());
                                Tile { entry, thumb }
                            })
                            .collect();
                        for tile in old {
                            if let Some(image) = tile.entry.image {
                                cx.drop_image(image, None)
                            }
                        }
                        p.loaded = true;
                        cx.notify();
                        true
                    }),
                    Ok(true)
                ) {
                    break;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(500))
                    .await;
                if !matches!(
                    this.update(cx, |s, _| s
                        .media
                        .picker
                        .as_ref()
                        .is_some_and(|p| p.started == started && p.closing.is_none())),
                    Ok(true)
                ) {
                    break;
                }
            }
        })
        .detach();
        cx.notify()
    }
    pub fn dismiss_picker(&mut self, source: Option<Source>, cx: &mut Context<Self>) {
        if let Some(p) = &mut self.media.picker
            && p.closing.is_none()
        {
            p.closing = Some(Instant::now());
            p.selected = source;
            cx.notify()
        }
    }
    pub fn picker_panel(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let p = self.media.picker.as_mut()?;
        let closing = p.closing.is_some();
        let elapsed = p.closing.unwrap_or(p.started).elapsed().as_secs_f32();
        if (closing && elapsed >= 0.16)
            || (!p.audit && !self.live.connected())
            || self.state.locked()
            || self.page != crate::shell::Page::Voice
        {
            if let Some(p) = self.media.picker.take() {
                for tile in p.items {
                    if let Some(img) = tile.entry.image {
                        let _ = w.drop_image(img);
                    }
                }
                if !p.audit
                    && let Some(src) = p.selected
                    && self.live.connected()
                    && !self.state.locked()
                    && self.page == crate::shell::Page::Voice
                {
                    self.media.queue(Command::Share(src));
                    cx.notify()
                }
            }
            return None;
        }
        let progress = |seconds: f32| {
            let t = (elapsed / seconds).min(1.);
            if closing { 1. - t } else { t }
        };
        let t = ease_out(progress(0.16));
        let alpha = progress(0.14);
        if elapsed < 0.16 {
            w.request_animation_frame()
        }
        let cols = if w.viewport_size().width < px(640.) {
            1
        } else {
            2
        };
        let width = (f32::from(w.viewport_size().width) - 32.).min(672.) * (0.96 + 0.04 * t);
        let tile_width = (width - 34. - 12. * (cols - 1) as f32) / cols as f32;
        let mut grid = div()
            .id("source-grid")
            .w_full()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(12.));
        if p.items.is_empty() {
            grid = grid.child(center().py(px(48.)).child(label(
                if p.loaded {
                    "לא נמצאו מסכים זמינים לשיתוף."
                } else {
                    "טוען מסכים וחלונות פתוחים..."
                },
                12.5,
                0x94a3b8,
            )))
        }
        let dst = crate::audit::handle(w);
        for (r, chunk) in p.items.chunks_mut(cols).enumerate() {
            let mut line = row()
                .flex_shrink_0()
                .flex_row_reverse()
                .when(crate::locale::english(), |d| d.flex_row())
                .gap(px(12.));
            for (j, tile) in chunk.iter_mut().enumerate() {
                let index = r * cols + j;
                let entry = &tile.entry;
                let hovered = p
                    .hover
                    .as_ref()
                    .filter(|(source, _)| *source == entry.source)
                    .map_or(0., |(_, at)| (at.elapsed().as_secs_f32() / 0.15).min(1.));
                if hovered > 0. && hovered < 1. {
                    w.request_animation_frame()
                }
                let zoom = 1. + 0.02 * hovered;
                let mut preview = center()
                    .w_full()
                    .h(px((tile_width - 18.) * 9. / 16.))
                    .rounded(px(8.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(rgba(0xffffff1a))
                    .bg(rgb(0));
                if let Some(img) = &entry.image {
                    preview = preview.child(
                        gpui::img(img.clone())
                            .flex_shrink_0()
                            .size(relative(zoom))
                            .object_fit(ObjectFit::Cover),
                    )
                } else if let Source::Window(raw, _) = entry.source
                    && let Some(dst) = dst
                {
                    if tile.thumb.is_none() {
                        tile.thumb = Thumbnail::new(dst, raw)
                    }
                    if let Some(thumb) = &tile.thumb {
                        thumb.hide();
                        let id = thumb.0;
                        preview = preview.child(
                            canvas(
                                |_, _, _| (),
                                move |b, _, w, _| draw_window(id, b, w, t * alpha, zoom),
                            )
                            .size_full(),
                        )
                    }
                }
                let source = entry.source.clone();
                let hover_source = source.clone();
                let key: SharedString = if p.audit {
                    format!("audit-tile-{index}").into()
                } else {
                    format!("share-source-{source:?}").into()
                };
                line = line.child(
                    col()
                        .id(key)
                        .w(px(tile_width))
                        .p(px(8.))
                        .rounded(px(12.))
                        .gap(px(8.))
                        .bg(rgba(0xffffff08))
                        .border_1()
                        .border_color(rgba(0xffffff1a))
                        .cursor_pointer()
                        .hover(|d| d.bg(rgba(0x5b9bd51a)).border_color(rgba(0x5b9bd580)))
                        .active(|d| d.bg(rgba(0x5b9bd535)))
                        .on_hover(cx.listener(move |s, on: &bool, _, cx| {
                            if let Some(p) = &mut s.media.picker {
                                if *on {
                                    p.hover = Some((hover_source.clone(), Instant::now()));
                                } else if p
                                    .hover
                                    .as_ref()
                                    .is_some_and(|(src, _)| src == &hover_source)
                                {
                                    p.hover = None;
                                }
                                cx.notify()
                            }
                        }))
                        .child(preview)
                        .child(
                            label(entry.name.clone(), 12., 0xe2e8f0)
                                .font_weight(FontWeight::MEDIUM)
                                .px(px(4.))
                                .truncate()
                                .when(!crate::locale::english(), |d| d.text_right()),
                        )
                        .on_click(cx.listener(move |s, _, _, cx| {
                            cx.stop_propagation();
                            s.dismiss_picker(Some(source.clone()), cx)
                        })),
                );
            }
            grid = grid.child(line)
        }
        let panel = col()
            .relative()
            .top(px((1. - t) * 8.))
            .w(px(width))
            .max_h(px(f32::from(w.viewport_size().height) * 0.8))
            .bg(rgb(0x0b111a))
            .border_1()
            .border_color(rgba(0xffffff26))
            .rounded(px(16.))
            .overflow_hidden()
            .shadow_2xl()
            .opacity(t)
            .child(
                row()
                    .px(px(20.))
                    .py(px(14.))
                    .gap(px(8.))
                    .flex_shrink_0()
                    .border_b_1()
                    .border_color(rgba(0xffffff1a))
                    .child(
                        center()
                            .id("picker-x")
                            .size(px(24.))
                            .rounded(px(8.))
                            .cursor_pointer()
                            .hover(|d| d.bg(rgba(0xffffff1a)))
                            .child(icon(glyph!("x"), 16., 0x94a3b8))
                            .on_click(cx.listener(|s, _, _, cx| s.dismiss_picker(None, cx))),
                    )
                    .child(div().flex_1())
                    .child(
                        label("בחר מסך או חלון לשיתוף", 14.5, 0xffffff)
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(icon(glyph!("monitor"), 16., BLUE)),
            )
            .child(grid);
        Some(
            center()
                .absolute()
                .inset_0()
                .size_full()
                .occlude()
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .size_full()
                        .id("picker-backdrop")
                        .bg(crate::ui::frost())
                        .opacity(alpha)
                        .on_click(cx.listener(|s, _, _, cx| s.dismiss_picker(None, cx))),
                )
                .child(panel.occlude()),
        )
    }
}

#[cfg(test)]
#[core::prelude::v1::test]
fn dwm_fixture_preview_lifetime() {
    if std::env::var_os("RA_WINDOW_TEST").is_none() {
        return;
    }
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    struct Fixture(HWND);
    impl Drop for Fixture {
        fn drop(&mut self) {
            unsafe {
                DestroyWindow(self.0);
            }
        }
    }
    let create = |x| {
        let class: Vec<_> = "STATIC\0".encode_utf16().collect();
        // SAFETY: these independent test windows are owned by this thread.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                class.as_ptr(),
                std::ptr::null(),
                WS_POPUP | WS_VISIBLE,
                x,
                32,
                320,
                180,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            )
        };
        assert!(!hwnd.is_null());
        Fixture(hwnd)
    };
    let from = create(10);
    let to = create(360);
    let thumb = Thumbnail::new(to.0 as isize, from.0 as isize).expect("DWM registration");
    let mut size = SIZE::default();
    let id = thumb.0;
    let props = DWM_THUMBNAIL_PROPERTIES {
        dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE,
        rcDestination: RECT {
            left: 0,
            top: 0,
            right: 160,
            bottom: 90,
        },
        fVisible: 1,
        ..Default::default()
    };
    unsafe {
        assert!(DwmUpdateThumbnailProperties(id, &props) >= 0);
        assert!(DwmQueryThumbnailSourceSize(id, &mut size) >= 0);
        assert_eq!((size.cx, size.cy), (320, 180));
        drop(thumb);
        assert!(DwmQueryThumbnailSourceSize(id, &mut size) < 0);
    }
}
