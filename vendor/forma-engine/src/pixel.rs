//! Low-resolution glyphs for controls. Each scan line is a bit mask.
//! Keep the same device-pixel boundaries throughout a gesture.
use crate::{mix, rect, Canvas, Finish, Ink, Rect, Theme};
use crate::{Glyph, Layer};
use tiny_skia::PremultipliedColorU8 as Pixel;

impl Canvas<'_> {
    /// Fill an integer rectangle in physical pixels, clipping negative origins.
    pub(crate) fn cells(&mut self, x: i32, y: i32, w: i32, h: i32, c: Ink) {
        let width = self.pixels.width() as i32;
        let height = self.pixels.height() as i32;
        let (left, right) = (x.max(0), (x + w).min(width));
        let (top, bottom) = (y.max(0), (y + h).min(height));
        if left >= right || top >= bottom {
            return;
        }
        let color = Pixel::from_rgba((c >> 16) as u8, (c >> 8) as u8, c as u8, 255).unwrap();
        let data = self.pixels.pixels_mut();
        for row in top..bottom {
            data[(row * width + left) as usize..(row * width + right) as usize].fill(color)
        }
    }

    pub fn pixel(&mut self, x: f32, y: f32, d: f32, c: Ink) {
        let size = (d * self.scale).round() as i32;
        let half = size as f32 * 0.5;
        self.cells(
            (x * self.scale - half).round() as i32,
            (y * self.scale - half).round() as i32,
            size,
            size,
            c,
        )
    }

    pub(crate) fn spark(&mut self, x: f32, y: f32, d: f32, c: Ink) {
        if d < 2. {
            self.pixel(x, y, d, c);
            return;
        }
        // All three strokes share a center, including when a stroke is odd-sized.
        let unit = (self.scale * d * 0.46).round().max(1.) as i32;
        let half = unit as f32 * 0.5;
        let x = (x * self.scale - half).round() as i32;
        let y = (y * self.scale - half).round() as i32;
        self.cells(x - unit, y - unit, 3 * unit, 3 * unit, c);
        self.cells(x - 2 * unit, y, 5 * unit, unit, c);
        self.cells(x, y - 2 * unit, unit, 5 * unit, c);
    }

    /// Draw a built-in utility symbol, pixel illustration or custom mask at rest.
    /// The center and size are in logical pixels. Use [`Self::pixel_frame`]
    /// to select the original pixel artwork for a utility symbol.
    pub fn glyph(&mut self, glyph: Glyph, x: f32, y: f32, size: f32, ink: Ink) {
        self.glyph_frame(glyph, x, y, size, ink, 0)
    }

    /// Draw one gesture frame without changing layout or hit bounds.
    pub fn glyph_frame(&mut self, glyph: Glyph, x: f32, y: f32, size: f32, ink: Ink, step: usize) {
        self.glyph_at(glyph, x, y, size, ink, step as f32);
    }

    /// Interpolate between utility poses on high refresh displays while
    /// keeping the illustrations on their authored, integer-cell frames.
    pub(crate) fn glyph_at(
        &mut self,
        glyph: Glyph,
        x: f32,
        y: f32,
        size: f32,
        ink: Ink,
        phase: f32,
    ) {
        let step = phase as usize;
        if let Some(symbol) = glyph.symbol() {
            let mut pose = glyph.vector_pose(step);
            if phase.fract() > 0. && step < Glyph::MOTION_STEPS {
                for (a, b) in pose.iter_mut().zip(glyph.vector_pose(step + 1)) {
                    *a += (b - *a) * phase.fract();
                }
            }
            return symbol.draw(self, (x, y), size, ink, pose);
        }
        self.pixel_frame(glyph, x, y, size, ink, step);
    }

    /// Use the original cell artwork for every icon, including utility symbols.
    /// A step of zero selects its resting pose.
    pub fn pixel_frame(&mut self, glyph: Glyph, x: f32, y: f32, size: f32, ink: Ink, step: usize) {
        // Compact toolbars can spare 14 physical pixels. Fold the outer
        // margin onto the nearest cell instead of resampling through a
        // thin diagonal, or switching between 9 and 18 pixels of ink.
        let device = size * self.scale;
        if device >= 14. {
            if let Some(mut rows) = glyph.detail_frame(step) {
                let half = if device < 16. {
                    rows[1] |= rows[0];
                    rows[14] |= rows[15];
                    rows[0] = 0;
                    rows[15] = 0;
                    for row in &mut rows {
                        *row = (*row & 0x7ffe) | ((*row & 0x8000) >> 1) | ((*row & 1) << 1);
                    }
                    8
                } else {
                    // A 16 px slot and an 18 px slot share the same master
                    // at every DPI, as they do on a 1x display.
                    let nominal = (size * 8. / 9.).max(size.min(16.));
                    (nominal * self.scale * 0.5).round().max(8.) as i32
                };
                // Snap outward from the common center. A 125% or 150% display
                // must distribute extra pixels identically on opposing sides.
                let edge: [i32; 17] = std::array::from_fn(|i| {
                    let offset = i as i32 - 8;
                    offset.signum() * ((offset.abs() * half + 4) / 8)
                });
                let x = (x * self.scale).round() as i32;
                let y = (y * self.scale).round() as i32;
                for (j, bits) in rows.into_iter().enumerate() {
                    for i in 0..16 {
                        if bits & (1 << (15 - i)) != 0 {
                            self.cells(
                                x + edge[i],
                                y + edge[j],
                                edge[i + 1] - edge[i],
                                edge[j + 1] - edge[j],
                                ink,
                            );
                        }
                    }
                }
                return;
            }
        }
        let rows = glyph.grid();
        let side = rows.len() as i32;
        if size * self.scale < 4.5 {
            self.pixel(x, y, size * 0.45, ink);
            return;
        }
        let unit = (size * self.scale / side as f32).round().max(1.) as i32;
        let half = (side * unit) as f32 * 0.5;
        let left = (x * self.scale - half).round() as i32;
        let top = (y * self.scale - half).round() as i32;
        let frame;
        let (rows, left, top, side) = if (1..Glyph::MOTION_STEPS).contains(&step) {
            frame = glyph.motion_frame(step);
            let pad = Glyph::FRAME_INSET * unit;
            (frame.as_slice(), left - pad, top - pad, 16)
        } else {
            (rows, left, top, side)
        };
        for (row, bits) in rows.iter().enumerate() {
            for col in 0..side {
                if bits & (1 << (side - 1 - col)) != 0 {
                    self.cells(left + col * unit, top + row as i32 * unit, unit, unit, ink)
                }
            }
        }
    }

    pub(crate) fn cat(&mut self, at: (f32, f32), lean: f32, squash: f32, awake: bool, color: Ink) {
        let mut rows = Glyph::Cat.rows();
        if !awake {
            rows[0] = 0;
            rows[4] = 0x1ff;
            rows[5] = 0x139;
        }
        self.glyph(
            Glyph::Custom(rows),
            at.0 + lean * 0.5,
            at.1 + squash * 0.6,
            18.,
            color,
        )
    }
}

/// A moving crest centered on the exact value. Only the trail lags.
/// A negative velocity folds the tail back to the right.
pub(crate) struct SliderTrack {
    pub comet: bool,
    pub center: f32,
    pub wake: f32,
    pub touch: f32,
    pub finish: Finish,
    pub theme: Theme,
}
impl SliderTrack {
    pub fn draw(self, p: &mut Canvas, r: Rect) {
        let t = self.theme;
        let (x, y) = (self.center, r.cy());
        let left = r.x + 13.;
        let right = r.right() - 13.;
        let style = self.finish;
        let motion = self.wake.abs();
        let power = (motion + self.touch * 0.6).min(1.);
        let color = mix(t.accent, t.ink, self.touch * 0.26);
        let off = mix(t.rail, t.secondary, 0.12);
        let scale = p.scale;
        let step = (style.pick(5., 6., 5.) * scale).round().max(1.) / scale;
        let count = 2 * ((right - left) / (step * 2.)).round().max(1.) as i32;
        let reach = style.pick(68., 55., 43.) + power * 26.;
        // Blend the trailing side when the direction reverses. A sign
        // change at the end of a drag must never flip the entire wave.
        let reverse = if self.comet {
            (-self.wake * 2.2).clamp(0., 1.)
        } else {
            (0.5 - self.wake * 3.).clamp(0., 1.)
        };
        let dist = |u: f32| ((x - u).abs() / reach).min(1.);
        let weight = |u: f32| if u < x { 1. - reverse } else { reverse };
        // Let the wave recede completely once the value settles.
        let energy = if self.comet { 1. } else { motion };
        let amp = style.pick(6.5, 6., 3.5) * energy + power * 6.;
        let height = |u: f32| {
            let k = dist(u);
            (k * std::f32::consts::TAU).sin() * (1. - k) * amp * weight(u)
        };
        if style == Finish::Fluid {
            let mut path = Vec::with_capacity(count as usize + 1);
            for j in 0..=count {
                let u = left + (x - left) * j as f32 / count as f32;
                path.push((u, y - height(u)));
            }
            if x > left + 1. {
                p.line(&path, 3., color)
            }
            if right > x + 1. {
                path.clear();
                for j in 0..=count {
                    let u = x + (right - x) * j as f32 / count as f32;
                    path.push((u, y - height(u)));
                }
                p.line(&path, 2., off)
            }
        }
        let d = style.pick(18., 16., 14.) + self.touch * 3.;
        let thumb_width = d + motion * 4.;
        let clearance = if self.comet {
            10.
        } else {
            thumb_width * 0.5 + 2.5
        };
        for j in 0..=count {
            let u = r.cx() + (j as f32 - 0.5 * count as f32) * step;
            let gap = (x - u).abs();
            if gap < clearance {
                continue;
            }
            // A dot folds away as the thumb passes over it.
            let reveal = ((gap - clearance) / 3.).min(1.);
            let k = dist(u);
            let crest = height(u);
            let lit = u < x;
            let c = if lit { color } else { off };
            match style {
                Finish::Fluid => {}
                Finish::Balanced => {
                    let d = if lit { 4. } else { 3. };
                    p.pixel(u, y - crest, d * reveal, c);
                }
                Finish::Precise => {
                    let h = if (j - count / 2) % 5 == 0 { 10. } else { 4. };
                    let h = (h + crest.abs() * 1.7) * reveal;
                    let w = (2. * scale).round();
                    let half = (h * 0.5 * scale).round();
                    p.cells(
                        (u * scale - w * 0.5).round() as i32,
                        (y * scale - half).round() as i32,
                        w as i32,
                        2 * half as i32,
                        c,
                    )
                }
            }
            if energy > 0.04 && k > 0. && k < 1. && j % 2 == 0 && weight(u) > 0.05 {
                let dy = if j % 4 == 0 { -1. } else { 1. };
                let offset = (1. - k) * (10. + 6. * power);
                p.pixel(
                    u,
                    y - crest + dy * offset,
                    (1.5 + (1. - k) * 1.6) * weight(u) * energy,
                    mix(t.paper, color, 0.9 - 0.5 * k),
                );
            }
        }
        if !self.comet {
            let w = thumb_width;
            let h = d - motion * 2.;
            p.surface(
                rect(x - w * 0.5, y - h * 0.5, w, h),
                t.design.radius(style.pick(h / 2., 6., 3.)),
                t.ink,
                t,
                Layer::Solid,
            );
            return;
        }
        let d = style.pick(21., 20., 17.) + power * 4.;
        p.glyph(Glyph::Star, x, y, d, t.ink);
        p.pixel(x, y, 3.5 + power * 1.5, t.accent);
        if power > 0.1 {
            for sign in [-1., 1.] {
                p.spark(
                    x + sign * (7. + power * 4.),
                    y - sign * (6. + power * 6.),
                    power * 2.7,
                    color,
                )
            }
        }
    }
}
