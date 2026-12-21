use gpui::{prelude::*, *};

pub const CANVAS: u32 = 0x0d0f12;
pub const PANEL: u32 = 0x14171c;
pub const FIELD: u32 = 0x1a1e25;
pub const BORDER: u32 = 0x2c333f;
pub const LINE: u32 = 0x282c32;
pub const TEXT: u32 = 0xecf0f6;
pub const MUTED: u32 = 0x96a2b2;
pub const SUBTLE: u32 = 0x667282;
pub const BLUE: u32 = 0x5b9bd5;
pub const HOVER: u32 = 0x7bb3e8;
pub const ACTIVE: u32 = 0x345270;
pub const GREEN: u32 = 0x10b981;
pub const AMBER: u32 = 0xf59e0b;
pub const RED: u32 = 0xef4444;

pub fn paint(c: u32) -> Rgba {
    rgb(crate::locale::color(c))
}
pub type Icon = &'static [u8];
macro_rules! glyph {
    ($name:literal) => {
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/assets/icons/",
            $name,
            ".svg"
        )) as &'static [u8]
    };
}
pub(crate) use glyph;
pub fn icon(data: Icon, size: f32, color: u32) -> Svg {
    svg()
        .data(data)
        .size(px(size))
        .flex_shrink_0()
        .text_color(paint(color))
}
pub fn row() -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .when(crate::locale::english(), |s| s.flex_row_reverse())
}
pub fn col() -> Div {
    div().flex().flex_col()
}
pub fn center() -> Div {
    row().justify_center()
}
pub fn label(text: impl Into<SharedString>, size: f32, color: u32) -> Div {
    div()
        .text_size(px(size))
        .line_height(px(size * 1.5))
        .text_color(paint(color))
        .whitespace_nowrap()
        .child(crate::locale::localized(text.into()))
}
pub fn bold(text: impl Into<SharedString>, size: f32, color: u32) -> Div {
    label(text, size, color).font_weight(FontWeight::BOLD)
}
pub fn mono(text: impl Into<SharedString>, size: f32, color: u32) -> Div {
    label(text, size, color).font_family("Consolas")
}
pub fn stack(title: &str, body: &str) -> Div {
    col()
        .items_end()
        .when(crate::locale::english(), |s| s.items_start())
        .gap(px(3.))
        .child(bold(title.to_owned(), 14., TEXT))
        .child(label(body.to_owned(), 12.5, MUTED))
}
pub fn glass(token: u32, alpha: f32) -> Rgba {
    let mut c = paint(token);
    c.a = alpha;
    c
}
pub fn popover() -> Div {
    col()
        .p(px(4.))
        .gap(px(2.))
        .border_1()
        .border_color(glass(BORDER, 0.95))
        .bg(glass(PANEL, 0.985))
        .rounded(px(10.))
        .shadow_md()
        .occlude()
}
pub fn panel() -> Div {
    col()
        .bg(glass(PANEL, 0.86))
        .border_1()
        .border_color(paint(LINE))
        .rounded(px(16.))
        .overflow_hidden()
}
pub fn chip(data: Icon, title: &'static str, primary: bool) -> Div {
    let color = if primary { CANVAS } else { MUTED };
    center()
        .h(px(32.))
        .px(px(13.))
        .gap(px(7.))
        .rounded(px(8.))
        .bg(paint(if primary { BLUE } else { FIELD }))
        .border_1()
        .border_color(paint(if primary { BLUE } else { BORDER }))
        .child(label(title, 12., color).font_weight(FontWeight::MEDIUM))
        .child(icon(data, 14., color))
}
pub fn dot(color: u32, size: f32) -> Div {
    div().size(px(size)).rounded_full().bg(paint(color))
}
pub fn rule() -> Div {
    div().w_full().h(px(1.)).flex_shrink_0().bg(paint(LINE))
}
pub fn brand_version() -> Div {
    mono(crate::engine::VERSION, 10., BLUE)
        .px(px(7.))
        .py(px(2.))
        .bg(paint(FIELD))
        .border_1()
        .border_color(paint(BORDER))
        .rounded(px(4.))
}
pub fn caption_buttons(maximized: bool) -> Div {
    let button = |area, glyph, danger| {
        center()
            .size(px(30.))
            .rounded(px(5.))
            .text_color(paint(MUTED))
            .window_control_area(area)
            .hover(move |s| {
                s.bg(paint(if danger { 0xbc3848 } else { BORDER }))
                    .text_color(paint(TEXT))
            })
            .child(icon(glyph, 13., MUTED))
    };
    row()
        .flex_row()
        .gap(px(5.))
        .child(button(WindowControlArea::Close, glyph!("x"), true))
        .child(button(
            WindowControlArea::Max,
            if maximized {
                glyph!("copy")
            } else {
                glyph!("square")
            },
            false,
        ))
        .child(button(WindowControlArea::Min, glyph!("minus"), false))
}

// Paint the grid in one canvas instead of allocating a view per dot.
fn glow(x: f32, y: f32, r: f32, color: u32, opacity: f32) -> impl IntoElement {
    // One reusable alpha ramp per color. Scale it on the GPU at any DPI.
    use std::sync::{Arc, OnceLock};
    static RAMPS: [OnceLock<Arc<RenderImage>>; 3] = [const { OnceLock::new() }; 3];
    let slot = match color {
        BLUE => 0,
        HOVER => 1,
        _ => 2,
    };
    let image = RAMPS[slot].get_or_init(|| {
        let data = image::RgbaImage::from_fn(128, 128, |i, j| {
            let distance = (i as f32 - 63.5).hypot(j as f32 - 63.5) / 64.;
            image::Rgba([
                color as u8,
                (color >> 8) as u8,
                (color >> 16) as u8,
                ((1. - distance) * 255.) as u8,
            ])
        });
        Arc::new(RenderImage::new([image::Frame::new(data)]))
    });
    img(image.clone())
        .absolute()
        .left(relative(x))
        .top(relative(y))
        .ml(px(-r))
        .mt(px(-r))
        .size(px(2. * r))
        .opacity(opacity)
}
pub fn background(step: f32) -> impl IntoElement {
    let login = step == 18.;
    let accent = crate::locale::color(BLUE);
    let dots = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);
            let mut y = step / 2.;
            while y < h {
                let mut x = step / 2.;
                while x < w {
                    let pos = bounds.origin + point(px(x), px(y));
                    window.paint_quad(fill(
                        Bounds::new(pos, size(px(2.), px(2.))),
                        rgba(if login {
                            if (x as i32) % 36 == 27 && (y as i32) % 36 == 27 {
                                0xa1cff829
                            } else {
                                0x7bb3e823
                            }
                        } else if accent == BLUE {
                            0x7bb3e80e
                        } else {
                            0x0b162813
                        }),
                    ));
                    x += step;
                }
                y += step;
            }
        },
    )
    .absolute()
    .size_full()
    .inset_0();
    let base = div()
        .absolute()
        .inset_0()
        .size_full()
        .overflow_hidden()
        .child(dots);
    if login {
        base.child(glow(0.8, 0.85, 266., HOVER, 0.08))
            .child(glow(0.5, 0.45, 353.6, BLUE, 0.14))
    } else {
        base.child(glow(0.88, 0.95, 312., accent, 0.045))
            .child(glow(0.15, 0., 384., accent, 0.065))
    }
}

pub struct Grid;
impl Render for Grid {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        background(22.)
    }
}

pub fn notice_color(value: &str) -> u32 {
    match value {
        "amber" => AMBER,
        "emerald" => GREEN,
        "electric" => HOVER,
        _ => BLUE,
    }
}

pub fn ease_out(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    if x == 0. || x == 1. {
        return x;
    }
    let mut lo = 0.;
    let mut hi = 1.;
    for _ in 0..12 {
        let t = (lo + hi) * 0.5;
        let u = 1. - t;
        let sample = 3. * u * u * t * 0.22 + 3. * u * t * t * 0.36 + t * t * t;
        if sample < x { lo = t } else { hi = t }
    }
    1. - (1. - (lo + hi) * 0.5f32).powi(3)
}

// Reserved color shared with the D3D11 backdrop pass. Other renderers get a tint.
pub fn frost() -> Hsla {
    hsla(0.58203125, 0.375, 0.0625, 0.60)
}

pub trait KeyboardControl {
    fn keyboard_control(self) -> Self;
}
impl KeyboardControl for Stateful<Div> {
    fn keyboard_control(self) -> Self {
        self.focusable()
            .tab_stop(true)
            .focus_visible(|style| style.border_2().border_color(rgb(0x58a6ff)))
    }
}
