//! One-shot feedback for a host-owned operation. Timing starts at the event,
//! never at a guessed completion percentage.
use crate::{mix, rect, Canvas, Controls, Glyph, Id, Rect, Spring};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feedback {
    #[default]
    Notice,
    Undo,
    Success,
    Warning,
    Question,
}

impl Controls {
    /// Paint inside a 32 px square. Pass seconds since the event and stop
    /// requesting frames when the controls settle. Supply a separate text label.
    pub fn feedback_mark(&mut self, p: &mut Canvas, r: Rect, cue: Feedback, age: f32) {
        let t = self.theme;
        let x = r.cx();
        let y = r.cy();
        let ink = match cue {
            Feedback::Success => t.status.success,
            Feedback::Warning => t.status.warning,
            _ => t.accent,
        };
        let u = if self.playful() {
            (age / 0.48).clamp(0., 1.)
        } else {
            1.
        };
        self.moving |= u < 1.;
        let lift = (std::f32::consts::PI * u).sin().powi(2);
        let d = (r.w.min(r.h) / 16. * p.scale).round().max(1.) / p.scale;
        let glyph = match cue {
            Feedback::Success => Glyph::Done,
            Feedback::Undo => Glyph::Undo,
            Feedback::Question => Glyph::Question,
            Feedback::Warning => Glyph::Warning,
            Feedback::Notice => Glyph::Notice,
        };
        let (dx, dy) = match cue {
            Feedback::Undo => (-1.6 * lift, -lift),
            Feedback::Warning => (0., 0.),
            _ => (0., -1.5 * lift),
        };
        if cue == Feedback::Success && u < 1. {
            // Compress into the landing, then let a spark escape from the tip.
            let hop = |v: f32| (4. * v * (1. - v)).max(0.);
            let rise = hop(u / 0.53) * 2. + hop((u - 0.53) / 0.32) * 0.65;
            p.glyph(glyph, x, y - d * rise, d * 9., ink);
            for (sx, sy, delay) in [(1., -1., 0.12), (-1., -0.75, 0.31)] {
                let v = ((u - delay) / 0.65).clamp(0., 1.);
                let size = d * hop(v);
                if size * p.scale >= 0.6 {
                    p.spark(
                        x + sx * 5.6 * d,
                        y + sy * (3.4 + 2. * v) * d,
                        size * 1.14,
                        mix(ink, t.ink, 0.4 * hop(v)),
                    );
                }
            }
        } else {
            p.glyph(glyph, x + d * dx, y + d * dy, d * 9., ink);
        }
    }

    /// A one-off companion for a completed export. The 36 × 22 slot sits
    /// above the result, outside its text, hit area and focus ring.
    pub fn export_visit(&mut self, p: &mut Canvas, r: Rect, age: f32) {
        if !self.playful() || !(0.0..1.55).contains(&age) {
            return;
        }
        self.moving = true;
        let unit = (p.scale * (r.w / 16.).min(r.h / 10.)).floor() as i32;
        if age < 0.21 || unit < 1 {
            return;
        }
        // Peek, blink, bat the glint away and duck back down.
        let enter = ((age - 0.21) / 0.3).clamp(0., 1.);
        let exit = ((age - 1.19) / 0.33).clamp(0., 1.);
        let rows = (8. * (1. - (1. - enter).powi(3)) * (1. - exit.powi(2))).round() as i32;
        let left = (r.cx() * p.scale - 4.5 * unit as f32).round() as i32;
        let base = (r.bottom() * p.scale).floor() as i32;
        let mut face = Glyph::Cat.rows();
        if (0.66..0.77).contains(&age) {
            face[4] = 0x1ff;
            face[5] = 0x139;
        } else if (0.86..1.19).contains(&age) {
            face[4] = 0x1dd;
            face[5] = 0x1dd;
        }
        let ink = mix(self.theme.accent, self.theme.ink, 0.64);
        for y in 0..rows {
            for x in 0..9 {
                if face[y as usize] & (1 << (8 - x)) != 0 {
                    p.cells(left + x * unit, base - (rows - y) * unit, unit, unit, ink);
                }
            }
        }
        let reach = ((age - 0.94) / 0.18).clamp(0., 1.);
        let paw = (3. * (std::f32::consts::PI * reach).sin()).round() as i32;
        for (x, delay) in [(-1, 0.39), (8, 0.46)] {
            if age > delay && age < delay + 0.91 {
                let raised = if x == 8 { paw } else { 0 };
                p.cells(
                    left + (x + i32::from(raised > 0)) * unit,
                    base - (1 + raised) * unit,
                    2 * unit,
                    unit,
                    self.theme.accent,
                );
            }
        }
        let t = (age - 0.79) / 0.52;
        if (0.0..1.).contains(&t) {
            let d = unit as f32 / p.scale;
            let drop = (t / 0.46).min(1.);
            let bounce = ((t - 0.46) / 0.54).max(0.);
            p.spark(
                r.cx() + (6. - 0.5 * drop + 1.25 * bounce) * d,
                r.bottom() - (8. - 3.5 * drop * drop + 3. * bounce * (2. - bounce)) * d,
                d * 1.15 * (std::f32::consts::PI * t).sin(),
                self.theme.accent,
            );
        }
    }

    /// The highlighted tip trails the reported fraction. It cannot run past
    /// actual progress and snaps back immediately if a new job starts.
    pub fn task_progress(&mut self, p: &mut Canvas, id: Id, r: Rect, fraction: f32) {
        let t = self.theme;
        let v = if fraction.is_finite() {
            fraction.clamp(0., 1.)
        } else {
            0.
        };
        p.progress(r, v, t);
        let edge = r.w * v;
        let tail = self
            .animate(id, 6, edge, Spring::new(220., 29.))
            .clamp(0., edge);
        let w = (edge - tail).min(r.h * 3.);
        if w >= r.h && !self.reduced {
            p.round(
                rect(r.x + edge - w, r.y, w, r.h),
                r.h / 2.,
                mix(t.accent, t.ink, 0.28),
            );
        }
    }
}
