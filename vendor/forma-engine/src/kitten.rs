//! Optional interactive companion. The host can pair one kitten with a whole list.
//! All distances used by the sprite are measured in its own pixel grid.
use crate::{mix, Canvas, Controls, Glyph, Id, Ink, Rect, Role, Theme};
use std::f32::consts::{PI, TAU};

#[derive(Default)]
pub struct Kitten {
    source: Option<Id>,
    petting: bool,
    age: f32,
}

fn ramp(t: f32, a: f32, b: f32) -> f32 {
    let v = ((t - a) / (b - a)).clamp(0., 1.);
    v * v * (3. - 2. * v)
}
fn pulse(t: f32, a: f32, b: f32, c: f32) -> f32 {
    ramp(t, a, b) * (1. - ramp(t, b, c))
}
fn hop(t: f32, a: f32, b: f32) -> f32 {
    let v = ((t - a) / (b - a)).clamp(0., 1.);
    4. * v * (1. - v)
}

impl Kitten {
    /// Start a chase from a checkbox. A second input immediately takes priority.
    pub fn chase(&mut self, source: Id) {
        self.source = Some(source);
        self.petting = false;
        self.age = 0.;
    }
    pub fn pet(&mut self) {
        self.petting = true;
        self.source = None;
        self.age = 0.;
    }
    /// Reserve about 100 × 128 logical pixels at the end of a control group.
    pub fn draw(&mut self, ui: &mut Controls, p: &mut Canvas, id: Id, r: Rect, label: &str) {
        ui.register(id, r, label, Role::Button);
        let t = ui.theme;
        let over = ui.hover_amount(id);
        let pressed = ui.stroke(id, ui.feel.release);
        // A single hello on pointer entry. Chasing or petting takes priority,
        // and a stationary pointer never asks for another animation.
        let hovered = ui.hover == Some(id);
        let entered = ui.change_age(id, hovered as u8 as f32);
        let hello = if hovered && !self.petting && self.source.is_none() {
            pulse(entered, 0.045, 0.17, 0.38)
        } else {
            0.
        };
        if self.petting || self.source.is_some() {
            self.age += ui.dt;
            if self.age >= 1.55 || !ui.playful() {
                *self = Self::default()
            } else {
                ui.moving = true
            }
        }
        let source = self
            .source
            .and_then(|id| ui.hit(id))
            .map(|hit| (hit.rect, hit.role));
        let pet = self.petting;
        let time = if pet || source.is_some() {
            self.age
        } else {
            2.
        };
        let on = matches!(source, Some((_, Role::Checkbox(true))));
        // Choose one physical cell size for the entire character. Moves may
        // translate the sprite by one display pixel without rescaling its parts.
        let unit = ((r.w / 38.).min(r.h / 41.) * p.scale).round().max(1.) as i32;
        let u = unit as f32 / p.scale;
        let home = r.cx() - u * 3.;
        let floor = r.bottom() - 3. * u;
        let reach = if pet {
            0.
        } else {
            pulse(time, 0.42, 0.72, 1.04)
        };
        let anticipation = if pet {
            pulse(time, 0., 0.07, 0.16)
        } else {
            pulse(time, 0.30, 0.43, 0.54)
        };
        let leap = if pet {
            hop(time, 0.09, 0.46)
        } else {
            hop(time, 0.45, 0.90)
        };
        let landing = if pet {
            pulse(time, 0.43, 0.51, 0.68)
        } else {
            pulse(time, 0.87, 0.96, 1.11)
        };
        let delight = if pet {
            pulse(time, 0.12, 0.25, 1.22)
        } else {
            pulse(time, 0.74, 0.86, 1.35)
        };
        let lift = leap
            * if pet {
                6.
            } else if on {
                8.
            } else {
                5.
            };
        let lean = if pet {
            0.
        } else {
            pulse(time, 0.43, 0.74, 1.22)
        };
        let x = home - lean * u * 4.;
        let y = floor - u * lift;
        let active = if ui.reduced { 0. } else { over };
        let squash = anticipation + landing * 0.8 + if ui.reduced { 0. } else { pressed };
        let look = if source.is_some() {
            pulse(time, 0., 0.16, 1.06)
        } else {
            0.
        };
        let happy = delight > 0.18 || (hello > 0.58 && pressed < 0.4);
        let blink = (1.34..1.43).contains(&time) || pressed > 0.55;
        let swish = (time * TAU * 1.6).sin() * pulse(time, 0., 0.28, 1.5) * 3. + 2. * hello;
        let fur = t.ink;
        let shadow = mix(fur, t.accent, 0.39);
        let trim = mix(fur, t.accent, 0.72);
        let detail = t.paper;
        let half = (8. - 3. * leap).round();
        let shade = mix(t.paper, t.ink, 0.12 - leap * 0.06);
        p.cells(
            (home * p.scale - (half + 0.5) * unit as f32).round() as i32,
            (floor * p.scale).round() as i32,
            (2 * half as i32 + 1) * unit,
            unit,
            shade,
        );

        let mut sprite = Sprite {
            left: (x * p.scale - unit as f32 * 0.5).round() as i32,
            base: (y * p.scale).round() as i32,
            unit,
            p,
        };
        // A single tapered curve sits behind the haunches. Its base stays
        // fixed while the end follows the jump and curls toward the body.
        let mut previous = 0;
        for (i, (start, end)) in [
            (5, 10),
            (5, 12),
            (5, 13),
            (9, 14),
            (11, 15),
            (12, 15),
            (13, 15),
            (13, 15),
            (13, 15),
            (13, 15),
            (13, 15),
            (13, 15),
            (13, 14),
        ]
        .into_iter()
        .enumerate()
        {
            let f = i as f32 / 12.;
            let dx = (f * f * (swish * 0.72 + active)).round() as i32;
            let dy = (f * (active * 2. - leap * 3.)).round() as i32;
            let top = -1 - i as i32 - dy;
            sprite.block(
                start + dx,
                top,
                end - start + 1,
                previous - top,
                if i > 9 { trim } else { fur },
            );
            previous = top;
        }

        let torso = (-10. + squash * 2. - leap).round() as i32;
        sprite.span(torso - 2, 5, -torso + 1, fur);
        sprite.span(-6, 6, 5, fur);
        sprite.span(-2, 5, 2, shadow);
        sprite.span(torso + 1, 5, 2, t.accent);
        sprite.span(torso + 3, 1, 1, trim);
        sprite.span(torso + 4, 0, 1, t.accent);
        // Matching front paws. The left paw breaks symmetry only to reach.
        let paw = reach.max(if pet {
            leap * 0.5
        } else {
            active * 0.32 + hello * 0.41
        });
        for side in [-1, 1] {
            let (dx, dy) = if side == -1 {
                ((-8. * paw).round() as i32, (-10. * paw).round() as i32)
            } else {
                ((2. * leap).round() as i32, (-2. * leap).round() as i32)
            };
            let px = side * 3 + dx;
            let py = -2 + dy;
            sprite.block(side, -4, 1, 3, shadow);
            for j in 0..=10 {
                let v = j as f32 / 10.;
                let ax = side * 3 + (v * dx as f32).round() as i32;
                let ay = -5 + (v * (3 + dy) as f32).round() as i32;
                sprite.block(ax - 1, ay - 1, 3, 3, fur);
            }
            sprite.block(px - 1, py, 3, 2, fur);
            sprite.block(px - 2, py - 1, 5, 2, fur);
            if paw > 0.65 && side == -1 {
                sprite.block(px - 1, py - 1, 3, 1, t.accent);
            }
        }

        let head_shift = (look * -1.5 + active + delight * 1.3).round() as i32;
        let bottom = torso + 1 + (-active * 1.3 + delight + 0.7 * landing).round() as i32;
        sprite.left += head_shift * unit;
        sprite.base += bottom * unit;
        // The middle column is x = 0. Reflect every ear, eye and cheek
        // about it, including the catchlights and the inner ear markings.
        let ear = (squash - pulse(time, 1.06, 1.15, 1.27) - active).round() as i32;
        for i in 0..6 {
            sprite.pair(8 - i, -16 + i + ear, 2 + i, 2, fur);
        }
        sprite.pair(8, -14 + ear, 1, 3, trim);
        sprite.pair(7, -13 + ear, 1, 2, trim);
        sprite.pair(6, -12 + ear, 1, 1, trim);
        for (row, w) in [5, 7, 9, 9, 10, 10, 10, 10, 10, 9, 8, 6]
            .into_iter()
            .enumerate()
        {
            sprite.span(-12 + row as i32, w, 1, fur);
        }
        let gaze = if look > 0.35 { -1 } else { 0 };
        let eyes = if look > 0.32 && time < 0.68 { -9 } else { -8 };
        sprite.pair(6, -4, 2, 1, trim);
        sprite.left += gaze * unit;
        if happy {
            sprite.pair(4, eyes + 1, 3, 1, detail);
            sprite.pair(4, eyes + 2, 1, 1, detail);
            sprite.pair(6, eyes + 2, 1, 1, detail);
        } else if blink {
            sprite.pair(4, eyes + 2, 3, 1, detail);
        } else {
            sprite.pair(4, eyes, 2, 3, detail);
            sprite.pair(5, eyes, 1, 1, shadow);
        }
        sprite.span(-5, 0, 1, detail);
        sprite.pair(1, -4, 1, 1, detail);
        sprite.pair(2, -5, 1, 1, detail);
        if let Some((origin, _)) = source {
            let dest = (x - 12. * u, y - 14. * u);
            firefly(p, t, origin, dest, time, on);
        }
        if delight > 0.18 {
            let k = ramp(
                time,
                if pet { 0.12 } else { 0.75 },
                if pet { 1.22 } else { 1.35 },
            );
            let cx = x + (6. + 3. * k) * u;
            let cy = floor - u * (if pet { 33. } else { 31. } + 5. * k);
            p.glyph(Glyph::Heart, cx, cy, u * 5.7 * delight, t.accent);
            if pet {
                p.glyph(
                    Glyph::Heart,
                    x - 9. * u,
                    cy + u * (4. - 3. * k),
                    u * 3.8 * delight,
                    trim,
                );
                p.spark(x - 13. * u, cy - 2. * u, delight * u, t.accent);
            }
        }
    }
}

struct Sprite<'a, 'b> {
    p: &'a mut Canvas<'b>,
    left: i32,
    base: i32,
    unit: i32,
}
impl Sprite<'_, '_> {
    fn block(&mut self, x: i32, y: i32, w: i32, h: i32, c: Ink) {
        let u = self.unit;
        self.p
            .cells(self.left + x * u, self.base + y * u, w * u, h * u, c);
    }
    fn pair(&mut self, x: i32, y: i32, w: i32, h: i32, c: Ink) {
        self.block(x, y, w, h, c);
        self.block(1 - x - w, y, w, h, c);
    }
    fn span(&mut self, y: i32, radius: i32, h: i32, c: Ink) {
        self.block(-radius, y, 2 * radius + 1, h, c);
    }
}

fn firefly(p: &mut Canvas, t: Theme, origin: Rect, dest: (f32, f32), age: f32, on: bool) {
    let start = (origin.x + 12., origin.cy());
    // Travel in the gap between labels before curving into the waiting paw.
    let point = |v: f32| {
        let v = v.clamp(0., 1.);
        let y = start.1 - 20. * ramp(v, 0., 0.16);
        let arc = if on { 1. } else { -1. };
        let k = ramp(v, 0.54, 1.);
        let x = start.0 + (dest.0 - start.0) * (v * ramp(v, 0., 0.19));
        (x, y + (dest.1 - y) * k - arc * 12. * (k * PI).sin())
    };
    for i in (0..=6).rev() {
        let v = (age - 0.045 - i as f32 * 0.024) / 0.67;
        if !(0.0..1.0).contains(&v) {
            continue;
        }
        let (x, y) = point(v);
        let d = pulse(v, 0., 0.12, 1.7) * (1. - i as f32 * 0.13);
        if i == 0 {
            p.spark(x, y, 4.6 * d, t.accent)
        } else {
            p.pixel(x, y, 3.4 * d, mix(t.paper, t.accent, 1. - 0.1 * i as f32))
        }
    }
    let burst = hop(age, 0.70, 0.99);
    if burst > 0. {
        for i in 0..5 {
            let a = TAU * i as f32 / 5.;
            let d = 6. + (age - 0.7) * 64.;
            p.pixel(
                dest.0 + d * a.cos(),
                dest.1 + d * a.sin(),
                3.4 * burst,
                t.accent,
            )
        }
    }
}
