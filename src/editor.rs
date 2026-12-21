use crate::feedback::transport::Error;
use crate::{account::Field, feedback::Field as ReportField, shell::Studio, ui::*};
use gpui::{prelude::*, *};
use std::{cell::RefCell, rc::Rc};
use unicode_segmentation::UnicodeSegmentation;
use zeroize::Zeroizing;
#[derive(Clone, Copy, PartialEq)]
pub enum Target {
    Account(Field),
    Live(&'static str),
    Search,
    Feedback(ReportField),
}
struct Snapshot {
    value: Zeroizing<String>,
    anchor: usize,
    cursor: usize,
}

pub const MARKS: [&str; 5] = ["**", "*", "__", "`", "```"];

pub fn markup_shortcut(key: &Keystroke) -> Option<usize> {
    if !key.modifiers.control || key.modifiers.alt {
        return None;
    }
    match key.key.as_str() {
        "b" => Some(0),
        "i" => Some(1),
        "u" => Some(2),
        "e" => Some(if key.modifiers.shift { 4 } else { 3 }),
        _ => None,
    }
}
#[derive(Default)]
pub struct Editor {
    pub text: Zeroizing<String>,
    pub cursor: usize,
    pub anchor: usize,
    undo: Vec<Snapshot>,
    view: Rc<RefCell<Viewport>>,
}
impl Editor {
    pub fn place_end(&mut self, n: usize) {
        self.anchor = n;
        self.cursor = n;
    }
    pub fn external<R>(&mut self, value: &mut String, op: impl FnOnce(&mut Self) -> R) -> R {
        std::mem::swap(value, &mut self.text);
        self.place(self.cursor, true);
        self.anchor = self
            .text
            .floor_char_boundary(self.anchor.min(self.text.len()));
        let r = op(self);
        std::mem::swap(value, &mut self.text);
        r
    }
    fn save(&mut self) {
        while !self.undo.is_empty()
            && (self.undo.len() >= 32 || (self.undo.len() + 1) * self.text.len() > 512000)
        {
            self.undo.remove(0);
        }
        self.undo.push(Snapshot {
            value: self.text.clone(),
            anchor: self.anchor,
            cursor: self.cursor,
        });
    }
    fn undo(&mut self) {
        if let Some(s) = self.undo.pop() {
            self.text = s.value;
            self.anchor = s.anchor;
            self.cursor = s.cursor;
        }
    }
    fn click(&mut self, i: usize, shift: bool, n: usize) {
        self.place(i, shift);
        if n >= 3 {
            self.anchor = 0;
            self.cursor = self.text.len();
        } else if n == 2 {
            let p = self.cursor.min(self.text.len().saturating_sub(1));
            if let Some((a, word)) = self
                .text
                .split_word_bound_indices()
                .find(|(a, w)| p < *a + w.len())
            {
                self.anchor = a;
                self.cursor = a + word.len();
            }
        }
    }
    pub fn count(&self) -> usize {
        self.text.encode_utf16().count()
    }
    pub fn range(&self) -> std::ops::Range<usize> {
        self.anchor.min(self.cursor)..self.anchor.max(self.cursor)
    }
    pub fn place(&mut self, position: usize, shift: bool) {
        let i = self.text.floor_char_boundary(position.min(self.text.len()));
        if !shift {
            self.anchor = i
        }
        self.cursor = i
    }
    fn prev(&self) -> usize {
        self.text[..self.cursor]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(i, _)| i)
    }
    fn next(&self) -> usize {
        self.cursor
            + self.text[self.cursor..]
                .graphemes(true)
                .next()
                .map_or(0, str::len)
    }
    pub fn replace(&mut self, s: &str, limit: usize) -> Result<(), Error> {
        let range = self.range();
        let units = self.count() - self.text[range.clone()].encode_utf16().count();
        let mut available = limit.saturating_sub(units);
        let mut byte_budget = if limit == 100000 {
            limit.saturating_sub(self.text.len() - range.len())
        } else {
            usize::MAX
        };
        let mut n = 0;
        for c in s.chars() {
            if available < c.len_utf16() || byte_budget < c.len_utf8() {
                break;
            }
            n += c.len_utf8();
            byte_budget -= c.len_utf8();
            available -= c.len_utf16()
        }
        if n > 0 || s.is_empty() {
            if range.is_empty() && n == 0 {
                return Ok(());
            }
            self.save();
            let at = range.start + n;
            self.text.replace_range(range, &s[..n]);
            self.place(at, false);
        }
        if n < s.len() {
            Err(Error::Length)
        } else {
            Ok(())
        }
    }
    pub fn wrap(&mut self, mark: &str) -> Result<(), Error> {
        if self.count() + 2 * mark.len() > 4096 {
            return Err(Error::Length);
        }
        let r = self.range();
        self.save();
        self.text.insert_str(r.end, mark);
        self.text.insert_str(r.start, mark);
        self.anchor = r.start + mark.len();
        self.cursor = r.end + mark.len();
        Ok(())
    }
    pub fn key(
        &mut self,
        k: &Keystroke,
        limit: usize,
        multiline: bool,
        cx: &mut App,
    ) -> Result<(), Error> {
        let shift = k.modifiers.shift;
        if k.modifiers.control {
            match k.key.as_str() {
                "z" => self.undo(),
                "a" => {
                    self.anchor = 0;
                    self.cursor = self.text.len()
                }
                "c" | "x" if !self.range().is_empty() => {
                    cx.write_to_clipboard(ClipboardItem::new_string(
                        self.text[self.range()].to_owned(),
                    ));
                    if k.key == "x" {
                        self.replace("", limit)?
                    }
                }
                "v" => {
                    if let Some(v) = cx.read_from_clipboard().and_then(|i| i.text()) {
                        let pasted = Zeroizing::new(v);
                        let value = Zeroizing::new(if !multiline {
                            pasted.replace(['\r', '\n'], " ")
                        } else {
                            pasted.replace("\r\n", "\n")
                        });
                        self.replace(&value, limit)?
                    }
                }
                _ => {}
            }
            return Ok(());
        }
        match k.key.as_str() {
            "left" | "right" | "up" | "down" => {
                let forward = matches!(k.key.as_str(), "right" | "down");
                let next = self.view.borrow().navigate(self.cursor, k.key.as_str());
                let rtl = self
                    .text
                    .chars()
                    .find(|c| c.is_alphabetic())
                    .is_some_and(|c| {
                        matches!(
                            unicode_bidi::bidi_class(c),
                            unicode_bidi::BidiClass::R | unicode_bidi::BidiClass::AL
                        )
                    });
                let to = if !shift
                    && !self.range().is_empty()
                    && matches!(k.key.as_str(), "left" | "right")
                {
                    if forward != rtl {
                        self.range().end
                    } else {
                        self.range().start
                    }
                } else {
                    next.unwrap_or_else(|| {
                        if forward != rtl {
                            self.next()
                        } else {
                            self.prev()
                        }
                    })
                };
                self.place(to, shift)
            }
            "home" => self.place(0, shift),
            "end" => self.place(self.text.len(), shift),
            "delete" | "backspace" => {
                if self.range().is_empty() {
                    self.anchor = if k.key == "delete" {
                        self.next()
                    } else {
                        self.prev()
                    }
                }
                self.replace("", limit)?
            }
            "enter" if multiline => self.replace("\n", limit)?,
            _ => {
                if let Some(c) = &k.key_char
                    && !c.chars().any(char::is_control)
                {
                    self.replace(c, limit)?
                }
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[core::prelude::v1::test]
    fn undo_restores_both_selection_and_unicode_text() {
        let mut e = Editor::default();
        let mut value = "שלום from Rust".to_string();
        e.external(&mut value, |e| {
            e.click(2, false, 2);
            assert_eq!(&e.text[e.range()], "שלום");
            e.replace("hello", 150).expect("replace");
        });
        assert_eq!(value, "hello from Rust");
        e.external(&mut value, |e| {
            e.undo();
            assert_eq!(&e.text[e.range()], "שלום");
        });
        assert_eq!(value, "שלום from Rust");
    }
    #[core::prelude::v1::test]
    fn grapheme_navigation_and_format_undo() {
        let mut e = Editor::default();
        e.replace("a👩‍💻שׁ", 150).expect("insert");
        e.place(e.prev(), false);
        assert_eq!(e.cursor, "a👩‍💻".len());
        assert_eq!(e.prev(), 1);
        e.place(1, true);
        e.wrap("**").expect("wrap");
        e.undo();
        assert_eq!(&e.text[e.range()], "👩‍💻");
        assert_eq!(e.cursor, 1);
    }
    #[core::prelude::v1::test]
    fn rtl_visual_hits_follow_byte_offsets() {
        let row = Line {
            start: 0,
            end: 4,
            x: 90.,
            width: 20.,
            cells: vec![
                Cell {
                    left: 0.,
                    right: 11.,
                    a: 4,
                    b: 2,
                },
                Cell {
                    left: 11.,
                    right: 20.,
                    a: 2,
                    b: 0,
                },
            ],
        };
        assert_eq!(row.pick(92.), 4);
        assert_eq!(row.pick(101.), 2);
        assert_eq!(row.pick(109.), 0);
        assert_eq!(row.caret(2), 101.);
        let v = Viewport {
            rows: vec![row],
            ..Default::default()
        };
        assert_eq!(v.navigate(0, "left"), Some(2));
        assert_eq!(v.navigate(2, "right"), Some(0));
    }
    #[core::prelude::v1::test]
    fn wraps_selection_and_places_caret() {
        for mark in MARKS {
            let mut edit = Editor::default();
            edit.replace("שלום", 4096).expect("insert");
            edit.anchor = 0;
            edit.wrap(mark).expect("format");
            assert_eq!(edit.text.as_str(), format!("{mark}שלום{mark}"));
            assert_eq!(&edit.text[edit.range()], "שלום");
            let mut blank = Editor::default();
            blank.wrap(mark).expect("format");
            blank.replace("x", 4096).expect("insert");
            assert_eq!(blank.text.as_str(), format!("{mark}x{mark}"))
        }
    }
    #[core::prelude::v1::test]
    fn hard_limit_includes_markdown_and_surrogate_pairs() {
        let mut e = Editor::default();
        assert!(e.replace(&"😀".repeat(76), 150).is_err());
        assert_eq!(e.count(), 150);
        e.replace(&"x".repeat(3946), 4096).expect("remaining");
        assert!(e.wrap("*").is_err());
        assert_eq!(e.count(), 4096)
    }
}

// All offsets are UTF-8 bytes in the logical string. Cells follow DirectWrite's
// visual order, including when a line contains both Hebrew and Latin runs.
#[derive(Default)]
struct Viewport {
    rows: Vec<Line>,
    offset: f32,
    pan: f32,
    last: Option<(usize, usize)>,
    top: f32,
    height: f32,
}
const LH: f32 = 20.;
struct Line {
    start: usize,
    end: usize,
    x: f32,
    cells: Vec<Cell>,
    width: f32,
}
struct Cell {
    left: f32,
    right: f32,
    a: usize,
    b: usize,
}
impl Line {
    fn pick(&self, x: f32) -> usize {
        let x = x - self.x;
        for c in &self.cells {
            if x < (c.left + c.right) * 0.5 {
                return c.a;
            }
            if x < c.right {
                return c.b;
            }
        }
        self.cells.last().map_or(self.start, |c| c.b)
    }
    fn caret(&self, i: usize) -> f32 {
        self.x
            + self
                .cells
                .iter()
                .find_map(|c| {
                    if c.a == i {
                        Some(c.left)
                    } else if c.b == i {
                        Some(c.right)
                    } else {
                        None
                    }
                })
                .unwrap_or(0.)
    }
}
impl Viewport {
    fn pick(&self, p: Point<Pixels>) -> usize {
        let y = ((f32::from(p.y) - self.top + self.offset) / LH).floor() as usize;
        self.rows
            .get(y)
            .or_else(|| self.rows.last())
            .map_or(0, |r| r.pick(p.x.into()))
    }
    fn row(&self, i: usize) -> usize {
        self.rows
            .partition_point(|l| l.start <= i)
            .saturating_sub(1)
    }
    fn navigate(&self, i: usize, key: &str) -> Option<usize> {
        let y = self.row(i);
        let row = self.rows.get(y)?;
        let x = row.caret(i);
        match key {
            "up" => Some(self.rows.get(y.saturating_sub(1))?.pick(x)),
            "down" => Some(self.rows.get((y + 1).min(self.rows.len() - 1))?.pick(x)),
            "left" => row
                .cells
                .iter()
                .rev()
                .find(|c| c.left + row.x < x - 0.1)
                .map(|c| c.a),
            _ => row
                .cells
                .iter()
                .find(|c| c.right + row.x > x + 0.1)
                .map(|c| c.b),
        }
    }
    fn scroll(&mut self, by: f32) {
        self.offset =
            (self.offset + by).clamp(0., (self.rows.len() as f32 * LH - self.height).max(0.))
    }
}
fn shape(w: &Window, s: &str, mono: bool, color: Rgba) -> ShapedLine {
    let mut run = w.text_style().to_run(s.len());
    run.font.family = if mono { "Consolas" } else { "Heebo" }.into();
    run.color = color.into();
    w.text_system()
        .shape_line(s.to_owned().into(), px(13.), &[run], None)
}
fn cells(line: &ShapedLine, s: &str, base: usize, mask: Option<&[usize]>) -> Vec<Cell> {
    let levels = unicode_bidi::BidiInfo::new(s, None);
    let mut starts: Vec<_> = s.grapheme_indices(true).map(|(i, _)| i).collect();
    starts.push(s.len());
    let mut points: Vec<(usize, f32)> = Vec::with_capacity(starts.len());
    for glyph in line.runs.iter().flat_map(|r| r.glyphs.iter()) {
        let i = starts
            .partition_point(|&p| p <= glyph.index)
            .saturating_sub(1);
        if i + 1 < starts.len() && points.last().is_none_or(|p| p.0 != i) {
            points.push((i, glyph.position.x.into()))
        }
    }
    let index = |k: usize| base + mask.map_or(starts[k], |m| m[k]);
    let mut out = Vec::with_capacity(points.len());
    for (n, &(k, left)) in points.iter().enumerate() {
        let right = points.get(n + 1).map_or(line.width.into(), |v| v.1);
        let (mut a, mut b) = (index(k), index(k + 1));
        if levels.levels.get(starts[k]).is_some_and(|l| l.is_rtl()) {
            std::mem::swap(&mut a, &mut b)
        }
        out.push(Cell { left, right, a, b })
    }
    out
}
#[derive(Default)]
pub struct Style {
    pub multi: bool,
    pub code: bool,
    pub secret: bool,
    pub right: bool,
}
impl Target {
    fn change(self, s: &mut Studio, op: impl FnOnce(&mut Editor)) {
        match self {
            Self::Feedback(f) => {
                if let Some(e) = s.feedback.as_mut().and_then(|r| r.focus_editor(f)) {
                    op(e)
                }
            }
            Self::Search => {
                if !s.search {
                    s.open_search();
                } else {
                    s.search_edit.external(&mut s.query, op)
                }
            }
            Self::Live(k) => {
                s.state.input = None;
                s.live.focus = Some(k);
                s.live
                    .edits
                    .entry(k)
                    .or_default()
                    .external(s.live.fields.entry(k).or_default(), op)
            }
            Self::Account(f) => {
                s.live.focus = None;
                s.state.column_menu = false;
                s.state.input = Some(f);
                s.state.with_editor(f, op)
            }
        }
    }
    pub fn surface(
        self,
        value: &str,
        hint: &str,
        state: Option<&Editor>,
        active: bool,
        style: Style,
        cx: &Context<Studio>,
    ) -> Stateful<Div> {
        let raw = if style.secret {
            "•".repeat(value.graphemes(true).count())
        } else if !style.multi {
            value.replace('\n', "↵")
        } else {
            value.to_owned()
        };
        let map = if style.secret || (!style.multi && value.contains('\n')) {
            Some(
                value
                    .grapheme_indices(true)
                    .map(|p| p.0)
                    .chain([value.len()])
                    .collect::<Vec<_>>(),
            )
        } else {
            None
        };
        let hint = if style.right && hint.ends_with(['…', '.']) {
            format!("{hint}\u{200f}")
        } else {
            hint.to_owned()
        };
        let view = state.map(|e| e.view.clone()).unwrap_or_default();
        let (cursor, anchor) = state
            .filter(|_| active)
            .map_or((value.len(), value.len()), |e| {
                (e.cursor.min(value.len()), e.anchor.min(value.len()))
            });
        let drag = view.clone();
        let down = view.clone();
        let wheel = view.clone();
        let id: ElementId = match self {
            Self::Account(field) => ("account-editor", field as usize).into(),
            Self::Live(field) => (ElementId::from("live-editor"), field).into(),
            Self::Search => "search-editor".into(),
            Self::Feedback(field) => ("feedback-editor", field as usize).into(),
        };
        div()
            .id(id)
            .keyboard_control()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .cursor_text()
            .on_key_down(cx.listener(move |s, event: &KeyDownEvent, _, _| {
                if !matches!(event.keystroke.key.as_str(), "tab" | "escape") {
                    self.change(s, |_| {});
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, e: &MouseDownEvent, _, cx| {
                    let i = down.borrow().pick(e.position);
                    self.change(s, |edit| {
                        edit.view = down.clone();
                        edit.click(i, e.modifiers.shift, e.click_count)
                    });
                    cx.stop_propagation();
                    cx.notify()
                }),
            )
            .on_mouse_move(cx.listener(move |s, e: &MouseMoveEvent, _, cx| {
                if active && e.dragging() {
                    let i = drag.borrow().pick(e.position);
                    self.change(s, |edit| edit.place(i, true));
                    cx.notify()
                }
            }))
            .on_scroll(cx.listener(move |_, e: &ScrollEvent, _, cx| {
                if style.multi && wheel.borrow().rows.len() as f32 * LH > wheel.borrow().height {
                    wheel
                        .borrow_mut()
                        .scroll(-f32::from(e.delta.pixel_delta(px(LH)).y));
                    cx.stop_propagation();
                    cx.notify()
                }
            }))
            .child(
                canvas(
                    |_, _, _| (),
                    move |b, _, w, cx| {
                        let mut v = view.borrow_mut();
                        v.rows.clear();
                        let width = f32::from(b.size.width).max(2.);
                        let height = f32::from(b.size.height);
                        v.height = height;
                        let origin = f32::from(b.origin.x);
                        v.top = f32::from(b.origin.y)
                            + if style.multi { 0. } else { (height - LH) * 0.5 };
                        let mut lines = vec![];
                        let mut base = 0;
                        let color = paint(TEXT);
                        for p in raw.split('\n') {
                            let full = shape(w, p, style.code, color);
                            let mut boxes = cells(&full, p, base, map.as_deref());
                            if !style.multi || full.width <= px(width - 1.) {
                                let end = map.as_ref().map_or(base + p.len(), |m| {
                                    m.last().copied().unwrap_or_default()
                                });
                                v.rows.push(Line {
                                    start: base,
                                    end,
                                    x: origin,
                                    cells: boxes,
                                    width: full.width.into(),
                                });
                                lines.push(full)
                            } else {
                                boxes.sort_by_key(|c| c.a.min(c.b));
                                let mut start = base;
                                let mut used = 0.;
                                for cell in boxes.iter().chain(std::iter::once(&Cell {
                                    a: base + p.len(),
                                    b: base + p.len(),
                                    left: 0.,
                                    right: width,
                                })) {
                                    let at = cell.a.min(cell.b);
                                    let advance = cell.right - cell.left;
                                    if used + advance > width - 1. && at > start {
                                        let part = &p[start - base..at - base];
                                        let l = shape(w, part, style.code, color);
                                        v.rows.push(Line {
                                            start,
                                            end: at,
                                            x: origin,
                                            cells: cells(&l, part, start, None),
                                            width: l.width.into(),
                                        });
                                        lines.push(l);
                                        start = at;
                                        used = 0.
                                    }
                                    used += advance
                                }
                            }
                            base += p.len() + 1
                        }
                        let current = v.row(cursor);
                        let reveal = active && v.last != Some((cursor, anchor));
                        v.last = active.then_some((cursor, anchor));
                        if reveal {
                            let y = current as f32 * LH;
                            v.offset = v.offset.min(y).max(y + LH - height);
                        }
                        v.scroll(0.);
                        if !style.multi
                            && let Some(line) = v.rows.first()
                        {
                            let x = line.caret(cursor) - line.x;
                            let max = (line.width - width + 2.).max(0.);
                            v.pan = if !active {
                                if style.right { max } else { 0. }
                            } else if reveal {
                                v.pan.min(x).max(x - width + 2.).clamp(0., max)
                            } else {
                                v.pan.min(max)
                            };
                        }
                        let top = v.top - v.offset;
                        let pan = v.pan;
                        for (j, (row, l)) in v.rows.iter_mut().zip(lines).enumerate() {
                            let y = top + j as f32 * LH;
                            row.x = origin - pan
                                + if style.right {
                                    (width - row.width).max(0.)
                                } else {
                                    0.
                                };
                            if y + LH < f32::from(b.origin.y) || y > f32::from(b.bottom()) {
                                continue;
                            }
                            let pos = point(px(row.x), px(y));
                            if raw.is_empty() && !hint.is_empty() {
                                let h = shape(w, &hint, false, paint(MUTED));
                                let x = if style.right {
                                    (width - f32::from(h.width)).max(0.)
                                } else {
                                    0.
                                };
                                let _ = h.paint(
                                    point(px(origin + x), px(y)),
                                    px(LH),
                                    TextAlign::Left,
                                    None,
                                    w,
                                    cx,
                                );
                            }
                            let lo = anchor.min(cursor);
                            let hi = anchor.max(cursor);
                            let mut spans: Vec<(f32, f32)> = vec![];
                            if active && hi > lo && row.end >= lo && row.start < hi {
                                for c in &row.cells {
                                    if c.a.min(c.b) >= lo && c.a.max(c.b) <= hi {
                                        if let Some(prev) =
                                            spans.last_mut().filter(|p| (p.1 - c.left).abs() < 0.1)
                                        {
                                            prev.1 = c.right
                                        } else {
                                            spans.push((c.left, c.right))
                                        }
                                    }
                                }
                            }
                            let rect = |a: f32, z: f32| {
                                Bounds::new(
                                    point(px(row.x + a), px(y)),
                                    size(px((z - a).max(0.)), px(LH)),
                                )
                            };
                            for &(a, z) in &spans {
                                w.paint_quad(fill(rect(a, z), rgba(0x58a6ff57)))
                            }
                            let _ = l.paint(pos, px(LH), TextAlign::Left, None, w, cx);
                            if !spans.is_empty() {
                                let white = shape(w, &l.text, style.code, rgb(0xffffff));
                                for (a, z) in spans {
                                    w.with_content_mask(
                                        Some(ContentMask { bounds: rect(a, z) }),
                                        |w| {
                                            let _ = white.paint(
                                                pos,
                                                px(LH),
                                                TextAlign::Left,
                                                None,
                                                w,
                                                cx,
                                            );
                                        },
                                    );
                                }
                            }
                            if active && cursor == anchor && j == current {
                                let x = row.caret(cursor).clamp(origin, origin + width - 1.);
                                w.paint_quad(fill(
                                    Bounds::new(point(px(x), px(y + 2.)), size(px(1.), px(16.))),
                                    paint(HOVER),
                                ))
                            }
                        }
                    },
                )
                .absolute()
                .inset_0(),
            )
    }
}
