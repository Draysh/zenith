//! Composable choices, navigation, and compact form controls.
//! Group controls reserve consecutive IDs, one per option.
use crate::{
    mix, rect, Canvas, Controls, FontStyle::*, Glyph, Id, Ink, Layer, Rect, Role, TextField,
};

// A short ballistic arc. The exact zero outside its interval keeps the
// settled frame pixel-identical, including on fractional-scale screens.
fn hop(age: f32, delay: f32, duration: f32) -> f32 {
    let v = ((age - delay) / duration).clamp(0., 1.);
    4. * v * (1. - v)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ChoiceStyle {
    Chip,
    Radio,
    Card,
    Row,
    Tab,
    Page,
}
impl Controls {
    pub fn choice(
        &mut self,
        p: &mut Canvas,
        id: Id,
        r: Rect,
        label: &str,
        on: bool,
        style: ChoiceStyle,
    ) {
        use ChoiceStyle::*;
        self.register(id, r, label, Role::Choice(on));
        let t = self.theme;
        let f = self
            .animate(id, 2, on as u8 as f32, self.feel.latch)
            .clamp(0., 1.);
        let h = self.hover_amount(id);
        let down = self.stroke(id, self.feel.release);
        let age = if matches!(style, Row | Tab) {
            1.
        } else {
            self.change_age(id, on as u8 as f32)
        };
        let down = if self.reduced { 0. } else { down };
        let a = r.inset(down * 1.6);
        let accent = mix(t.secondary, t.accent, f);
        let liquid = t.glass && t.liquid;
        let fill = mix(
            t.well,
            t.accent,
            0.07 * h + (if liquid { 0.305 } else { 0.12 }) * f,
        );
        let size = 16_f32.min(16. * (r.w - 10.) / p.width(label, 16., Label).max(1.));
        match style {
            Chip | Page => {
                let radius = if style == Page { 10. } else { r.h * 0.5 };
                p.surface(a, radius, fill, t, Layer::Button);
                if f > 0.01 && !liquid {
                    p.ring(a.inset(0.6), radius, 1.2, mix(fill, t.accent, f * 0.6))
                }
                if on && liquid {
                    // A fixed outline also distinguishes selected chips in grayscale.
                    p.ring(
                        a.inset(1.),
                        radius - 1.,
                        1.5,
                        mix(t.secondary, t.accent, 0.55),
                    );
                }
                let bounce = hop(age, 0.03, 0.21) - 0.24 * hop(age, 0.24, 0.12);
                let lift = if on {
                    self.finish.pick(3.2, 2.4, 1.)
                } else {
                    -1.
                };
                p.center(
                    label,
                    a.shift(0., -lift * bounce),
                    size,
                    Label,
                    mix(t.ink, t.accent, f),
                );
                // Two reflected motes skim the ends of the capsule on selection.
                // Omit them in narrow chips so the label always has clear space.
                if style == Chip && on && age < 0.4 && a.w - p.width(label, size, Label) > 40. {
                    for side in [-1., 1.] {
                        let delay = if side < 0. { 0.01 } else { 0.06 };
                        let phase = ((age - delay) / 0.31).clamp(0., 1.);
                        let strength = hop(age, delay, 0.31);
                        let x = a.cx() + side * (a.w / 2. - 9. - 6. * strength);
                        let y = a.cy() + a.h * (0.25 - 0.48 * phase);
                        p.pixel(x, y, 3.8 * strength, mix(t.accent, t.ink, 0.65 * strength));
                    }
                }
            }
            Row | Tab => {
                if style == Row {
                    p.round(a, 11., mix(t.paper, t.well, (h * 0.65 + f).min(1.)));
                    p.text(
                        label,
                        a.x + 13.,
                        a.cy(),
                        size,
                        Label,
                        mix(mix(t.secondary, t.ink, h), t.accent, f),
                    );
                    if on {
                        p.glyph(Glyph::Done, a.right() - 20., a.cy(), 16., t.accent)
                    }
                } else {
                    p.center(
                        label,
                        a.shift(0., -2. - f),
                        size,
                        Label,
                        mix(t.secondary, t.ink, h * 0.6 + f),
                    );
                    let w = (r.w - 12.) * f;
                    p.round(rect(r.cx() - w / 2., r.bottom() - 3., w, 3.), 1.5, t.accent)
                }
            }
            Card | Radio => {
                let x = a.x + if style == Card { 21. } else { 11. };
                if style == Card {
                    p.surface(a, 13., fill, t, Layer::Button);
                    if !t.glass || (f > 0.05 && !liquid) {
                        p.ring(a.inset(0.7), 13., 1.4, mix(t.edge, t.accent, f));
                    }
                }
                let radius = 9. + h - down;
                p.ring(
                    rect(x - radius, a.cy() - radius, 2. * radius, 2. * radius),
                    radius,
                    1.7,
                    accent,
                );
                let flick = if on {
                    hop(age, 0.055, 0.17) - 0.42 * hop(age, 0.225, 0.135)
                } else {
                    0.
                };
                p.dot(x, a.cy(), (5.5 + 1.5 * flick) * f, t.accent);
                if on && a.h >= 36. && style == Card && (0.06..0.36).contains(&age) {
                    let phase = (age - 0.06) / 0.3;
                    let radius = 9. + (2. - phase) * phase * 7.;
                    p.ring(
                        rect(x - radius, a.cy() - radius, 2. * radius, 2. * radius),
                        radius,
                        1.65 * (1. - phase),
                        mix(t.accent, fill, phase),
                    );
                }
                let width = a.right() - x - 26.;
                p.text(
                    label,
                    x + 19.,
                    a.cy(),
                    16_f32.min(16. * width / p.width(label, 16., Body).max(1.)),
                    Body,
                    t.ink,
                );
            }
        }
    }

    pub fn choices(
        &mut self,
        p: &mut Canvas,
        first: Id,
        r: Rect,
        labels: &[&str],
        selected: usize,
        style: ChoiceStyle,
    ) {
        for (i, label) in labels.iter().enumerate() {
            self.choice(
                p,
                first + i as Id,
                r.column(i, labels.len(), 8.),
                label,
                selected == i,
                style,
            )
        }
    }

    /// The five rating buttons preview the hovered value without committing it.
    pub fn rating(&mut self, p: &mut Canvas, first: Id, r: Rect, value: usize) {
        let t = self.theme;
        let value = value.min(5);
        let age = self.change_age(first, value as f32);
        let preview = self
            .hover
            .filter(|i| (first..first + 5).contains(i))
            .map(|i| (i - first + 1) as usize);
        for i in 0..5 {
            let id = first + i as Id;
            let a = r.column(i, 5, 0.);
            self.register(
                id,
                a,
                &format!("{} out of 5", i + 1),
                Role::Choice(i + 1 == value),
            );
            self.describe(id, format!("Rating {value} of 5"));
            let h = self.hover_amount(id);
            let d = self.stroke(id, self.feel.release);
            let on = i < preview.unwrap_or(value);
            let f = self.animate(
                id,
                2,
                on as u8 as f32,
                crate::Spring::new(700. - i as f32 * 68., 32.),
            );
            // The chosen star takes the first bow. The ripple travels back
            // through the lit stars even when hover already filled them all.
            let distance = value.saturating_sub(i + 1) as f32;
            let delay = distance * 0.045;
            let ripple = if i < value && on {
                (1. - 0.13 * distance) * hop(age, delay, 0.23)
            } else {
                0.
            };
            let lift = if self.reduced {
                0.
            } else {
                4. * h + (8. * (f * (1. - f)).abs()).max(ripple * self.finish.pick(8., 6., 4.))
                    - 2. * d
            };
            let y = a.cy() - lift;
            let c = mix(mix(t.rail, t.accent, f), t.ink, 0.40 * ripple);
            p.glyph(Glyph::Star, a.cx(), y, 27., c);
            if i + 1 == value && on && age < 0.38 && a.w >= 39. {
                for side in [-1., 1.] {
                    let v = hop(age, if side > 0. { 0.03 } else { 0.09 }, 0.28);
                    p.spark(
                        a.cx() + side * (11. + 4. * v),
                        y - 6. - 8. * v,
                        3.1 * v,
                        t.accent,
                    )
                }
            }
        }
    }
    pub fn swatches(
        &mut self,
        p: &mut Canvas,
        first: Id,
        r: Rect,
        colors: &[(&str, Ink)],
        selected: usize,
    ) {
        for (i, &(name, ink)) in colors.iter().enumerate() {
            let id = first + i as Id;
            let a = r.column(i, colors.len(), 0.);
            self.register(id, a, name, Role::Choice(i == selected));
            let h = self.hover_amount(id);
            let d = self.stroke(id, self.feel.release);
            let f = self.animate(id, 2, (i == selected) as u8 as f32, self.feel.glide);
            let s = a.w.min(a.h).min(44.) * 0.39;
            p.dot(a.cx(), a.cy(), s - 2. * f + 1.4 * h - d * 2., ink);
            if f > 0.01 {
                let b = s + 1.5;
                p.ring(
                    rect(a.cx() - b, a.cy() - b, 2. * b, 2. * b),
                    b,
                    1.7,
                    mix(self.theme.paper, self.theme.ink, f),
                )
            }
        }
    }

    pub fn aspect_ratios(
        &mut self,
        p: &mut Canvas,
        first: Id,
        r: Rect,
        ratios: &[(u8, u8)],
        selected: usize,
    ) {
        for (i, &(x, y)) in ratios.iter().enumerate() {
            let (id, t) = (first + i as Id, self.theme);
            let a = r.column(i, ratios.len(), 8.);
            let label = format!("{x}:{y}");
            self.register(id, a, &label, Role::Choice(i == selected));
            let f = self.animate(id, 2, (i == selected) as u8 as f32, self.feel.glide);
            let h = self.hover_amount(id);
            let d = self.stroke(id, self.feel.release);
            let c = mix(t.secondary, t.accent, f);
            p.surface(
                a.inset(d * 1.8),
                13.,
                mix(
                    t.well,
                    t.accent,
                    f * (if t.glass && t.liquid { 0.30 } else { 0.14 }) + h * 0.055,
                ),
                t,
                Layer::Button,
            );
            // A linked lens/focus motion. The long side settles a few frames
            // before the short one. The final aperture is the exact ratio.
            let age = self.change_age(id, (i == selected) as u8 as f32);
            let unit = (a.w.min(51.) - 18. + 2. * h - d * 3.) / x.max(y).max(1) as f32;
            let open = |delay| {
                if i == selected {
                    1. + 0.13 * hop(age, delay, 0.22) - 0.04 * hop(age, delay + 0.22, 0.14)
                } else {
                    1.
                }
            };
            let (w, h) = (
                x as f32 * unit * open(if x >= y { 0. } else { 0.047 }),
                y as f32 * unit * open(if y >= x { 0. } else { 0.047 }),
            );
            p.ring(
                rect(a.cx() - w / 2., a.cy() - 10. - h / 2., w, h),
                3.,
                1.8,
                c,
            );
            p.center(&label, a.shift(0., a.h / 2. - 17.), 14., Label, c);
        }
    }

    /// File selection and closing are independent actions, at id and id+1.
    pub fn document_tab(&mut self, p: &mut Canvas, id: Id, r: Rect, name: &str, selected: bool) {
        let t = self.theme;
        let close = rect(r.right() - 36., r.y, 36., r.h);
        let tab = rect(r.x, r.y, r.w - 36., r.h);
        self.register(id, tab, name, Role::Choice(selected));
        let f = self
            .animate(id, 2, selected as u8 as f32, self.feel.glide)
            .clamp(0., 1.);
        let h = self.hover_amount(id);
        p.surface(
            r,
            12.,
            mix(t.well, t.accent, 0.17 * f + 0.06 * h),
            t,
            Layer::Button,
        );
        let size = 15_f32.min(15. * (tab.w - 8.).max(1.) / p.width(name, 15., Label).max(1.));
        p.center(
            name,
            tab.shift(3., 0.),
            size,
            Label,
            mix(t.ink, t.accent, f),
        );
        if f > 0.01 {
            p.round(
                rect(tab.cx() + 3. - 10. * f, tab.bottom() - 6., 20. * f, 2.),
                1.,
                t.accent,
            )
        }
        self.register(id + 1, close, &format!("Close {name}"), Role::Button);
        let over = self.hover_amount(id + 1);
        let press = self.stroke(id + 1, self.feel.release);
        self.animated_glyph(
            p,
            id + 1,
            Glyph::Close,
            close.cx(),
            close.cy() + press * 2.,
            16.,
            mix(t.secondary, t.ink, over),
        );
    }

    /// Directional browsing at first and first+1, with a persistent position.
    pub fn pager(&mut self, p: &mut Canvas, first: Id, r: Rect, label: &str, display: &str) {
        let t = self.theme;
        p.center(display, r, 17., Label, t.ink);
        for (i, (verb, g)) in [("Previous", Glyph::Left), ("Next", Glyph::Right)]
            .into_iter()
            .enumerate()
        {
            let a = rect(if i == 0 { r.x } else { r.right() - r.h }, r.y, r.h, r.h);
            let id = first + i as Id;
            self.icon_button(p, id, a, crate::Item::new(&format!("{verb} {label}"), g));
            self.describe(id, display);
        }
    }

    pub fn stepper(&mut self, p: &mut Canvas, first: Id, r: Rect, label: &str, display: &str) {
        let t = self.theme;
        p.surface(r, 13., t.well, t, Layer::Field);
        p.center(display, r, 18., Label, t.ink);
        for (i, word) in ["Decrease", "Increase"].iter().enumerate() {
            let a = rect(if i == 0 { r.x } else { r.right() - r.h }, r.y, r.h, r.h);
            let id = first + i as Id;
            let b = self.keycap(
                p,
                id,
                a.inset(4.),
                &format!("{word} {label}"),
                false,
                self.feel.release,
            );
            let (x, y) = (b.cx(), b.cy());
            p.line(&[(x - 6., y), (x + 6., y)], 2., t.ink);
            if i == 1 {
                p.line(&[(x, y - 6.), (x, y + 6.)], 2., t.ink)
            }
        }
    }

    /// One edit buffer and one tab stop across every cell.
    pub fn code_input(
        &mut self,
        p: &mut Canvas,
        id: Id,
        r: Rect,
        label: &str,
        field: &mut TextField,
    ) {
        self.register(id, r, label, Role::Text);
        let n = field.limit().min(64);
        let t = self.theme;
        let (a, b) = field.selection();
        let active = self.focus == Some(id);
        field.stops.clear();
        let mut chars = field.value.chars();
        for i in 0..n {
            let cell = r.column(i, n, 6.);
            field.stops.push(cell.x - r.x);
            let f = self.animate(
                id,
                10 + i as u8,
                (active && i == field.caret.min(n - 1)) as u8 as f32,
                self.feel.latch,
            );
            p.surface(
                cell,
                10.,
                mix(
                    t.well,
                    t.accent,
                    if active && (a..b).contains(&i) {
                        0.22
                    } else {
                        0.
                    },
                ),
                t,
                Layer::Field,
            );
            if !t.glass || f > 0.05 {
                p.ring(cell.inset(1.2), 9., 1.6 + f * 0.8, mix(t.well, t.accent, f));
            }
            if let Some(ch) = chars.next() {
                p.center(&ch.to_string(), cell, 22., Label, t.ink)
            } else if f > 0.5 {
                p.round(rect(cell.cx() - 1., cell.cy() - 10., 2., 20.), 1., t.accent)
            }
        }
        field.stops.push(r.w);
    }
    pub fn disclosure(&mut self, p: &mut Canvas, id: Id, r: Rect, label: &str, open: bool) {
        self.register(id, r, label, Role::Dropdown(open));
        let t = self.theme;
        let f = self.animate(id, 2, open as u8 as f32, self.feel.glide);
        let h = self.hover_amount(id);
        let d = self.stroke(id, self.feel.release);
        p.surface(
            r.inset(d),
            12.,
            mix(t.well, t.accent, h * 0.065),
            t,
            Layer::Button,
        );
        p.text(label, r.x + 16., r.cy(), 16., Label, t.ink);
        let (x, y) = (r.right() - 23., r.cy());
        let dy = 2.5 * (1. - 2. * f);
        p.line(
            &[(x - 5., y - dy), (x, y + dy), (x + 5., y - dy)],
            1.9,
            t.secondary,
        );
    }
}
impl Rect {
    pub fn column(self, index: usize, count: usize, gap: f32) -> Self {
        let w = (self.w + gap) / count.max(1) as f32;
        rect(self.x + index as f32 * w, self.y, w - gap, self.h)
    }
}
impl Controls {
    /// Modal body with dismiss and primary actions. Hosts restrict focus to the modal.
    pub fn dialog(
        &mut self,
        p: &mut Canvas,
        first: Id,
        r: Rect,
        title: &str,
        detail: &str,
        confirm: &str,
    ) {
        let t = self.theme;
        p.surface(r, 20., t.well, t, Layer::Popup);
        if !t.glass {
            p.ring(r.inset(0.6), 20., 1., t.edge);
        }
        p.text(title, r.x + 20., r.y + 38., 21., Display, t.ink);
        let size = 16_f32.min(16. * (r.w - 40.) / p.width(detail, 16., Body).max(1.));
        p.text(detail, r.x + 20., r.y + 76., size, Body, t.secondary);
        let a = rect(r.x + 16., r.bottom() - 62., r.w - 32., 46.);
        let b = self.keycap(
            p,
            first,
            a.column(0, 2, 8.),
            "Cancel",
            false,
            self.feel.release,
        );
        p.center("Cancel", b, 16., Label, t.ink);
        let face = self.keycap(
            p,
            first + 1,
            a.column(1, 2, 8.),
            confirm,
            true,
            self.feel.release,
        );
        let size = t
            .design
            .label()
            .min(16. * (face.w - 12.) / p.width(confirm, 16., Label).max(1.));
        p.center(confirm, face, size, Label, t.paper);
        self.describe(first, format!("{title} {detail}"));
    }
}

/// Month geometry is supplied by the owning date model. Weeks start on Monday.
pub struct Month<'a> {
    pub label: &'a str,
    pub first_weekday: usize,
    pub days: usize,
}
impl Controls {
    pub fn calendar(
        &mut self,
        p: &mut Canvas,
        first: Id,
        r: Rect,
        month: Month,
        selection: (usize, usize),
    ) {
        let t = self.theme;
        let offset = month.first_weekday % 7;
        let count = month.days.min(31);
        let rows = (offset + count).div_ceil(7).max(1);
        let dy = (r.h - 55.) / rows as f32;
        p.text(month.label, r.x, r.y + 10., 16., Label, t.secondary);
        for (i, s) in ["M", "T", "W", "T", "F", "S", "S"].iter().enumerate() {
            p.center(
                s,
                rect(r.x, r.y + 26., r.w, 24.).column(i, 7, 0.),
                13.,
                Label,
                t.secondary,
            );
        }
        for i in 0..count {
            let col = (offset + i) % 7;
            let row = (offset + i) / 7;
            let b = rect(r.x, r.y + 55. + dy * row as f32, r.w, dy).column(col, 7, 0.);
            let id = first + i as Id;
            let day = i + 1;
            let on = day == selection.0 || day == selection.1;
            let range = (selection.0..=selection.1).contains(&day);
            self.register(
                id,
                b,
                &format!("{day} {}", month.label),
                Role::Choice(on || range),
            );
            if selection.0 != selection.1 && on {
                self.describe(
                    id,
                    if day == selection.0 {
                        "Range start"
                    } else {
                        "Range end"
                    },
                );
            }
            let h = self.hover_amount(id);
            let f = self.animate(id, 2, on as u8 as f32, self.feel.glide);
            if range && selection.0 != selection.1 {
                let x = if day == selection.0 { b.cx() } else { b.x };
                let right = if day == selection.1 {
                    b.cx()
                } else {
                    b.right()
                };
                p.round(
                    rect(x, b.y + 1., right - x, dy - 2.),
                    0.,
                    mix(t.paper, t.accent, 0.16),
                )
            }
            if h + f > 0.01 {
                p.dot(
                    b.cx(),
                    b.cy(),
                    (b.w.min(dy) * 0.47) * (0.8 + 0.2 * f),
                    mix(mix(t.paper, t.well, h), t.accent, f),
                )
            }
            p.center(&day.to_string(), b, 14., Label, mix(t.ink, t.paper, f))
        }
    }

    pub fn checklist(&mut self, p: &mut Canvas, first: Id, r: Rect, labels: &[&str], checked: u64) {
        if labels.is_empty() {
            return;
        }
        let h = r.h / labels.len() as f32;
        for (i, &label) in labels.iter().take(64).enumerate() {
            self.checkbox(
                p,
                first + i as Id,
                rect(r.x, r.y + h * i as f32, r.w, h),
                label,
                checked & (1 << i) != 0,
            );
        }
    }
    pub fn steps(&mut self, p: &mut Canvas, first: Id, r: Rect, labels: &[&str], active: usize) {
        let t = self.theme;
        for (i, label) in labels.iter().enumerate() {
            let b = r.column(i, labels.len(), 0.);
            let id = first + i as Id;
            self.register(id, b, label, Role::Choice(i == active));
            self.describe(
                id,
                format!(
                    "Step {} of {}. Current step {}",
                    i + 1,
                    labels.len(),
                    active + 1
                ),
            );
            let f = self.animate(id, 2, (i <= active) as u8 as f32, self.feel.glide);
            let c = mix(t.secondary, t.accent, f);
            if i > 0 {
                p.line(
                    &[(b.cx() - b.w + 16., r.y + 17.), (b.cx() - 16., r.y + 17.)],
                    2.,
                    c,
                )
            }
            p.dot(b.cx(), r.y + 17., 13. + self.hover_amount(id), c);
            let top = rect(b.x, r.y, b.w, 34.);
            if i < active {
                p.glyph(Glyph::Done, top.cx(), top.cy(), 15., t.paper)
            } else {
                p.center(&(i + 1).to_string(), top, 14., Label, t.paper)
            }
            p.center(
                label,
                top.shift(0., 36.),
                14.,
                Body,
                mix(t.secondary, t.ink, 0.3 + 0.7 * f),
            );
        }
    }
}

/// Gregorian month with Monday-based coordinates, without a platform clock.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct YearMonth(i32);
impl YearMonth {
    pub fn new(year: i32, month: u8) -> Option<Self> {
        if !(1..=9999).contains(&year) || !(1..=12).contains(&month) {
            return None;
        }
        Some(Self((year - 1) * 12 + i32::from(month) - 1))
    }
    pub fn offset(self, months: i32) -> Self {
        Self(self.0.saturating_add(months).clamp(0, 9999 * 12 - 1))
    }
    pub fn year(self) -> i32 {
        self.0 / 12 + 1
    }
    pub fn number(self) -> usize {
        (self.0 % 12 + 1) as usize
    }
    pub fn days(self) -> usize {
        let y = self.year();
        match self.number() {
            4 | 6 | 9 | 11 => 30,
            2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
            2 => 28,
            _ => 31,
        }
    }
    pub fn first_weekday(self) -> usize {
        // January 1 of year 1 was a Monday in the proleptic Gregorian calendar.
        let y = (self.year() - 1) as usize;
        let mut days = y * 365 + y / 4 - y / 100 + y / 400;
        for i in 1..self.number() {
            days += self.offset(-(i as i32)).days()
        }
        days % 7
    }
    pub fn label(self) -> String {
        let name = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ][self.number() - 1];
        format!("{name} {}", self.year())
    }
}
