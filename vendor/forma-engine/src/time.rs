//! Cyclic, independently adjustable hour and minute columns.
use crate::{
    mix, rect, Action, Canvas, Controls, FontStyle, Id, Layer, Motion, Rect, Role, Spring,
};
use std::collections::BTreeMap;

struct Drag {
    id: Id,
    start: f32,
    origin: f32,
    distance: f32,
    moved: bool,
}
#[derive(Default)]
pub(crate) struct Wheels {
    drag: Option<Drag>,
    residue: Option<(Id, f32)>,
    pub(crate) prefix: Option<(Id, u8, f64)>,
    positions: BTreeMap<Id, Motion>,
}
impl Wheels {
    pub(crate) fn cancel(&mut self) {
        self.drag = None;
        self.prefix = None;
        self.residue = None;
    }
    pub(crate) fn pointer(
        &mut self,
        id: Id,
        phase: u8,
        y: f32,
        r: Rect,
        (value, count): (u8, u8),
        inside: bool,
    ) -> Option<Action> {
        let pitch = r.h / 3.;
        if phase == 1 {
            self.residue = None;
            self.drag = Some(Drag {
                id,
                start: value as f32,
                origin: y,
                distance: 0.,
                moved: false,
            });
            return None;
        }
        let drag = self.drag.as_mut().filter(|d| d.id == id)?;
        drag.moved |= (drag.origin - y).abs() > 4.;
        drag.distance = if drag.moved {
            (drag.origin - y) / pitch
        } else {
            0.
        };
        let pos = if drag.moved {
            drag.start + drag.distance
        } else if phase == 2 && inside {
            drag.start + ((y - r.cy()) / pitch).round().clamp(-1., 1.)
        } else {
            drag.start
        };
        let change = drag.moved || (phase == 2 && inside && pos != drag.start);
        if phase == 2 {
            self.drag = None
        }
        change.then_some(Action::Set(id, pos.round().rem_euclid(count as f32)))
    }

    fn position(&mut self, id: Id, value: u8, count: u8, dt: f32, reduced: bool) -> (f32, bool) {
        let n = count as f32;
        let v = value as f32;
        let m = self.positions.entry(id).or_insert(Motion::at(v));
        if let Some(d) = self
            .drag
            .as_ref()
            .filter(|d| d.id == id && d.moved && !reduced)
        {
            *m = Motion::at((d.start + d.distance).rem_euclid(n));
            return (m.value, false);
        }
        // Unwrap around the target. Crossing midnight is a single detent,
        // and a reversal keeps the actual velocity from the previous frame.
        m.value += ((v - m.value) / n).round() * n;
        let moving = m.advance(v, Spring::new(525., 38.), dt, reduced);
        (m.value, moving)
    }
}
/// Bind both columns and the day/night shortcut to one 24-hour time.
pub fn time_change(first: Id, (h, m): (u8, u8), action: Action) -> Option<(u8, u8)> {
    match action {
        Action::Set(id, v) if id == first && v.is_finite() => {
            Some((v.round().clamp(0., 23.) as u8, m))
        }
        Action::Set(id, v) if id == first + 1 && v.is_finite() => {
            Some((h, v.round().clamp(0., 59.) as u8))
        }
        Action::Activate(id) if id == first + 2 => Some(((h % 24 + 12) % 24, m)),
        _ => None,
    }
}
impl Controls {
    /// Enter up to two digits in the focused column. Supply monotonic seconds.
    pub fn wheel_digit(&mut self, digit: u8, now: f64) -> Option<Action> {
        let id = self.focus?;
        let Role::Wheel { count, value } = self.hit(id).filter(|h| h.state.enabled())?.role else {
            return None;
        };
        if digit > 9 || !now.is_finite() {
            return None;
        }
        if let Some((prev, first, at)) = self.wheels.prefix.take() {
            let number = first * 10 + digit;
            if id == prev && value == first && (0.0..1.5).contains(&(now - at)) && number < count {
                return Some(Action::Set(id, number as f32));
            }
        }
        if digit * 10 < count {
            self.wheels.prefix = Some((id, digit, now))
        }
        Some(Action::Set(id, digit as f32))
    }

    /// Send fractional wheel steps over a numeric column. Positive steps
    /// bring the number below the selection into view.
    pub fn scroll_wheel(&mut self, id: Id, steps: f32) -> Option<Action> {
        if !matches!(
            self.hit(id).filter(|h| h.state.enabled())?.role,
            Role::Wheel { .. }
        ) || !steps.is_finite()
            || self.dragging(id)
        {
            return None;
        }
        let (last, rest) = self.wheels.residue.get_or_insert((id, 0.));
        if *last != id || *rest * steps < 0. {
            *rest = 0.;
            *last = id;
        }
        *rest += steps.clamp(-8., 8.);
        let by = rest.trunc() as i32;
        *rest -= by as f32;
        if by == 0 {
            None
        } else {
            self.step(id, by)
        }
    }

    /// A 24-hour time picker. Reserve three IDs for hours, minutes and
    /// the day/night shortcut. Bind actions with [time_change]. Give each
    /// instance a label such as "Start" or "End" for assistive technology.
    pub fn time_picker(&mut self, p: &mut Canvas, first: Id, r: Rect, label: &str, time: (u8, u8)) {
        if r.w < 122. || r.h < 78. {
            return;
        }
        let t = self.theme;
        let pitch = (r.h / 3.).min(r.w / 4.2).min(72.);
        let digit_width = (pitch * 1.41).min(r.w * 0.273);
        let x = r.right() - digit_width;
        let art = rect(
            r.x,
            r.cy() - pitch * 1.5,
            r.w - digit_width * 2.,
            pitch * 3.,
        );
        self.register(
            first + 2,
            art,
            &format!("{label}, shift by 12 hours"),
            Role::Button,
        );
        let mut positions = [0.; 2];
        let mut lift =
            self.hover_amount(first + 2) * 0.43 + self.stroke(first + 2, self.feel.release) * 0.4;
        let mut reaction = 1f32;
        for (i, (value, count, unit)) in [(time.0 % 24, 24, "hours"), (time.1 % 60, 60, "minutes")]
            .into_iter()
            .enumerate()
        {
            let id = first + i as Id;
            let col = rect(
                x + (i as f32 - 1.) * digit_width,
                r.cy() - pitch * 1.5,
                digit_width,
                pitch * 3.,
            );
            self.register(
                id,
                col,
                &format!("{label} {unit}"),
                Role::Wheel { count, value },
            );
            let (pos, moving) = self
                .wheels
                .position(id, value, count, self.dt, self.reduced);
            self.moving |= moving;
            positions[i] = pos;
            reaction = reaction.min(self.change_age(id, value as f32));
            let active = self.animate(
                id,
                8,
                self.dragging(id) as u8 as f32,
                Spring::new(550., 32.),
            );
            lift = lift.max(
                self.hover_amount(id) * 0.25
                    + active * 0.48
                    + (pos - value as f32).abs().min(1.) * 0.45,
            );
        }
        let pop = (reaction / 0.44 * std::f32::consts::PI)
            .min(std::f32::consts::PI)
            .sin()
            .max(0.);
        lift = lift.max(pop * 0.78);
        if self.reduced {
            lift = 0.
        }
        let lens = rect(
            x - digit_width,
            r.cy() - pitch * 0.5,
            digit_width * 2.,
            pitch,
        )
        .inset(-lift * 1.9);
        p.surface(
            lens,
            pitch * 0.32,
            mix(t.well, t.accent, 0.075 + 0.07 * lift),
            t,
            Layer::Button,
        );
        for (i, (pos, count)) in positions.into_iter().zip([24, 60]).enumerate() {
            let cx = x + (i as f32 - 0.5) * digit_width;
            if self.focus == Some(first + i as Id) {
                p.round(
                    rect(cx - pitch * 0.36, r.cy() + pitch * 0.35, pitch * 0.72, 2.5),
                    1.25,
                    t.accent,
                );
            }
            for step in -1..=1 {
                let v = pos.round() as i32 + step;
                let offset = v as f32 - pos;
                let f = offset.abs().min(1.);
                let emphasis = (1. - f).powf(1.35);
                let size = pitch * (0.39 + 0.225 * emphasis);
                let fade = (1.5 - offset.abs()).clamp(0., 0.5) * 2.;
                let ink = mix(
                    t.paper,
                    mix(t.secondary, t.ink, emphasis),
                    fade * (0.74 + 0.26 * emphasis),
                );
                let y = r.cy() + pitch * offset * (1. - 0.10 * f);
                let n = v.rem_euclid(count);
                for (j, digit) in [n / 10, n % 10].iter().enumerate() {
                    let dx = (j as f32 - 0.5) * size * 0.62;
                    p.center(
                        &digit.to_string(),
                        rect(cx + dx, y, 0., 0.),
                        size,
                        FontStyle::Display,
                        ink,
                    )
                }
            }
        }
        for sign in [-1., 1.] {
            p.dot(
                x,
                r.cy() + sign * pitch * 0.112,
                pitch * 0.039,
                mix(t.ink, t.accent, lift),
            )
        }
        let hours = positions[0] + positions[1].rem_euclid(60.) / 60.;
        sky(p, art, hours, t, lift, if self.reduced { 0. } else { pop });
    }
}

// One physical pixel pitch for the entire illustration. The horizon stays
// still as the sun moves, so small changes only disturb the reflection.
fn sky(p: &mut Canvas, r: Rect, hours: f32, t: crate::Theme, lift: f32, pop: f32) {
    let u = ((r.w / 43.).min(r.h / 36.) * p.scale).floor().max(1.) / p.scale;
    if u * 42. > r.w || u * 35. > r.h {
        return;
    }
    let x = r.cx() - u;
    let y = r.cy() + u * 5.;
    let phase = (hours - 6.) * std::f32::consts::TAU / 24.;
    let elev = phase.sin();
    let day = ((elev + 0.15) * 3.3).clamp(0., 1.);
    let high = elev.abs().sqrt();
    let moon = mix(t.accent, t.ink, 0.48);
    let warm = if t.dark() {
        mix(0xff9d69, 0xffdb83, high)
    } else {
        mix(0xe45933, 0xea9532, high)
    };
    let sun = mix(moon, warm, day);
    let cx = (phase.cos() * -4.).round() as i32;
    let cy = -(4. + high * 6. + lift * 1.7).round() as i32;
    let mut dot = |i: i32, j: i32, c| p.pixel(x + i as f32 * u, y + j as f32 * u, u, c);
    for (i, j, d) in [
        (-14, -14, 1),
        (-12, -7, 0),
        (11, -16, 0),
        (14, -9, 1),
        (-16, -4, 0),
        (8, -19, 0),
        (-8, -19, 0),
        (12, -4, 0),
    ] {
        let col = mix(t.accent, t.ink, 0.23);
        if day < 0.95 {
            let ink = mix(t.paper, col, (1. - day) * (0.65 + lift * 0.3));
            dot(i, j, ink);
            for k in 1..=d {
                for sign in [-1, 1] {
                    dot(i + sign * k, j, ink);
                    dot(i, j + sign * k, ink);
                }
            }
        }
    }
    for j in -7..=7 {
        for i in -7..=7 {
            if i * i + j * j > 54 || cy + j >= 0 {
                continue;
            }
            let dx = i - 3 - (day * 13.).round() as i32;
            if dx * dx + (j + 3) * (j + 3) <= 47 {
                continue;
            }
            dot(cx + i, cy + j, sun);
        }
    }
    // A blink lasts only through the middle of a change.
    if pop > 0.55 && day > 0.92 && cy <= -6 {
        let shadow = mix(0x261632, sun, 0.12);
        for sign in [-1, 1] {
            dot(cx + sign * 3, cy - 1, shadow);
            if pop < 0.92 {
                dot(cx + sign * 3, cy, shadow)
            } else {
                dot(cx + sign * 2, cy - 1, shadow)
            }
            dot(cx + sign, cy + 1, shadow);
        }
        dot(cx, cy + 2, shadow);
    }
    if pop > 0.25 && day < 0.2 {
        let ox = cx + 3;
        let oy = cy - 3;
        let d = (pop * 2.7).round() as i32;
        for sign in [-1, 1] {
            for i in 0..=d {
                dot(ox + sign * i, oy, t.ink);
                dot(ox, oy + sign * i, t.ink);
            }
        }
    }
    // A bank of cloud slides past the sun as it rises.
    if day > 0.08 {
        for (dir, level) in [(-1, -5), (1, -10)] {
            let ox = dir * (12 + (phase.cos() * 2. - lift * 2.).round() as i32);
            for (j, width) in [1, 2, 4, 5].into_iter().enumerate() {
                for i in -width..=width {
                    dot(
                        ox + i,
                        level + j as i32,
                        mix(
                            t.paper,
                            mix(t.ink, t.accent, 0.17),
                            if t.dark() { 0.86 * day } else { 0.56 * day },
                        ),
                    );
                }
            }
        }
    }
    for i in -18..=18 {
        dot(i, 0, mix(t.rail, sun, 0.6));
    }
    // Reflected light is broken into staggered, whole-pixel wavelets.
    for (row, segments) in [
        [(-16, -11), (-8, 5), (9, 14)],
        [(-12, -6), (-3, 4), (7, 17)],
        [(-18, -16), (-11, 1), (4, 10)],
        [(-9, -7), (-4, 6), (12, 14)],
        [(-12, -9), (-5, 0), (4, 7)],
        [(-6, -4), (-1, 3), (8, 9)],
    ]
    .into_iter()
    .enumerate()
    {
        let off = ((row as f32 * 2.4 + lift * 3.1).sin() * 1.6).round() as i32;
        for (start, end) in segments {
            for j in start..=end {
                let v = (1. - (j + off - cx).abs() as f32 / 7.).max(0.);
                let c = mix(
                    t.paper,
                    mix(t.accent, sun, v),
                    0.4 + 0.52 * v - 0.058 * row as f32,
                );
                dot(j + off, 2 + row as i32 * 2, c);
            }
        }
    }
}
