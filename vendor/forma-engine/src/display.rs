//! Compact displays accept host-owned values. Chart samples are normalized to 0..1.
use crate::Layer;
use crate::{mix, rect, Canvas, FontStyle::*, Ink, Rect, Theme};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plot {
    Line,
    Bars,
    Dots,
    Histogram,
    Wave,
    Scatter,
    Bubbles,
    Candles,
    Heatmap,
    Grid,
    Funnel,
    Split,
    Radar,
    Rings,
}
impl Canvas<'_> {
    /// Draw 32 equal segments from a normalized level. Callers own the scale and labels.
    pub fn level_meter(&mut self, r: Rect, level: f32, t: Theme) {
        let gap = (r.w / 72.).min(3.);
        for i in 0..32 {
            let b = r.column(i, 32, gap);
            self.round(
                b,
                2.,
                if (i as f32) < 32. * level {
                    t.accent
                } else {
                    mix(t.rail, t.secondary, 0.32)
                },
            );
        }
    }
    pub fn badge(&mut self, r: Rect, text: &str, color: Ink, t: Theme) {
        self.surface(
            r,
            t.design.radius(r.h / 2.),
            mix(t.paper, color, 0.15),
            t,
            Layer::Button,
        );
        self.center(text, r, t.design.size(14.), Label, color);
    }
    pub fn avatar(&mut self, x: f32, y: f32, radius: f32, initials: &str, t: Theme) {
        self.dot(x, y, radius + 2., t.paper);
        self.dot(x, y, radius, mix(t.well, t.accent, 0.25));
        self.center(
            initials,
            rect(x - radius, y - radius, 2. * radius, 2. * radius),
            radius * 0.78,
            Label,
            t.ink,
        );
    }
    pub fn progress(&mut self, r: Rect, amount: f32, t: Theme) {
        self.round(r, r.h / 2., t.well);
        self.round(
            rect(r.x, r.y, r.w * amount.clamp(0., 1.), r.h),
            r.h / 2.,
            t.accent,
        );
    }
    pub fn arc(&mut self, r: Rect, start: f32, turns: f32, width: f32, color: Ink) {
        if turns.abs() < 0.0001 {
            return;
        }
        let n = (96. * turns.abs()).ceil() as usize;
        let points: Vec<_> = (0..=n)
            .map(|i| {
                let a = TAU * (start + turns * i as f32 / n as f32);
                (r.cx() + r.w * 0.5 * a.cos(), r.cy() + r.h * 0.5 * a.sin())
            })
            .collect();
        self.line(&points, width, color)
    }
    pub fn progress_ring(&mut self, r: Rect, value: f32, width: f32, t: Theme) {
        self.arc(r, -0.25, 1., width, t.well);
        self.arc(r, -0.25, value.clamp(0., 1.), width, t.accent)
    }
    pub fn spinner(&mut self, r: Rect, phase: f32, t: Theme) {
        for i in 0..12 {
            let a = TAU * i as f32 / 12.;
            let f = (i as f32 / 12. - phase).rem_euclid(1.);
            self.pixel(
                r.cx() + r.w * 0.4 * a.cos(),
                r.cy() + r.h * 0.4 * a.sin(),
                r.w * 0.125,
                mix(t.rail, t.accent, f),
            )
        }
    }
    pub fn skeleton(&mut self, r: Rect, rows: usize, phase: f32, t: Theme) {
        for j in 0..rows {
            let h = r.h / rows as f32;
            let x = j as f32 * 0.16 - phase;
            let w = if j + 1 == rows { 0.58 } else { 1. };
            self.round(
                rect(r.x, r.y + j as f32 * h, r.w * w, h * 0.57),
                6.,
                mix(
                    t.well,
                    t.secondary,
                    if j == 0 { 0.32 } else { 0.16 } + 0.09 * (x * TAU).cos(),
                ),
            );
        }
    }
    pub fn plot(&mut self, r: Rect, kind: Plot, values: &[f32], t: Theme) {
        use Plot::*;
        if values.is_empty() || r.w < 1. || r.h < 1. {
            return;
        }
        let n = values.len();
        let cols = if kind == Heatmap { n.div_ceil(7) } else { n };
        let col = r.w / cols as f32;
        let tint = |v: f32| mix(t.well, t.accent, 0.15 + v * 0.85);
        let mut points = vec![];
        let mut pos = r.x;
        let total = values
            .iter()
            .map(|v| v.clamp(0., 1.))
            .sum::<f32>()
            .max(f32::EPSILON);
        for (i, &sample) in values.iter().enumerate() {
            if i >= cols {
                break;
            }
            let v = sample.clamp(0., 1.);
            let h = v * r.h;
            let x = r.x + (i as f32 + 0.5) * col;
            let y = r.bottom() - h;
            match kind {
                Line => points.push((r.x + i as f32 * r.w / (n - 1).max(1) as f32, y)),
                Bars | Histogram | Wave => {
                    let w = col * if kind == Histogram { 0.9 } else { 0.66 };
                    let top = if kind == Wave { r.cy() - h / 2. } else { y };
                    self.round(
                        rect(x - w / 2., top, w, h),
                        if kind == Histogram {
                            1.
                        } else {
                            w.min(10.) / 2.
                        },
                        tint(v),
                    );
                }
                Scatter | Bubbles => self.dot(
                    x,
                    y,
                    if kind == Scatter {
                        3.
                    } else {
                        3. + values[(i + 1) % n].clamp(0., 1.) * 7.
                    },
                    tint(v),
                ),
                Dots | Grid | Heatmap => {
                    let rows = if kind == Dots { 10 } else { 7 };
                    let pitch = (r.h / rows as f32).min(col);
                    let d = (pitch * 0.71).max(1.);
                    let width = if kind == Heatmap {
                        (col * 0.85).max(1.)
                    } else {
                        d
                    };
                    for j in 0..rows {
                        let k = if kind == Heatmap {
                            values[(j * cols + i) % values.len()].clamp(0., 1.)
                        } else if (j as f32 + 0.5) <= v * rows as f32 {
                            v
                        } else {
                            -1.
                        };
                        self.round(
                            rect(
                                x - width / 2.,
                                r.bottom() - (j as f32 + 0.5) * r.h / rows as f32 - d / 2.,
                                width,
                                d,
                            ),
                            if kind == Dots { d / 2. } else { 1. },
                            if k < 0. { t.well } else { tint(k) },
                        );
                    }
                }
                Funnel => {
                    let dy = r.h / n as f32;
                    self.round(
                        rect(r.cx() - v * r.w / 2., r.y + i as f32 * dy, v * r.w, dy - 3.),
                        4.,
                        tint(v),
                    );
                }
                Split => {
                    let w = r.w * v / total;
                    self.round(rect(pos, r.y, w - 2., r.h), 4., tint(v));
                    pos += w;
                }
                Radar => {
                    let a = TAU * (i as f32 / n as f32 - 0.25);
                    let radius = r.h.min(r.w) / 2.;
                    let point =
                        |v: f32| (r.cx() + radius * v * a.cos(), r.cy() + radius * v * a.sin());
                    self.line(&[point(0.), point(1.)], 1.5, t.rail);
                    points.push(point(v))
                }
                Rings => {
                    let size = r.h.min(r.w);
                    let step = size / (2. * n as f32 + 1.);
                    self.progress_ring(
                        rect(r.cx() - size * 0.5, r.cy() - size * 0.5, size, size)
                            .inset(i as f32 * step + step * 0.5),
                        v,
                        step * 0.72,
                        Theme {
                            accent: tint(1. - i as f32 / n as f32),
                            ..t
                        },
                    );
                }
                Candles => {
                    let open = values[i.saturating_sub(1)].clamp(0., 1.);
                    let y0 = r.bottom() - open * r.h;
                    let ink = if open > v { t.secondary } else { t.accent };
                    self.line(
                        &[
                            (x, (y0.min(y) - 7.).max(r.y)),
                            (x, (y0.max(y) + 7.).min(r.bottom())),
                        ],
                        1.4,
                        ink,
                    );
                    let body = rect(
                        x - col * 0.29,
                        y0.min(y),
                        col * 0.58,
                        (y0 - y).abs().max(2.),
                    );
                    self.round(body, 1., ink);
                    if open > v && body.h > 3.5 && body.w > 3.5 {
                        self.round(body.inset(1.5), 0., t.paper);
                    }
                }
            }
        }
        if let Some(&first) = points.first() {
            if kind == Radar {
                points.push(first)
            }
            self.line(&points, 2.4, t.accent);
            for (i, &(x, y)) in points.iter().enumerate() {
                if kind == Radar || i == n - 1 {
                    self.dot(x, y, 3.8, t.accent)
                }
            }
        }
    }
}
impl Canvas<'_> {
    /// Dim a modal backdrop without changing the controls beneath it.
    pub fn scrim(&mut self, color: Ink, opacity: f32) {
        let mut paint = tiny_skia::Paint::default();
        paint.set_color_rgba8(
            (color >> 16) as u8,
            (color >> 8) as u8,
            color as u8,
            (opacity.clamp(0., 1.) * 255.) as u8,
        );
        let bounds = tiny_skia::Rect::from_xywh(
            0.,
            0.,
            self.pixels.width() as f32,
            self.pixels.height() as f32,
        )
        .unwrap();
        self.pixels
            .fill_rect(bounds, &paint, tiny_skia::Transform::identity(), None)
    }
    /// Compare the original with a monochrome rendering on the right.
    pub fn tint_right(&mut self, r: Rect, cut: f32, t: Theme) {
        let x = (cut.max(r.x) * self.scale).round().max(0.) as usize;
        let base = t.paper.to_be_bytes();
        let accent = t.accent.to_be_bytes();
        let channel = (1..4).max_by_key(|&i| accent[i].abs_diff(base[i])).unwrap();
        let contrast = accent[channel] as f32 - base[channel] as f32;
        if contrast == 0. {
            return;
        }
        let width = self.pixels.width() as usize;
        let right = ((r.right() * self.scale).round() as usize).min(width);
        let top = (r.y * self.scale).round() as usize;
        let bottom = (r.bottom() * self.scale).round() as usize;
        if x >= right {
            return;
        }
        for row in self
            .pixels
            .data_mut()
            .chunks_exact_mut(width * 4)
            .take(bottom)
            .skip(top)
        {
            for pixel in row[x * 4..right * 4].chunks_exact_mut(4) {
                let a = (pixel[channel - 1] as f32 - base[channel] as f32) / contrast;
                let ink = mix(t.paper, t.ink, a);
                pixel[..3].copy_from_slice(&ink.to_be_bytes()[1..])
            }
        }
    }
}
