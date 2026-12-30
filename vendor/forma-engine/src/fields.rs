//! Shared editing, selection and presentation for single-line fields and form controls.
use crate::Layer;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Debug)]
struct Preedit {
    text: String,
    selection: Option<(usize, usize)>,
}

// The host speaks in Unicode scalar indices. A caret may only stop at an
// extended grapheme boundary, including emoji sequences and combining marks.
fn boundaries(text: &str) -> impl Iterator<Item = usize> + '_ {
    let mut i = 0;
    std::iter::once(0).chain(text.graphemes(true).map(move |g| {
        i += g.chars().count();
        i
    }))
}
fn snap(text: &str, pos: usize) -> usize {
    boundaries(text)
        .find(|b| *b >= pos)
        .unwrap_or_else(|| text.chars().count())
}

use crate::{mix, rect, Canvas, Controls, FontStyle::*, Glyph, Id, Ink, Rect, Role, Spring};

#[derive(Clone, Debug)]
pub struct TextField {
    pub(crate) value: String,
    anchor: usize,
    pub(crate) caret: usize,
    limit: usize,
    preedit: Option<Preedit>,
    ime_x: Option<f32>,
    // Caret boundaries in local logical pixels, updated with each layout.
    pub(crate) stops: Vec<f32>,
}

impl TextField {
    pub fn new(value: &str, limit: usize) -> Self {
        let mut field = Self {
            value: String::new(),
            anchor: 0,
            caret: 0,
            limit,
            preedit: None,
            ime_x: None,
            stops: Vec::new(),
        };
        field.replace(value);
        field
    }
    pub fn value(&self) -> &str {
        &self.value
    }
    pub fn limit(&self) -> usize {
        self.limit
    }
    pub fn selection(&self) -> (usize, usize) {
        (self.anchor.min(self.caret), self.anchor.max(self.caret))
    }
    /// Preserve the fixed end when mirroring a backward selection to a host.
    pub fn anchor_and_caret(&self) -> (usize, usize) {
        (self.anchor, self.caret)
    }
    pub fn select(&mut self, anchor: usize, caret: usize) {
        self.cancel_preedit();
        self.anchor = snap(&self.value, anchor);
        self.caret = snap(&self.value, caret);
    }
    /// Logical x positions by committed scalar boundary after the last layout.
    pub fn caret_stops(&self) -> &[f32] {
        &self.stops
    }
    /// Insertion point relative to the field's left edge after the last layout.
    pub fn caret_x(&self) -> f32 {
        self.ime_x
            .or_else(|| self.stops.get(self.caret).copied())
            .unwrap_or_default()
    }
    /// Temporary IME text. Cursor offsets are UTF-8 bytes within the marked
    /// string, as supplied by winit. The committed value and selection stay put.
    pub fn preedit(&mut self, text: &str, cursor_bytes: Option<(usize, usize)>) {
        if text.is_empty() {
            self.cancel_preedit();
            return;
        }
        let offset = |n: usize| text.get(..n).map(|p| snap(text, p.chars().count()));
        self.preedit = Some(Preedit {
            text: text.to_owned(),
            selection: cursor_bytes.and_then(|(a, b)| Some((offset(a)?, offset(b)?))),
        });
    }
    pub fn commit(&mut self, text: &str) {
        self.replace(text)
    }
    pub fn cancel_preedit(&mut self) {
        self.preedit = None;
        self.ime_x = None;
    }
    pub fn is_composing(&self) -> bool {
        self.preedit.is_some()
    }
    pub fn select_at(&mut self, x: f32, extend: bool) {
        let i = boundaries(&self.value)
            .take_while(|i| *i < self.stops.len())
            .min_by(|a, b| {
                (self.stops[*a] - x)
                    .abs()
                    .total_cmp(&(self.stops[*b] - x).abs())
            })
            .unwrap_or(0);
        self.select(if extend { self.anchor } else { i }, i);
    }
    pub fn jump(&mut self, direction: i32, extend: bool) {
        let (a, b) = self.selection();
        let pos = if !extend && a != b && direction.unsigned_abs() == 1 {
            if direction < 0 {
                a
            } else {
                b
            }
        } else if direction == -1 {
            boundaries(&self.value)
                .take_while(|i| *i < self.caret)
                .last()
                .unwrap_or(0)
        } else {
            self.caret.saturating_add_signed(direction as isize)
        };
        self.select(if extend { self.anchor } else { pos }, pos);
    }
    pub fn delete(&mut self, back: bool) {
        if self.anchor == self.caret {
            self.jump(if back { -1 } else { 1 }, true)
        }
        self.replace("");
    }
    fn byte(&self, n: usize) -> usize {
        self.value
            .char_indices()
            .nth(n)
            .map_or(self.value.len(), |(i, _)| i)
    }
    pub fn selected(&self) -> &str {
        let (a, b) = self.selection();
        &self.value[self.byte(a)..self.byte(b)]
    }
    pub fn replace(&mut self, input: &str) {
        self.cancel_preedit();
        let (a, b) = self.selection();
        let room = self.limit - (self.value.chars().count() - (b - a));
        // Read one scalar past the limit to detect a grapheme that straddles it.
        let clean: String = input
            .chars()
            .filter(|c| !c.is_control() && !matches!(c, '\u{2028}' | '\u{2029}'))
            .take(room.saturating_add(1))
            .collect();
        let mut count = 0;
        let mut bytes = 0;
        for g in clean.graphemes(true) {
            let n = g.chars().count();
            if count + n > room {
                break;
            }
            count += n;
            bytes += g.len();
        }
        self.value
            .replace_range(self.byte(a)..self.byte(b), &clean[..bytes]);
        self.caret = snap(&self.value, a + count);
        self.anchor = self.caret;
    }
}

#[derive(Clone, Copy)]
pub struct Item<'a> {
    pub label: &'a str,
    pub glyph: Glyph,
}
impl<'a> Item<'a> {
    pub const fn new(label: &'a str, glyph: Glyph) -> Self {
        Self { label, glyph }
    }
}

fn tick(p: &mut Canvas, x: f32, y: f32, amount: f32, ink: Ink) {
    let a = (amount / 0.34).min(1.);
    let b = ((amount - 0.34) / 0.66).clamp(0., 1.);
    if a > 0. {
        p.line(&[(x - 5., y), (x - 5. + 3.6 * a, y + 3.6 * a)], 2.3, ink);
    }
    if b > 0. {
        p.line(
            &[(x - 1.4, y + 3.6), (x - 1.4 + 7. * b, y + 3.6 - 7.5 * b)],
            2.3,
            ink,
        );
    }
}

impl Controls {
    fn field_face(&mut self, p: &mut Canvas, id: Id, r: Rect, active: bool) -> f32 {
        let t = self.theme;
        let over = self.hover_amount(id);
        let focus = self
            .animate(id, 2, if active { 1. } else { 0. }, self.feel.glide)
            .clamp(0., 1.);
        let base = if t.dark() { t.well } else { t.face };
        p.surface(
            r,
            t.design.radius(13.),
            mix(mix(base, t.ink, over * 0.027), t.accent, focus * 0.055),
            t,
            Layer::Field,
        );
        let edge = mix(base, t.edge, if t.dark() { 0.23 } else { 0.65 });
        if !t.glass || focus > 0.01 {
            p.ring(
                r.inset(0.75),
                t.design.radius(13.) - 0.75,
                1. + focus * 0.5,
                mix(mix(edge, t.secondary, over * 0.26), t.accent, focus),
            );
        }
        focus
    }
    /// The host supplies text events. All visible glyphs, selection and cursor geometry are shared.
    pub fn text_input(
        &mut self,
        p: &mut Canvas,
        id: Id,
        r: Rect,
        prompt: Item<'_>,
        field: &mut TextField,
        count: bool,
    ) {
        self.register(id, r, prompt.label, Role::Text);
        let t = self.theme;
        let focused = self.focus == Some(id);
        let active = self.field_face(p, id, r, focused);
        let compact = r.h <= 36.;
        let size = if compact {
            t.design.size(14.)
        } else {
            t.design.body()
        };
        let n = field.value.chars().count();
        let lag = self.animate(id, 3, n as f32, Spring::new(700., 38.));
        let pulse = (n as f32 - lag).abs().min(1.) * active;
        let jump = if self.playful() {
            active * (1. - active) * 4.
        } else {
            0.
        };
        self.animated_glyph(
            p,
            id,
            prompt.glyph,
            r.x + if compact { 19. } else { 25. },
            r.cy() - jump * 3. - pulse * 1.5,
            18.,
            mix(t.secondary, t.accent, active),
        );
        let x = r.x + if compact { 36. } else { 48. };
        let end = if count {
            let s = format!("{n}/{}", field.limit);
            let start = r.right() - 16. - p.width(&s, 14., Body);
            p.text(
                &s,
                start,
                r.cy() - pulse * 2.,
                14.,
                Body,
                if n == field.limit {
                    t.accent
                } else {
                    mix(t.secondary, t.accent, pulse)
                },
            );
            start - 12.
        } else {
            r.right() - 16.
        };
        if !focused {
            field.cancel_preedit();
        }
        let (a, b) = field.selection();
        let mut selection = Some(field.anchor_and_caret());
        let mut marked = None;
        let display;
        let text = if let Some(pre) = field.preedit.as_ref() {
            let mut value = field.value.clone();
            value.replace_range(field.byte(a)..field.byte(b), &pre.text);
            selection = pre.selection.map(|(i, j)| (a + i, a + j));
            marked = Some((a, a + pre.text.chars().count()));
            display = value;
            display.as_str()
        } else {
            field.value()
        };
        let empty = text.is_empty();
        let line = p.edit_line(text, size);
        let stops: Vec<f32> = line.stops().collect();
        let cursor = selection.or(marked).unwrap().1;
        let width = (end - x).max(0.);
        let offset = (stops[cursor] - width).max(0.);
        let origin = x - offset;
        let local = |v: f32| origin + v - r.x;
        field.stops.clear();
        // Keep pointer hits in the committed string's coordinate system.
        for i in 0..=n {
            let visible = match marked {
                Some((_, last)) if i >= b => last + i - b,
                Some(_) if i > a => a,
                _ => i,
            };
            field.stops.push(local(stops[visible]));
        }
        field.ime_x = marked.map(|_| local(stops[cursor]));
        let span = |a: f32, b: f32, y: f32, h: f32| {
            let left = (origin + a.min(b)).max(x);
            let right = (origin + a.max(b)).min(end);
            rect(left, y, right - left, h)
        };
        if focused {
            if let Some((a, b)) = selection {
                for (u, v) in line.ranges(a, b) {
                    p.round(
                        span(u, v, r.cy() - 12., 24.),
                        3.,
                        mix(t.well, t.accent, 0.44),
                    );
                }
            }
            if let Some((a, b)) = marked {
                for (u, v) in line.ranges(a, b) {
                    p.round(span(u, v, r.cy() + 11., 1.5), 0.7, t.accent);
                }
            }
        }
        if empty {
            p.text(prompt.label, x, r.cy(), size, Body, t.secondary);
        } else {
            p.draw_run(&line, origin, r.cy(), size, t.ink, x..end);
        }
        if focused && selection.is_some_and(|(a, b)| a == b) {
            let height = size + 3. + pulse * 4.;
            p.round(
                rect(
                    origin + stops[cursor] - 0.8,
                    r.cy() - height * 0.5,
                    1.8,
                    height,
                ),
                0.9,
                t.accent,
            );
        }
    }

    pub fn checkbox(&mut self, p: &mut Canvas, id: Id, r: Rect, label: &str, on: bool) {
        self.register(id, r, label, Role::Checkbox(on));
        let t = self.theme;
        let over = self.hover_amount(id);
        let down = self.stroke(id, self.feel.release);
        let progress = self
            .animate(id, 2, if on { 1. } else { 0. }, Spring::new(600., 36.))
            .clamp(0., 1.);
        let pop = 4. * progress * (1. - progress);
        let size = if self.reduced {
            22.
        } else {
            22. + over * 0.7 - down * 3. + pop * 1.6
        };
        let (x, y) = (r.x + 12., r.cy());
        let box_r = rect(x - size / 2., y - size / 2., size, size);
        let edge = mix(
            mix(t.edge, t.secondary, 0.54 + over * 0.4),
            t.accent,
            progress,
        );
        p.moving_surface(
            box_r,
            t.design.radius(6.),
            mix(mix(t.well, t.ink, over * 0.05), t.accent, progress),
            t,
            Layer::Solid,
            pop > 0. || (down != 0. && down != 1.) || (over != 0. && over != 1.),
        );
        p.ring(box_r.inset(0.8), t.design.radius(6.) - 0.8, 1.6, edge);
        if self.playful() {
            p.glass_catch(box_r, t.design.radius(6.), t, progress);
        }
        let amount = self.animate(id, 3, progress, self.feel.latch);
        // Follow the rising stroke with a small lift, then land flush.
        let lift = if self.playful() && on {
            1.5 * (1. - ((amount - 0.8) / 0.2).abs()).max(0.)
        } else {
            0.
        };
        // Below one pixel of travel the round stroke cap looks like a
        // stray dot, especially as the release spring settles.
        if amount > 0.07 {
            tick(
                p,
                x,
                y - lift,
                amount,
                if t.dark() { t.paper } else { t.face },
            );
        }
        if self.playful() && pop > 0.05 && on {
            for (dx, dy, k) in [(1., -0.55, 3.), (0.54, -1., 2.5), (-0.2, -1., 1.8)] {
                let d = 10. + progress * 11.;
                p.pixel(x + dx * d, y + dy * d, pop * k, t.accent);
            }
        }
        p.text(
            label,
            r.x + 38.,
            y,
            t.design.body(),
            Body,
            mix(t.ink, t.accent, over * 0.2),
        );
    }

    /// Draw triggers in layout order. Draw the floating menu last, above its neighbors.
    pub fn dropdown(
        &mut self,
        p: &mut Canvas,
        id: Id,
        r: Rect,
        label: &str,
        item: Item<'_>,
        open: bool,
    ) {
        self.register(
            id,
            r,
            &format!("{label}, {}", item.label),
            Role::Dropdown(open),
        );
        let t = self.theme;
        let f = self.field_face(p, id, r, open);
        let press = self.stroke(id, self.feel.release);
        let hop = if !self.playful() {
            0.
        } else {
            f * (1. - f) * 14.
        };
        self.animated_glyph(
            p,
            id,
            item.glyph,
            r.x + 25.,
            r.cy() - hop + press * 1.5,
            18.,
            t.accent,
        );
        p.text(item.label, r.x + 48., r.cy(), t.design.body(), Body, t.ink);
        let (x, y) = (r.right() - 24., r.cy());
        let h = (1. - 2. * f) * 2.6;
        p.line(
            &[(x - 5.5, y - h), (x, y + h), (x + 5.5, y - h)],
            1.9,
            mix(t.secondary, t.accent, f),
        );
    }

    pub fn dropdown_menu(
        &mut self,
        p: &mut Canvas,
        first: Id,
        r: Rect,
        items: &[Item<'_>],
        selected: usize,
        open: bool,
    ) {
        let t = self.theme;
        let f = self
            .animate(first, 5, if open { 1. } else { 0. }, Spring::new(975., 52.))
            .clamp(0., 1.);
        if f <= 0.01 {
            return;
        }
        let row_height = 48.;
        let h = items.len() as f32 * row_height + 16.;
        let space_below = p.pixels.height() as f32 / p.scale - r.bottom();
        let above = r.y > h + 8. && space_below < r.y;
        let top = if above { r.y - h - 8. } else { r.bottom() + 8. };
        let face = rect(r.x, top, r.w, h);
        let base = if t.dark() {
            mix(t.well, t.face, 0.26)
        } else {
            t.face
        };
        let panel = face.shift(0., if above { 1. } else { -1. } * (1. - f) * 9.);
        // Blend just the popup bounds during the short reveal and dismissal.
        let underlay = if f < 0.999 {
            let left = ((panel.x - 1.) * p.scale).floor().max(0.) as i32;
            let y = ((panel.y - 1.) * p.scale).floor().max(0.) as i32;
            tiny_skia::IntRect::from_ltrb(
                left,
                y,
                ((panel.right() + 1.) * p.scale).ceil() as i32,
                ((panel.bottom() + 7.) * p.scale).ceil() as i32,
            )
            .and_then(|bounds| p.pixels.clone_rect(bounds))
            .map(|image| (left, y, image))
        } else {
            None
        };
        if !t.glass {
            p.round(
                panel.shift(0., 4.),
                15.,
                mix(t.paper, 0, if t.dark() { 0.5 } else { 0.08 }),
            );
        }
        p.surface(panel, 15., base, t, Layer::Popup);
        if !t.glass {
            p.ring(panel.inset(0.5), 14.5, 1., mix(base, t.secondary, 0.22));
        }
        for (i, item) in items.iter().enumerate() {
            let id = first + i as u32;
            let row = rect(
                face.x + 8.,
                face.y + 8. + row_height * i as f32,
                face.w - 16.,
                row_height,
            );
            if open {
                self.register(id, row, item.label, Role::Choice(i == selected));
            }
            let k = (f * (1. + i as f32 * 0.23) - i as f32 * 0.23).clamp(0., 1.);
            let settle = if self.reduced { 0. } else { 4. * k * (1. - k) };
            let row = row.shift(0., panel.y - top + 5. * (1. - k));
            let hover = self.hover_amount(id);
            let bg = mix(
                base,
                t.ink,
                k * (hover * 0.065 + if selected == i { 0.055 } else { 0. }),
            );
            if !t.glass || hover > 0.1 || selected == i {
                p.surface(row, 9., bg, t, Layer::Button);
            }
            self.animated_glyph(
                p,
                id,
                item.glyph,
                row.x + 19. + 2. * settle,
                row.cy() - 3. * settle,
                18.,
                mix(bg, t.accent, k),
            );
            p.text(
                item.label,
                row.x + 42.,
                row.cy(),
                t.design.label(),
                Body,
                mix(bg, t.ink, k),
            );
            if selected == i {
                tick(
                    p,
                    row.right() - 19.,
                    row.cy(),
                    ((k - 0.25) / 0.75).max(0.),
                    t.accent,
                );
            }
        }
        if let Some((x, y, image)) = underlay {
            let paint = tiny_skia::PixmapPaint {
                opacity: 1. - f,
                ..Default::default()
            };
            p.pixels.draw_pixmap(
                x,
                y,
                image.as_ref(),
                &paint,
                tiny_skia::Transform::identity(),
                None,
            );
        }
    }
}

impl Controls {
    /// A labelled action or an icon-only toggle with a stable accessible name.
    pub fn action_button(
        &mut self,
        p: &mut Canvas,
        id: Id,
        r: Rect,
        item: Item<'_>,
        primary: bool,
        selected: Option<bool>,
    ) {
        let t = self.theme;
        let face = self.keycap(p, id, r, item.label, primary, self.feel.release);
        let text = selected.is_none();
        if let Some(on) = selected {
            self.hits.last_mut().unwrap().role = Role::Choice(on);
        }
        let v = self
            .animate(
                id,
                2,
                if selected == Some(true) { 1. } else { 0. },
                Spring::new(560., 33.),
            )
            .clamp(0., 1.);
        let pop = if self.playful() {
            v * (1. - v) * 4.
        } else {
            0.
        };
        let color = if primary {
            t.paper
        } else {
            mix(t.ink, t.accent, v)
        };
        let size = t.design.size(if r.h <= 36. {
            13.
        } else if r.w < 125. {
            15.
        } else {
            16.
        });
        let icon = 18.;
        let x = if text {
            face.cx() - (p.width(item.label, size, Label) + 10.) / 2.
        } else {
            face.cx()
        };
        let y = face.cy();
        self.animated_glyph(p, id, item.glyph, x, y - pop * 3., icon, color);
        if text {
            p.text(item.label, x + icon * 0.5 + 10., y, size, Label, color);
        }
        if selected == Some(true) && pop > 0. {
            for i in 0..6 {
                let a = i as f32 * std::f32::consts::TAU / 6. + 0.2;
                let d = 10. + 21. * v;
                p.pixel(x + d * a.cos(), y + d * a.sin(), 3.4 * pop, t.accent);
            }
        }
    }
}
