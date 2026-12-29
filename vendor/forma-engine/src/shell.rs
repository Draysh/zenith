//! Compact application chrome. Hosts can overlay their own localized labels,
//! cover images and counters without giving up the same selection response.
use crate::{mix, rect, Canvas, Controls, FontStyle, Glyph, Id, Item, Layer, Rect, Role, Spring};

/// Use the shared gear in navigation and settings.
pub const SETTINGS_ICON: Glyph = Glyph::Settings;

/// State is explicit. Never infer recording from a timer or activity animation.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    Idle,
    Waiting,
    Active,
    Warning,
}

impl Controls {
    /// For native text and wrapping. The first 44 px are reserved for the icon.
    pub fn navigation_face(
        &mut self,
        p: &mut Canvas,
        id: Id,
        r: Rect,
        glyph: Option<Glyph>,
        selected: bool,
    ) {
        let t = self.theme;
        let h = self.hover_amount(id);
        let k = self.stroke(id, self.feel.release);
        let a = self
            .animate(
                id,
                6,
                if selected { 1. } else { 0. },
                Spring::new(390., 31.),
            )
            .clamp(0., 1.);
        let age = self.change_age(id, if selected { 1. } else { 0. });
        let hop = if selected && age < 0.32 {
            (age * std::f32::consts::PI / 0.32).sin().powi(2)
        } else {
            0.
        };
        let b = r.inset(1. + k * 1.1).shift(0., k * 0.65);
        let radius = t.design.radius(12.);
        if h > 0.01 || a > 0.01 {
            let bg = mix(mix(t.paper, t.ink, h * 0.065), t.accent, a * 0.125);
            p.round(b, radius, bg);
            if a > 0.01 {
                p.ring(b.inset(0.5), radius, 1., mix(bg, t.accent, 0.17 * a));
            }
        }
        if let Some(icon) = glyph {
            let c = mix(mix(t.secondary, t.ink, h), t.accent, a);
            self.animated_glyph(p, id, icon, r.x + 23., b.cy() + k - 3. * hop, 18., c);
            if hop > 0.3 {
                p.pixel(r.x + 34., b.cy() - 5. - 6. * hop, hop * 2., c);
                p.pixel(r.x + 13., b.cy() + 5. + 3. * hop, hop * 1.6, c);
            }
        }
    }

    /// One keyboard-accessible destination. Supply enough width for the
    /// translated label and an optional trailing count.
    pub fn navigation_row(
        &mut self,
        p: &mut Canvas,
        id: Id,
        r: Rect,
        item: Item,
        selected: bool,
        count: Option<usize>,
    ) {
        self.register(id, r, item.label, Role::Choice(selected));
        self.navigation_face(p, id, r, Some(item.glyph), selected);
        let t = self.theme;
        let right = if let Some(n) = count {
            let s = n.to_string();
            let x = r.right() - 14. - p.width(&s, 13., FontStyle::Body);
            p.text(&s, x, r.cy(), 13., FontStyle::Body, t.secondary);
            self.describe(id, s);
            x - 8.
        } else {
            r.right() - 10.
        };
        let label = crate::inspector::fit(p, item.label, right - r.x - 44., 15., FontStyle::Label);
        p.text(
            &label,
            r.x + 44.,
            r.cy(),
            15.,
            FontStyle::Label,
            if selected { t.ink } else { t.secondary },
        );
    }

    /// Paint a status capsule. Leave 36 px for the signal and 12 px at the
    /// trailing edge for native text. A state change animates once, then rests.
    pub fn signal_face(&mut self, p: &mut Canvas, id: Id, r: Rect, state: Signal) {
        let t = self.theme;
        let age = self.change_age(id, state as u8 as f32);
        let ink = match state {
            Signal::Warning => {
                if t.dark() {
                    0xffbe6b
                } else {
                    0x914500
                }
            }
            Signal::Active => t.status.record,
            Signal::Waiting => t.secondary,
            Signal::Idle => t.accent,
        };
        let face = mix(t.paper, ink, 0.085);
        p.round(r, r.h * 0.5, face);
        p.ring(r.inset(0.5), r.h * 0.5, 1., mix(face, ink, 0.16));
        let y = r.cy();
        for (i, h) in match state {
            Signal::Active => [4., 10., 14., 8., 4.],
            Signal::Waiting => [2., 2., 2., 2., 2.],
            Signal::Idle => [2., 6., 10., 6., 2.],
            Signal::Warning => [2., 2., 2., 2., 2.],
        }
        .into_iter()
        .enumerate()
        {
            let x = r.x + 13. + i as f32 * 3.;
            let phase = ((age - i as f32 * 0.043) / 0.24).clamp(0., 1.);
            let wave = (phase * std::f32::consts::PI).sin().powi(2);
            if state == Signal::Warning {
                if i == 2 {
                    p.round(rect(x - 0.5, y - 6. - wave * 2., 3., 8.), 1., ink);
                    p.pixel(x + 1., y + 5., 3., ink);
                } else if i == 0 || i == 4 {
                    p.pixel(x + 1., y + 1., 2., mix(face, ink, 0.58));
                }
            } else {
                let height = h + 5. * wave;
                p.round(rect(x, y - height / 2., 2., height), 0.8, ink);
            }
        }
    }

    /// Backing for variable-width native choices. Only the inset selection
    /// travels. The host supplies the exact current child bounds.
    pub fn segment_face(&mut self, p: &mut Canvas, id: Id, r: Rect, active: Rect) {
        let t = self.theme;
        p.round(r, t.design.radius(11.), t.well);
        let x = self.animate(id, 6, active.x, Spring::new(420., 36.));
        let w = self.animate(id, 7, active.w, Spring::new(420., 36.));
        if active.w > 0. {
            let w = w.clamp(1., r.w.max(1.));
            let x = x.clamp(r.x, (r.right() - w).max(r.x));
            p.surface(
                rect(x, active.y, w, active.h),
                t.design.radius(9.),
                mix(t.face, t.ink, 0.065),
                t,
                Layer::Button,
            );
        }
    }
}
