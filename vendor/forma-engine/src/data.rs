//! Compact data views and composable toolbars.
use crate::Layer;
use crate::{
    mix, rect, Canvas, ChoiceStyle::*, Controls, FontStyle::*, Id, Item, Rect, Role, Theme,
};
impl Controls {
    /// Returns button actions at first + column. Rows are in caller-supplied order.
    pub fn table(
        &mut self,
        p: &mut Canvas,
        first: Id,
        r: Rect,
        headers: &[&str],
        rows: &[&[&str]],
        sort: (usize, bool),
    ) {
        if headers.is_empty() {
            return;
        }
        let dy = r.h / (rows.len() + 1) as f32;
        for (i, &header) in headers.iter().enumerate() {
            let b = rect(r.x, r.y, r.w, dy).column(i, headers.len(), 8.);
            let id = first + i as Id;
            self.register(id, b, header, Role::Button);
            let t = self.theme;
            let c = if i == sort.0 {
                t.accent
            } else {
                mix(t.secondary, t.ink, self.hover_amount(id))
            };
            let end = p.text(header, b.x, b.cy(), 14., Label, c);
            if i == sort.0 {
                let direction = if sort.1 { "descending" } else { "ascending" };
                self.describe(id, format!("Sorted {direction}"));
                p.glyph(
                    if sort.1 {
                        crate::Glyph::Down
                    } else {
                        crate::Glyph::Up
                    },
                    end + 12.,
                    b.cy(),
                    16.,
                    c,
                );
            }
            for (j, row) in rows.iter().enumerate() {
                if let Some(cell) = row.get(i) {
                    let size = 15_f32.min(15. * b.w / p.width(cell, 15., Body).max(1.));
                    p.text(cell, b.x, b.cy() + (j + 1) as f32 * dy, size, Body, t.ink);
                }
            }
        }
    }

    pub fn toolbar(&mut self, p: &mut Canvas, first: Id, r: Rect, items: &[Item], selected: u64) {
        for (i, &item) in items.iter().take(64).enumerate() {
            self.action_button(
                p,
                first + i as Id,
                r.column(i, items.len(), 6.),
                item,
                false,
                Some(selected & (1 << i) != 0),
            );
        }
    }
    pub fn weekdays(
        &mut self,
        p: &mut Canvas,
        first: Id,
        r: Rect,
        first_day: usize,
        selected: usize,
    ) {
        for (i, label) in ["M", "T", "W", "T", "F", "S", "S"].iter().enumerate() {
            let b = r.column(i, 7, 3.);
            let number = (first_day + i).to_string();
            p.center(
                label,
                rect(b.x, r.y, b.w, 18.),
                13.,
                Label,
                self.theme.secondary,
            );
            self.choice(
                p,
                first + i as Id,
                rect(b.x, b.y + 25., b.w, b.h - 25.),
                &number,
                i == selected,
                Page,
            );
        }
    }
    pub fn reorder_list(&mut self, p: &mut Canvas, first: Id, r: Rect, items: &[String]) {
        let t = self.theme;
        let h = r.h / items.len().max(1) as f32;
        for (i, s) in items.iter().enumerate() {
            let b = rect(r.x, r.y + i as f32 * h, r.w, h);
            let id = first + i as Id;
            let last = i + 1 == items.len();
            self.register(
                id,
                b,
                &format!("Move {s} {}", if last { "to top" } else { "down" }),
                Role::Button,
            );
            let f = self.hover_amount(id);
            let d = self.stroke(id, self.feel.release);
            p.surface(
                b.inset(1.),
                9.,
                mix(t.well, t.accent, 0.07 * f),
                t,
                Layer::Button,
            );
            p.text(s, b.x + 13., b.cy() + 2. * d, 15., Label, t.ink);
            let (x, y) = (b.right() - 21., b.cy());
            let c = mix(t.secondary, t.accent, f);
            if last {
                p.glyph(crate::Glyph::ArrowUp, x, y + 2., 16., c);
                p.round(rect(x - 8., y - 10., 16., 2.), 1., c);
            } else {
                p.glyph(crate::Glyph::Down, x, y, 16., c);
            }
        }
    }
}
impl Canvas<'_> {
    pub fn timeline(&mut self, r: Rect, items: &[&str], current: usize, t: Theme) {
        let dy = r.h / items.len().max(1) as f32;
        for (i, s) in items.iter().enumerate() {
            let cy = r.y + dy * (i as f32 + 0.5);
            let x = r.x + 8.;
            let c = if i <= current { t.accent } else { t.rail };
            if i > 0 {
                self.line(&[(x, cy - dy + 7.), (x, cy - 7.)], 1.7, c)
            }
            if i < current {
                self.glyph(crate::Glyph::Done, x, cy, 16., c)
            } else {
                self.dot(x, cy, if i == current { 5.5 } else { 3.5 }, c);
            }
            self.text(
                s,
                x + 16.,
                cy,
                15.,
                Body,
                if i <= current { t.ink } else { t.secondary },
            );
        }
    }
    pub fn waveform(&mut self, r: Rect, samples: &[f32], progress: f32, t: Theme) {
        let pitch = r.w / samples.len().max(1) as f32;
        let bars = samples.iter().enumerate().map(|(i, &s)| {
            let h = (r.h * s.abs().min(1.)).max(2.);
            let color = if (i as f32) < progress * samples.len() as f32 {
                t.accent
            } else {
                mix(t.rail, t.secondary, 0.55)
            };
            (
                rect(r.x + pitch * i as f32, r.cy() - h / 2., pitch * 0.62, h),
                color,
            )
        });
        self.round_bars(pitch * 0.3, bars);
    }
    pub fn status_row(&mut self, r: Rect, label: &str, detail: &str, t: Theme) {
        self.surface(r, 11., t.well, t, Layer::Field);
        let x = r.right() - 15. - self.width(detail, 14., Label);
        self.text(detail, x, r.cy(), 14., Label, t.accent);
        let size = 16_f32.min(16. * (x - r.x - 26.) / self.width(label, 16., Body).max(1.));
        self.text(label, r.x + 13., r.cy(), size, Body, t.ink);
    }
}
