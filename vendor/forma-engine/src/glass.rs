//! A material pass over the existing rounded paths. All dimensions are logical
//! pixels. The backdrop comes from the current frame, including lower controls.
use crate::{Canvas, Ink, Optics, Rect, Theme};
impl Optics {
    fn opacity(self, base: f32, solid: bool) -> f32 {
        if solid {
            return base;
        }
        match self {
            Self::Clear => base * 0.68,
            Self::Balanced => base,
            Self::Frosted => base + (1. - base) * 0.46,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Field,
    Button,
    Solid,
    Popup,
}

type Rgb = [f32; 3];
fn channels(c: Ink) -> Rgb {
    [
        (c >> 16) as u8 as f32,
        (c >> 8) as u8 as f32,
        c as u8 as f32,
    ]
}

// Average a small grid of samples, then interpolate between blurred grid
// points. The filter footprint scales with the display, not the widget width.
struct Frost {
    pixels: Vec<Rgb>,
    stride: usize,
    pitch: f32,
}
impl Frost {
    fn sample(p: &Canvas, x: i32, y: i32, w: usize, h: usize, pitch: usize) -> Self {
        let stride = w.div_ceil(pitch) + 4;
        let rows = h.div_ceil(pitch) + 4;
        let width = p.pixels.width() as i32;
        let height = p.pixels.height() as i32;
        let data = p.pixels.data();
        let mut pixels = vec![[0.; 3]; stride * rows];
        for j in 0..rows {
            for i in 0..stride {
                let mut sum = [0.; 3];
                for b in 0..3 {
                    let sy = (y + (j as i32 - 1) * pitch as i32 + (b - 1) * pitch as i32 / 3)
                        .clamp(0, height - 1);
                    for a in 0..3 {
                        let sx = (x + (i as i32 - 1) * pitch as i32 + (a - 1) * pitch as i32 / 3)
                            .clamp(0, width - 1);
                        let at = ((sy * width + sx) * 4) as usize;
                        for c in 0..3 {
                            sum[c] += data[at + c] as f32 / 9.
                        }
                    }
                }
                pixels[j * stride + i] = sum;
            }
        }
        let mut tmp = pixels.clone();
        for step in [1, stride] {
            for i in step..pixels.len() - step {
                for c in 0..3 {
                    tmp[i][c] =
                        (pixels[i - step][c] + 2. * pixels[i][c] + pixels[i + step][c]) * 0.25;
                }
            }
            std::mem::swap(&mut pixels, &mut tmp);
        }
        Self {
            pixels,
            stride,
            pitch: pitch as f32,
        }
    }
    fn at(&self, x: f32, y: f32) -> Rgb {
        let (u, v) = (x / self.pitch, y / self.pitch);
        // Inputs are non-negative here. Reuse the integer grid coordinates
        // for the fractions instead of performing two additional truncations.
        let (ix, iy) = (u as usize, v as usize);
        let i = (iy + 1) * self.stride + ix + 1;
        let (a, b) = (u - ix as f32, v - iy as f32);
        let row = |i: usize, c: usize| self.pixels[i][c] * (1. - a) + self.pixels[i + 1][c] * a;
        std::array::from_fn(|c| row(i, c) * (1. - b) + row(i + self.stride, c) * b)
    }
}
// A rounded edge bends the view toward the center of the control. Keep the
// middle clear and apply the light only to the material, below the label.
struct Lens {
    band: f32,
    body: f32,
    reflection: Option<(f32, f32, f32)>,
}
impl Lens {
    fn new(r: Rect, radius: f32, t: Theme, layer: Layer) -> Self {
        let band = (radius * 0.96).clamp(2., 16.).min(r.w.min(r.h) * 0.38);
        let body = match layer {
            Layer::Button => 0.36,
            Layer::Field => 0.24,
            Layer::Solid => 0.86,
            Layer::Popup => 0.56,
        };
        let reflection = t
            .reflection
            .filter(|&(x, y)| r.inset(-2.).contains(x, y))
            .map(|(x, y)| {
                let d = (r.w * 0.5 - (x - r.cx()).abs()).min(r.h * 0.5 - (y - r.cy()).abs());
                let fade = (d / (r.h.min(r.w) * 0.20).clamp(2., 10.)).clamp(0., 1.);
                (x - r.cx(), y - r.cy(), fade * fade * (3. - 2. * fade))
            });
        Self {
            band,
            body: t.design.optics.opacity(body, layer == Layer::Solid),
            reflection,
        }
    }
}
// Retain only the painted material, before text, marks, focus and movement are
// composited. Exact comparison of both the backdrop and the filtered grid
// catches changes under shadows and changes outside the rectangle sampled
// through the lens. Storage belongs to the view's Fonts resources.
#[derive(PartialEq)]
struct Key {
    geometry: [f32; 6],
    optics: Optics,
    layer: Layer,
    ink: Ink,
    dark: bool,
    stride: usize,
    bounds: [i32; 4],
}
impl Key {
    fn rows(&self) -> impl Iterator<Item = std::ops::Range<usize>> {
        let [x, y, w, h] = self.bounds;
        let stride = self.stride;
        (y..y + h).map(move |line| {
            let start = (line as usize * stride + x as usize) * 4;
            start..start + w as usize * 4
        })
    }
    fn capture(&self, data: &[u8]) -> Vec<u8> {
        let [_, _, w, h] = self.bounds;
        let mut bytes = Vec::with_capacity(w as usize * h as usize * 4);
        for row in self.rows() {
            bytes.extend_from_slice(&data[row]);
        }
        bytes
    }
}
struct SurfaceTile {
    key: Key,
    grid: Vec<Rgb>,
    before: Vec<u8>,
    after: Vec<u8>,
}
impl SurfaceTile {
    fn bytes(&self) -> usize {
        self.grid.capacity() * std::mem::size_of::<Rgb>()
            + self.before.capacity()
            + self.after.capacity()
    }
}

#[derive(Default)]
pub(crate) struct TileCache {
    recent: std::collections::VecDeque<SurfaceTile>,
    bytes: usize,
}
impl TileCache {
    fn reuse(&mut self, key: &Key, grid: &[Rgb], data: &mut [u8]) -> bool {
        let Some(i) = self.recent.iter().position(|t| t.key == *key) else {
            return false;
        };
        let tile = self.recent.remove(i).unwrap();
        let stride = key.bounds[2] as usize * 4;
        if tile.grid != grid
            || !key
                .rows()
                .zip(tile.before.chunks_exact(stride))
                .all(|(r, b)| &data[r] == b)
        {
            self.bytes -= tile.bytes();
            return false;
        }
        for (row, source) in key.rows().zip(tile.after.chunks_exact(stride)) {
            data[row].copy_from_slice(source);
        }
        self.recent.push_front(tile);
        true
    }
    fn insert(&mut self, tile: SurfaceTile) {
        const LIMIT: usize = 8 * 1024 * 1024;
        self.bytes += tile.bytes();
        self.recent.push_front(tile);
        while self.bytes > LIMIT || self.recent.len() > 64 {
            self.bytes -= self.recent.pop_back().unwrap().bytes();
        }
    }
}

impl Canvas<'_> {
    /// Glass uses the same face and corner radius as the solid theme.
    pub fn surface(&mut self, r: Rect, radius: f32, ink: Ink, t: Theme, layer: Layer) {
        if !t.glass {
            self.round(r, radius, ink);
            return;
        }
        if r.w <= 0. || r.h <= 0. {
            return;
        }
        let s = self.scale;
        let dark = t.dark();
        let popup = layer == Layer::Popup;
        let solid = layer == Layer::Solid;
        let inset = layer == Layer::Field;
        let pad = if popup {
            18.
        } else if inset {
            1.
        } else {
            7.
        };
        let width = self.pixels.width() as i32;
        let height = self.pixels.height() as i32;
        let x0 = ((r.x - pad) * s).floor().max(0.) as i32;
        let y0 = ((r.y - pad) * s).floor().max(0.) as i32;
        let x1 = (((r.right() + pad) * s).ceil() as i32).min(width);
        let y1 = (((r.bottom() + pad * 1.5) * s).ceil() as i32).min(height);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let (frost_scale, bend_scale) = match t.design.optics {
            Optics::Clear => (0.62, 1.35),
            Optics::Balanced => (1., 1.),
            Optics::Frosted => (1.65, 0.68),
        };
        let pitch = (s
            * frost_scale
            * if popup {
                14.
            } else if t.liquid {
                4.
            } else {
                7.
            })
        .round()
        .max(2.) as usize;
        let frost = Frost::sample(self, x0, y0, (x1 - x0) as usize, (y1 - y0) as usize, pitch);
        let rad = radius.min(r.w * 0.5).min(r.h * 0.5);
        let lens = Lens::new(r, rad, t, layer);
        let color = channels(ink);
        let accent = channels(t.accent);
        let opacity = if solid {
            0.87
        } else if popup {
            0.68
        } else if inset {
            0.38
        } else {
            0.53
        };
        let opacity = t.design.optics.opacity(opacity, solid);
        let light = if dark { 1. } else { 0.44 };
        let lift = if inset {
            0.032
        } else if solid {
            0.015
        } else {
            0.067
        };
        let data = self.pixels.data_mut();
        // Avoid retaining one-off large overlays or moving pointer highlights.
        let area = (x1 - x0) as usize * (y1 - y0) as usize;
        let limit = if layer == Layer::Button {
            720_000
        } else {
            160_000
        };
        let memo = if t.liquid && lens.reflection.is_none() && (1024..=limit).contains(&area) {
            let key = Key {
                optics: t.design.optics,
                geometry: [r.x, r.y, r.w, r.h, rad, s],
                layer,
                ink,
                dark,
                stride: width as usize,
                bounds: [x0, y0, x1 - x0, y1 - y0],
            };
            if self
                .fonts
                .1
                .lock()
                .unwrap()
                .reuse(&key, &frost.pixels, data)
            {
                return;
            }
            let before = key.capture(data);
            Some((key, before))
        } else {
            None
        };
        let smooth = |n: f32| n.clamp(0., 1.);
        for y in y0..y1 {
            let dy = (y as f32 + 0.5) / s - r.cy();
            let qy = dy.abs() - r.h * 0.5 + rad;
            let v = dy / r.h + 0.5;
            for x in x0..x1 {
                let dx = (x as f32 + 0.5) / s - r.cx();
                let qx = dx.abs() - r.w * 0.5 + rad;
                let corner = qx > 0. && qy > 0.;
                let dist = if corner {
                    (qx * qx + qy * qy).sqrt()
                } else {
                    qx.max(qy)
                };
                let depth = rad - dist;
                let coverage = smooth(depth * s + 0.5);
                let idx = ((y * width + x) * 4) as usize;
                // Composite the lens with the same edge coverage as its RGB channels.
                if data[idx + 3] != 255 {
                    let dst = data[idx + 3] as f32;
                    data[idx + 3] = (dst + (255. - dst) * coverage).round() as u8;
                }
                let pixel = &mut data[idx..idx + 3];
                if coverage < 1. && !inset {
                    // Offset the shadow along the normal, fading to zero on vertical edges.
                    let ny = if corner {
                        qy / dist
                    } else if qy > qx {
                        1.
                    } else {
                        0.
                    };
                    let shadow = smooth(1. + depth / pad + dy.signum() * ny * 0.23);
                    let strength = if popup {
                        0.32
                    } else if t.liquid {
                        0.085
                    } else {
                        0.16
                    };
                    for c in pixel.iter_mut() {
                        *c =
                            (*c as f32 * (1. - strength * shadow * shadow * (1. - coverage))) as u8;
                    }
                }
                if coverage <= 0. {
                    continue;
                }
                let u = dx / r.w + 0.5;
                if t.liquid {
                    let light_spot = if let Some((lx, ly, fade)) = lens.reflection {
                        let d = ((lx - dx).powi(2) + (ly - dy).powi(2)) / 1400.;
                        fade / (1. + d).powi(2)
                    } else {
                        0.
                    };

                    // Interior pixels have unit coverage and no lens shift,
                    // edge highlight, shading or caustic. The cursor reflection
                    // and adaptive contrast still apply across the whole face.
                    let (bg, caustic, white, shade) = if depth >= lens.band
                        && depth >= 0.82 + 0.5 / s
                    {
                        let bg = frost.at((x - x0) as f32, (y - y0) as f32);
                        (bg, 0., light * (lift + 0.057 * light_spot), 0.)
                    } else {
                        let bend = smooth(1. - depth / lens.band);
                        let (nx, ny) = if corner {
                            (qx * dx.signum() / dist, qy * dy.signum() / dist)
                        } else if qx > qy {
                            (dx.signum(), 0.)
                        } else {
                            (0., dy.signum())
                        };
                        // Sample the undrawn frame. Fade displacement well before
                        // the centerline, including on small switch thumbs.
                        // Strengthen the bend near the rim. Keep the samples within
                        // the visible backdrop even when a panel slides off screen.
                        let shift = lens.band * s * 1.76 * bend_scale * bend.powi(2);
                        let bx = ((x - x0) as f32 - nx * shift).clamp(0., (x1 - x0 - 1) as f32);
                        let by = ((y - y0) as f32 - ny * shift).clamp(0., (y1 - y0 - 1) as f32);
                        let bg = frost.at(bx, by);
                        // The compressed light just inside the rim carries the
                        // color of the backdrop instead of a white bevel.
                        let focus = 4. * bend * (1. - bend);
                        let caustic = focus.powi(3) * if solid { 0.045 } else { 0.21 };

                        // Reflections sit on the curvature, leaving most of each
                        // flat edge transparent. A second softer lobe catches light
                        // from the far side of the glass.
                        let side = -0.61 * nx - 0.79 * ny;
                        let near = smooth(side).powi(7) * (1. - 0.65 * u);
                        let far = smooth(-side).powi(7) * (0.25 + 0.58 * u);
                        let spec = near + far;
                        let edge = smooth((0.82 - depth) * s + 0.5);
                        let reflection = edge * (0.068 + 0.68 * spec + 0.30 * light_spot)
                            + bend.powi(4) * (0.016 + 0.15 * spec + 0.075 * light_spot);
                        // A well catches light on its inside lower lip. On a
                        // raised lens the key light grazes the upper shoulder.
                        let lower = ny.max(0.);
                        let upper = (-ny).max(0.);
                        let (highlight, occlusion) = if inset {
                            (
                                reflection * (0.24 + 0.44 * lower)
                                    + lower * (0.078 * edge + 0.025 * focus),
                                upper * bend.powi(2) * 0.32,
                            )
                        } else {
                            (
                                reflection + upper * bend.powi(2) * 0.046 * (1. - u),
                                lower * focus * if solid { 0.042 } else { 0.075 },
                            )
                        };
                        let white = smooth(highlight + light * (lift + 0.057 * light_spot));
                        let shade = occlusion + if dark { 0. } else { 0.09 * edge + 0.04 * bend };
                        (bg, caustic, white, shade)
                    };
                    let luminance = bg[0] * 0.22 + bg[1] * 0.70 + bg[2] * 0.08;
                    // Preserve contrast when bright details pass under menus.
                    let protect = if dark {
                        smooth((luminance - 50.) / 100.)
                    } else {
                        smooth((200. - luminance) / 130.)
                    };
                    let opacity = lens.body + (1. - lens.body) * 0.78 * protect;
                    for c in 0..3 {
                        let transmitted = (bg[c] + (bg[c] - luminance) * 0.44)
                            * (1. + caustic * (1. - luminance / 255.));
                        let base = transmitted * (1. - opacity) + color[c] * opacity;
                        let lit = (base * (1. - shade)) * (1. - white) + 255. * white;
                        pixel[c] = (pixel[c] as f32 * (1. - coverage) + lit * coverage + 0.5) as u8;
                    }
                    continue;
                }
                let bg = frost.at((x - x0) as f32, (y - y0) as f32);
                // The grazing light is brightest on opposite corners. No
                // moving highlights or changes to press and selection timing.
                let rim = 1. - smooth((depth - 1.) * s + 0.5);
                let diagonal = 1. - 0.68 * u - 0.32 * v;
                let spec = diagonal.powi(4) + 0.62 * (1. - diagonal).powi(5);
                let glint = if inset {
                    0.11 + 0.26 * spec
                } else {
                    0.13 + 0.54 * spec
                };
                let haze = if inset {
                    0.012 + 0.027 * v
                } else {
                    0.028 + 0.065 * (1. - v).powi(2) + 0.045 * spec
                };
                let tint = if solid {
                    0.
                } else if inset {
                    0.028
                } else {
                    0.055
                };
                let white = smooth((haze * light + rim * glint) * if solid { 0.69 } else { 1. });
                let shade = if dark { 0. } else { rim * 0.16 * (1. - spec) };
                for c in 0..3 {
                    let base = bg[c] * (1. - opacity) + color[c] * opacity;
                    let tinted = base * (1. - tint) + accent[c] * tint;
                    let lit = tinted * (1. - white - shade) + 255. * white;
                    pixel[c] = (pixel[c] as f32 * (1. - coverage) + lit * coverage + 0.5) as u8;
                }
            }
        }
        if let Some((key, before)) = memo {
            let after = key.capture(data);
            self.fonts.1.lock().unwrap().insert(SurfaceTile {
                key,
                grid: frost.pixels,
                before,
                after,
            });
        }
    }
}

impl crate::Fonts {
    /// Bytes retained by the reusable material tiles, excluding bookkeeping.
    pub fn cached_material_bytes(&self) -> usize {
        self.1.lock().unwrap().bytes
    }
    /// Release cached backdrop pixels, for example when closing a document.
    pub fn clear_material_cache(&self) {
        *self.1.lock().unwrap() = TileCache::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{rect, rgb, Fonts, Surface};

    fn frame(fonts: &Fonts, accent: Ink, scale: f32, offset: f32, pointer: bool) -> Surface {
        let t = Theme {
            glass: true,
            liquid: true,
            reflection: pointer.then_some((65., 40.)),
            ..Default::default()
        };
        let mut pixels = Surface::new(280, 160).unwrap();
        pixels.fill(rgb(t.paper));
        let mut p = Canvas {
            scale,
            fonts,
            pixels: &mut pixels,
        };
        p.round(rect(12., 30., 35., 34.), 4., accent);
        p.surface(
            rect(37. + offset, 15., 94., 60.),
            12.,
            t.well,
            t,
            Layer::Button,
        );
        pixels
    }

    #[test]
    fn repeated_tiles_match_a_fresh_render_even_when_the_backdrop_changes() {
        let fonts = Fonts::default();
        for (c, s, x, pointer) in [
            (0xffffff, 1., 0., false),
            (0xffffff, 1., 0., false),
            (0x78aadd, 1., 0., false),
            (0x78aadd, 1., 0., true),
            (0x78aadd, 1., 0., false),
            (0xaabb77, 1.25, 0.5, false),
            (0xaabb77, 2., -42.5, false),
            (0xaabb77, 2., -42.5, false),
        ] {
            let actual = frame(&fonts, c, s, x, pointer);
            let fresh = frame(&Fonts::default(), c, s, x, pointer);
            assert!(actual.data() == fresh.data());
            assert!(fonts.cached_material_bytes() > 0);
        }
        fonts.clear_material_cache();
        assert_eq!(fonts.cached_material_bytes(), 0);
    }
}
