//! An sRGB picker. The model remembers hue through gray and saturation through black or white.
use crate::{mix, rect, Action, Canvas, Controls, FontStyle::*, Id, Ink, Rect, Role, Spring};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColorPicker {
    hsl: [f32; 3],
}
impl ColorPicker {
    pub fn new(ink: Ink) -> Self {
        let mut picker = Self { hsl: [0.; 3] };
        picker.set_rgb(ink);
        picker
    }
    pub fn set_rgb(&mut self, ink: Ink) {
        let [_, r, g, b] = ink.to_be_bytes().map(|x| x as f32 / 255.);
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let d = max - min;
        let l = (max + min) * 0.5;
        let h = if d == 0. {
            self.hsl[0]
        } else {
            let turn = if max == r {
                (g - b) / d
            } else if max == g {
                2. + (b - r) / d
            } else {
                4. + (r - g) / d
            };
            (turn * 60.).rem_euclid(360.)
        };
        let s = if l == 0. || l == 1. {
            self.hsl[1]
        } else {
            100. * d / (1. - (2. * l - 1.).abs())
        };
        self.hsl = [h, s.clamp(0., 100.), l * 100.];
    }
    pub fn hsl(&self) -> [f32; 3] {
        self.hsl
    }
    pub fn rgb(&self) -> Ink {
        let [h, s, l] = self.hsl;
        let l = l / 100.;
        let a = s * 0.01 * l.min(1. - l);
        let c = |n: f32| {
            let k = (n + h / 30.) % 12.;
            ((l - a * (k - 3.).min(9. - k).clamp(-1., 1.)) * 255.)
                .round()
                .clamp(0., 255.) as u32
        };
        c(0.) << 16 | c(8.) << 8 | c(4.)
    }
    pub fn hex(&self) -> String {
        format!("#{:06X}", self.rgb())
    }
    /// Accept RGB or RRGGBB with an optional leading hash. Never partially parse a value.
    pub fn parse_hex(text: &str) -> Option<Ink> {
        let s = text.trim();
        let s = s.strip_prefix('#').unwrap_or(s);
        if !s.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let n = Ink::from_str_radix(s, 16).ok()?;
        match s.len() {
            6 => Some(n),
            3 => Some(((n >> 8) * 17) << 16 | (((n >> 4) & 15) * 17) << 8 | ((n & 15) * 17)),
            _ => None,
        }
    }
    /// Route an action from Controls::color_sliders. Unrelated actions are ignored.
    pub fn apply(&mut self, base: Id, action: Action) -> bool {
        let Action::Set(id, value) = action else {
            return false;
        };
        let Some(i) = id.checked_sub(base).filter(|i| *i < 3 && value.is_finite()) else {
            return false;
        };
        self.hsl[i as usize] = value.clamp(0., if i == 0 { 360. } else { 100. });
        true
    }
    /// Keep the chosen value intact and derive a readable accent for a Forma paper color.
    pub fn accent(&self, light: bool) -> Ink {
        let t = crate::Theme::new(light, self.rgb());
        let mut lo = 0.;
        let mut hi = 1.;
        if contrast(t.accent, t.paper) >= 4.5 {
            return t.accent;
        }
        for _ in 0..11 {
            let at = (lo + hi) * 0.5;
            if contrast(mix(t.accent, t.ink, at), t.paper) < 4.5 {
                lo = at
            } else {
                hi = at
            }
        }
        mix(t.accent, t.ink, hi)
    }
}
/// Relative luminance contrast between two opaque sRGB colors.
pub fn contrast(a: Ink, b: Ink) -> f32 {
    let y = |v: Ink| {
        let [_, r, g, b] = v.to_be_bytes().map(|byte| {
            let c = byte as f32 / 255.;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (a, b) = (y(a), y(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
impl Controls {
    /// Three consecutive slider IDs for degrees of hue and percentages of saturation and lightness.
    /// Allow at least 190 × 204 logical pixels. The pointer and grip share the same 13 px inset.
    pub fn color_sliders(&mut self, p: &mut Canvas, base: Id, r: Rect, picker: &ColorPicker) {
        let t = self.theme;
        for (i, label) in ["Hue", "Saturation", "Lightness"].into_iter().enumerate() {
            let id = base + i as Id;
            let max = if i == 0 { 360. } else { 100. };
            let v = picker.hsl[i];
            let y = r.y + r.h / 3. * i as f32;
            let rail = rect(r.x, y + 24., r.w, 44.);
            self.register(
                id,
                rail,
                label,
                Role::Slider {
                    min: 0.,
                    max,
                    value: v.round(),
                },
            );
            let emphasis = self.animate(
                id,
                17,
                if self.dragging(id) {
                    1.
                } else if self.hover == Some(id) {
                    0.45
                } else {
                    0.
                },
                Spring::new(560., 35.),
            );
            p.text(label, r.x, y + 11., 16., Label, t.ink);
            let unit = if i == 0 { "°" } else { "%" };
            let value = format!("{v:.0}{unit}");
            p.text(
                &value,
                r.right() - p.width(&value, 16., Label),
                y + 11.,
                16.,
                Label,
                mix(t.secondary, t.accent, emphasis),
            );
            let x0 = rail.x + 13.;
            let span = (rail.w - 26.).max(1.);
            let pos = v / max;
            let grip = x0 + span * pos;
            let lag = self.animate(id, 18, pos, Spring::new(530., 32.));
            let pitch = (5. * p.scale).round().max(2.);
            let count = (span * p.scale / pitch).round().max(2.) as i32;
            let x = ((rail.cx() * p.scale) - (count as f32 + 1.) * pitch * 0.5).round() as i32;
            let mid = (rail.cy() * p.scale).round() as i32;
            let gap = p.scale.round().max(1.) as i32;
            for k in 0..=count {
                let u = k as f32 / count as f32;
                let mut sample = *picker;
                if i == 0 {
                    sample.hsl = [u * 360., 78., if t.dark() { 70. } else { 44. }];
                } else {
                    sample.hsl[i] = u * max;
                }
                let color = mix(sample.rgb(), t.ink, if t.dark() { 0.08 } else { 0.12 });
                let distance = (u - lag).abs() * span;
                let bump = (1. - distance / 42.).max(0.).powi(2);
                let half = ((4. + bump * (4. + 4. * emphasis)) * p.scale)
                    .round()
                    .max(1.) as i32;
                p.cells(
                    x + k * pitch as i32,
                    mid - half,
                    pitch as i32 - gap,
                    2 * half,
                    color,
                );
            }
            let radius = 11. + 1.7 * emphasis;
            p.dot(grip, rail.cy(), radius + 2., t.paper);
            p.dot(grip, rail.cy(), radius, t.ink);
            p.dot(grip, rail.cy(), radius - 3.5, picker.rgb());
        }
    }
}
