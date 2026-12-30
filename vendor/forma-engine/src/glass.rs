//! A material pass over the existing rounded paths. All dimensions are logical
//! pixels. Full-frame rendering uses lower controls as its backdrop. A host
//! drawing an isolated control can opt into an explicit snapshot instead.
use crate::{Canvas, Ink, Optics, Rect, Theme};
mod host;
use host::Source;
pub use host::{Backdrop, HostMaterial, SurfaceMode};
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
    fn sample(
        x: i32,
        y: i32,
        w: usize,
        h: usize,
        pitch: usize,
        read: impl Fn(i32, i32) -> Option<[u8; 3]>,
    ) -> Option<Self> {
        let stride = w.div_ceil(pitch) + 4;
        let rows = h.div_ceil(pitch) + 4;
        let mut pixels = vec![[0.; 3]; stride * rows];
        for j in 0..rows {
            for i in 0..stride {
                let mut sum = [0.; 3];
                for b in 0..3 {
                    let sy = y + (j as i32 - 1) * pitch as i32 + (b - 1) * pitch as i32 / 3;
                    for a in 0..3 {
                        let sx = x + (i as i32 - 1) * pitch as i32 + (a - 1) * pitch as i32 / 3;
                        let sample = read(sx, sy)?;
                        for c in 0..3 {
                            sum[c] += sample[c] as f32 / 9.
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
        Some(Self {
            pixels,
            stride,
            pitch: pitch as f32,
        })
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
    revision: Option<u64>,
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
    fn capture(&self, data: &[u8], bytes: &mut Vec<u8>) {
        let [_, _, w, h] = self.bounds;
        bytes.clear();
        bytes.reserve_exact(w as usize * h as usize * 4);
        for row in self.rows() {
            bytes.extend_from_slice(&data[row]);
        }
    }
}
enum Lookup {
    Hit,
    Repaint { before: Vec<u8>, after: Vec<u8> },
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

/// Retained material pixels and activity across canvases sharing one [`crate::Fonts`].
/// Counts are cumulative for the resource's lifetime, even after clearing tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct MaterialCacheStats {
    /// Allocated bytes in retained grids and before/after images, excluding metadata.
    pub bytes: usize,
    pub byte_limit: usize,
    pub tiles: usize,
    /// Reused after an exact check of the underlying pixels and the blur grid.
    pub hits: u64,
    /// Eligible lookups that needed a new render, including invalidations.
    pub misses: u64,
    /// Matching keys whose underlying pixels or sampled colors changed.
    pub invalidations: u64,
    /// Least-recently-used tiles dropped for the byte or tile limits.
    pub evictions: u64,
}

pub(crate) struct TileCache {
    recent: std::collections::VecDeque<SurfaceTile>,
    bytes: usize,
    byte_limit: usize,
    hits: u64,
    misses: u64,
    invalidations: u64,
    evictions: u64,
}
impl Default for TileCache {
    fn default() -> Self {
        Self {
            recent: Default::default(),
            bytes: 0,
            byte_limit: 8 * 1024 * 1024,
            hits: 0,
            misses: 0,
            invalidations: 0,
            evictions: 0,
        }
    }
}
impl TileCache {
    fn reuse(&mut self, key: &Key, grid: &[Rgb], data: &mut [u8]) -> Lookup {
        let Some(i) = self.recent.iter().position(|t| t.key == *key) else {
            self.misses += 1;
            return Lookup::Repaint {
                before: Vec::new(),
                after: Vec::new(),
            };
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
            self.misses += 1;
            self.invalidations += 1;
            // Animated backdrops can invalidate a stationary control every
            // frame. Its bounds still match, so refill both images in place.
            return Lookup::Repaint {
                before: tile.before,
                after: tile.after,
            };
        }
        for (row, source) in key.rows().zip(tile.after.chunks_exact(stride)) {
            data[row].copy_from_slice(source);
        }
        self.recent.push_front(tile);
        self.hits += 1;
        Lookup::Hit
    }
    fn insert(&mut self, tile: SurfaceTile) {
        // The host may have tightened the budget while this face was drawing.
        if tile.bytes() > self.byte_limit {
            return;
        }
        self.bytes += tile.bytes();
        self.recent.push_front(tile);
        self.trim();
    }
    fn trim(&mut self) {
        while self.bytes > self.byte_limit || self.recent.len() > 64 {
            self.bytes -= self.recent.pop_back().unwrap().bytes();
            self.evictions += 1;
        }
    }
}

impl Canvas<'_> {
    /// Catch a little light on opposite lips as the lens tilts. The caller
    /// supplies the existing control's motion pose, so reversal retraces the
    /// arc exactly. Paint after the cached face and before any icon or text.
    pub(crate) fn glass_catch(&mut self, r: Rect, radius: f32, t: Theme, progress: f32) {
        if !t.glass || !t.liquid || !t.design.playful || !(progress > 0. && progress < 1.) {
            return;
        }
        let s = self.scale;
        if !(r.w >= 8. && r.h >= 8. && s > 0.) {
            return;
        }
        let rad = radius.clamp(0., r.w.min(r.h) * 0.5);
        let reach = (r.h * 0.7).min(r.w * 0.32).min(28.);
        let offset = (progress - 0.5) * (r.w - rad * 1.25).min(96.);
        let envelope = 4. * progress * (1. - progress);
        let width = self.pixels.width() as usize;
        let height = self.pixels.height() as usize;
        let pixels = self.pixels.data_mut();
        let tint = channels(t.accent).map(|c| 0.78 + 0.22 * c / 255.);
        // Only visit two small arcs. No new blur pass and no backdrop read.
        for (sign, intensity) in [(-1., 0.39), (1., 0.24)] {
            let center = r.cx() - sign * offset;
            let start = ((center - reach).max(r.x) * s).floor() as usize;
            let end = ((center + reach).min(r.right()) * s).ceil() as usize;
            for x in start..end.min(width) {
                let px = (x as f32 + 0.5) / s;
                let q = ((px - r.cx()).abs() + rad - r.w * 0.5).max(0.);
                if q > rad {
                    continue;
                }
                let arc = (rad * rad - q * q).sqrt();
                let half = r.h * 0.5 - rad + arc;
                let lip = r.cy() + sign * half;
                let dx = (px - center) / reach;
                let focus = (1. - dx * dx).max(0.).powi(3) * envelope * intensity;
                let y0 = ((lip - 3.5) * s).floor() as usize;
                let y1 = ((lip + 3.5) * s).ceil() as usize;
                for y in y0..y1.min(height) {
                    let depth = sign * (lip - (y as f32 + 0.5) / s);
                    if !(0.0..half.min(3.5)).contains(&depth) {
                        continue;
                    }
                    let k = focus * (1. - depth / 3.5).powi(2) * (depth * s + 0.5).min(1.);
                    let i = (y * width + x) * 4;
                    let alpha = pixels[i + 3] as f32;
                    for c in 0..3 {
                        let base = pixels[i + c] as f32;
                        pixels[i + c] = (base + (tint[c] * alpha - base) * k).round() as u8;
                    }
                }
            }
        }
    }

    /// Glass uses the same face and corner radius as the solid theme.
    pub fn surface(&mut self, r: Rect, radius: f32, ink: Ink, t: Theme, layer: Layer) {
        self.moving_surface(r, radius, ink, t, layer, false);
    }

    /// Intermediate spring poses almost never repeat. Draw the same optics
    /// without displacing reusable tiles or copying the face into the cache.
    pub(crate) fn moving_surface(
        &mut self,
        r: Rect,
        radius: f32,
        ink: Ink,
        t: Theme,
        layer: Layer,
        moving: bool,
    ) {
        if !t.glass {
            self.round(r, radius, ink);
            return;
        }
        if r.w <= 0. || r.h <= 0. {
            return;
        }
        let source = if self.fonts.isolated_surfaces() {
            Source::Translucent
        } else {
            Source::Frame { moving }
        };
        self.glass_surface(r, radius, ink, t, layer, source);
    }

    fn glass_surface(
        &mut self,
        r: Rect,
        radius: f32,
        ink: Ink,
        mut t: Theme,
        layer: Layer,
        source: Source<'_>,
    ) -> SurfaceMode {
        let moving = matches!(source, Source::Frame { moving: true });
        let revision = match source {
            Source::Frame { .. } => None,
            Source::Snapshot(b) => {
                t.liquid = true;
                Some(b.revision)
            }
            Source::Translucent => {
                t.liquid = false;
                None
            }
        };
        let mut mode = if t.liquid {
            SurfaceMode::Refractive
        } else {
            SurfaceMode::Translucent
        };
        let s = self.scale;
        let dark = t.dark();
        let popup = layer == Layer::Popup;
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
            return mode;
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
        let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
        let frost = match source {
            Source::Frame { .. } => {
                let data = self.pixels.data();
                Frost::sample(x0, y0, w, h, pitch, |x, y| {
                    let sx = x.clamp(0, width - 1);
                    let sy = y.clamp(0, height - 1);
                    let at = (sy as usize * width as usize + sx as usize) * 4;
                    Some([data[at], data[at + 1], data[at + 2]])
                })
            }
            Source::Snapshot(b) => Frost::sample(x0, y0, w, h, pitch, |x, y| b.sample(x, y, s)),
            Source::Translucent => None,
        };
        if frost.is_none() {
            t.liquid = false;
            mode = SurfaceMode::Translucent;
        }
        let rad = radius.min(r.w * 0.5).min(r.h * 0.5);
        let lens = Lens::new(r, rad, t, layer);
        let data = self.pixels.data_mut();
        // Avoid retaining one-off large overlays or moving pointer highlights.
        let area = (x1 - x0) as usize * (y1 - y0) as usize;
        let limit = if layer == Layer::Button {
            720_000
        } else {
            160_000
        };
        let memo =
            if t.liquid && !moving && lens.reflection.is_none() && (1024..=limit).contains(&area) {
                let key = Key {
                    revision,
                    optics: t.design.optics,
                    geometry: [r.x, r.y, r.w, r.h, rad, s],
                    layer,
                    ink,
                    dark,
                    stride: width as usize,
                    bounds: [x0, y0, x1 - x0, y1 - y0],
                };
                let grid = &frost.as_ref().unwrap().pixels;
                let mut cache = self.fonts.1.lock().unwrap();
                // Skip both image copies for an over-budget face. In particular a
                // transient large panel must not evict the entire window's controls.
                if area * 8 + grid.capacity() * std::mem::size_of::<Rgb>() > cache.byte_limit {
                    None
                } else {
                    let Lookup::Repaint { mut before, after } = cache.reuse(&key, grid, data)
                    else {
                        return mode;
                    };
                    drop(cache);
                    key.capture(data, &mut before);
                    Some((key, before, after))
                }
            } else {
                None
            };
        let face = Face {
            r,
            rad,
            ink,
            t,
            layer,
            bounds: [x0, y0, x1, y1],
            width,
            s,
            pad,
            bend_scale,
            lens,
            frost: frost.as_ref(),
        };
        face.paint(data);
        if let Some((key, before, mut after)) = memo {
            key.capture(data, &mut after);
            self.fonts.1.lock().unwrap().insert(SurfaceTile {
                key,
                grid: frost.unwrap().pixels,
                before,
                after,
            });
        }
        mode
    }
}

struct Face<'a> {
    r: Rect,
    rad: f32,
    ink: Ink,
    t: Theme,
    layer: Layer,
    bounds: [i32; 4],
    width: i32,
    s: f32,
    pad: f32,
    bend_scale: f32,
    lens: Lens,
    frost: Option<&'a Frost>,
}
impl Face<'_> {
    fn dx(&self, x: i32) -> f32 {
        (x as f32 + 0.5) / self.s - self.r.cx()
    }
    fn qx(&self, dx: f32) -> f32 {
        dx.abs() - self.r.w * 0.5 + self.rad
    }
    fn paint(&self, data: &mut [u8]) {
        let [x0, _, x1, _] = self.bounds;
        if !self.t.liquid || self.r.w <= self.r.h {
            return self.paint_span::<false>(data, x0..x1);
        }
        // A wide face has a central strip whose closest edge is always horizontal.
        // Use the same signed distances as the shader so ties, fractional scales
        // and clipped controls keep their exact normals.
        let mut left = x0;
        let mut right = x1;
        let min_qy = self.rad - self.r.h * 0.5;
        while left < x1 && self.qx(self.dx(left)) >= min_qy {
            left += 1;
        }
        while right > left && self.qx(self.dx(right - 1)) >= min_qy {
            right -= 1;
        }
        self.paint_span::<false>(data, x0..left);
        self.paint_span::<true>(data, left..right);
        self.paint_span::<false>(data, right..x1);
    }
    fn paint_span<const STRAIGHT: bool>(&self, data: &mut [u8], columns: std::ops::Range<i32>) {
        if columns.is_empty() {
            return;
        }
        let [x0, y0, x1, y1] = self.bounds;
        let (r, rad, s) = (self.r, self.rad, self.s);
        let (t, layer) = (self.t, self.layer);
        let (lens, frost) = (&self.lens, self.frost);
        let liquid = STRAIGHT || t.liquid;
        let dark = t.dark();
        let popup = layer == Layer::Popup;
        let solid = layer == Layer::Solid;
        let inset = layer == Layer::Field;
        let color = channels(self.ink);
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
        let smooth = |n: f32| n.clamp(0., 1.);
        for y in y0..y1 {
            let dy = (y as f32 + 0.5) / s - r.cy();
            let qy = dy.abs() - r.h * 0.5 + rad;
            let v = dy / r.h + 0.5;
            for x in columns.clone() {
                let dx = self.dx(x);
                // In the central strip the vertical edges cannot win the
                // distance test. This makes depth and refraction row constants.
                let qx = if STRAIGHT {
                    f32::NEG_INFINITY
                } else {
                    self.qx(dx)
                };
                let corner = qx > 0. && qy > 0.;
                let dist = if corner {
                    (qx * qx + qy * qy).sqrt()
                } else {
                    qx.max(qy)
                };
                let depth = rad - dist;
                let coverage = smooth(depth * s + 0.5);
                let idx = (y as usize * self.width as usize + x as usize) * 4;
                // Composite the lens with the same edge coverage as its RGB channels.
                if frost.is_some() && data[idx + 3] != 255 {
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
                    let shadow = smooth(1. + depth / self.pad + dy.signum() * ny * 0.23);
                    let strength = if popup {
                        0.32
                    } else if liquid {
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
                if liquid {
                    let frost = frost.unwrap();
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
                        let shift = lens.band * s * 1.76 * self.bend_scale * bend.powi(2);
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
                let Some(frost) = &frost else {
                    // Preserve the host's alpha. Treat tint, white and shade
                    // as layers of light over the same premultiplied face.
                    let keep = (1. - opacity) * (1. - tint) * (1. - white - shade);
                    let alpha = coverage * (1. - keep);
                    for c in 0..3 {
                        let tinted = color[c] * opacity * (1. - tint) + accent[c] * tint;
                        let lit = tinted * (1. - white - shade) + 255. * white;
                        pixel[c] = (pixel[c] as f32 * (1. - alpha) + lit * coverage + 0.5) as u8;
                    }
                    let dst = data[idx + 3] as f32;
                    data[idx + 3] = (dst + (255. - dst) * alpha).round() as u8;
                    continue;
                };
                let bg = frost.at((x - x0) as f32, (y - y0) as f32);
                for c in 0..3 {
                    let base = bg[c] * (1. - opacity) + color[c] * opacity;
                    let tinted = base * (1. - tint) + accent[c] * tint;
                    let lit = tinted * (1. - white - shade) + 255. * white;
                    pixel[c] = (pixel[c] as f32 * (1. - coverage) + lit * coverage + 0.5) as u8;
                }
            }
        }
    }
}

impl crate::Fonts {
    /// Cap the combined material cache of all canvases borrowing this resource.
    /// Share one Fonts per window for a window-wide limit. Defaults to 8 MiB,
    /// with a hard maximum of 64 tiles. Zero disables retention immediately.
    pub fn set_material_cache_limit(&self, bytes: usize) {
        let mut cache = self.1.lock().unwrap();
        cache.byte_limit = bytes;
        cache.trim();
    }
    /// Inspect reuse and retained storage. Moving reflections and over-budget
    /// surfaces bypass the cache and contribute no hits or misses.
    pub fn material_cache_stats(&self) -> MaterialCacheStats {
        let cache = self.1.lock().unwrap();
        MaterialCacheStats {
            bytes: cache.bytes,
            byte_limit: cache.byte_limit,
            tiles: cache.recent.len(),
            hits: cache.hits,
            misses: cache.misses,
            invalidations: cache.invalidations,
            evictions: cache.evictions,
        }
    }
    /// Bytes retained by the reusable material tiles, excluding bookkeeping.
    pub fn cached_material_bytes(&self) -> usize {
        self.1.lock().unwrap().bytes
    }
    /// Release cached backdrop pixels without resetting the budget or counters.
    pub fn clear_material_cache(&self) {
        let mut cache = self.1.lock().unwrap();
        cache.recent.clear();
        cache.bytes = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{rect, rgb, Fonts, Surface};

    #[test]
    fn straight_strips_match_the_full_lens_at_fractional_and_clipped_edges() {
        let grid = Frost::sample(0, 0, 216, 112, 5, |x, y| {
            Some([x as u8, (x + y) as u8, y as u8])
        });
        for (x, s) in [(12., 1.), (-19.25, 1.25), (38.5, 1.5), (-83.5, 2.)] {
            let r = rect(x, 12., 118., 36.);
            let t = Theme {
                glass: true,
                liquid: true,
                reflection: Some((r.cx(), r.y + 5.)),
                ..Theme::default()
            };
            for layer in [Layer::Button, Layer::Field, Layer::Solid, Layer::Popup] {
                let face = Face {
                    r,
                    rad: 14.,
                    ink: t.face,
                    t,
                    layer,
                    bounds: [0, 0, 216, 112],
                    width: 216,
                    s,
                    pad: 7.,
                    bend_scale: 1.,
                    lens: Lens::new(r, 14., t, layer),
                    frost: grid.as_ref(),
                };
                let mut reference = vec![96; 216 * 112 * 4];
                let mut strips = reference.clone();
                face.paint_span::<false>(&mut reference, 0..216);
                face.paint(&mut strips);
                assert!(reference == strips, "x={x}, scale={s}");
            }
        }
    }

    #[test]
    fn intermediate_faces_match_static_optics_and_leave_resting_tiles_alone() {
        let fonts = Fonts::default();
        let t = Theme {
            glass: true,
            liquid: true,
            ..Theme::default()
        };
        let render = |fonts: &Fonts, shift, moving| {
            let mut image = Surface::new(220, 100).unwrap();
            image.fill(rgb(t.paper));
            let mut p = Canvas {
                scale: 1.25,
                fonts,
                pixels: &mut image,
            };
            p.round(rect(6., 12., 70., 32.), 4., t.accent);
            p.moving_surface(
                rect(18. + shift, 14., 84., 44.),
                12.,
                t.face,
                t,
                Layer::Button,
                moving,
            );
            image
        };
        let still = render(&fonts, 0., false);
        let original = fonts.material_cache_stats();
        assert_eq!(original.tiles, 1);
        for i in 1..=12 {
            let x = i as f32 * 0.53;
            let reference = render(&Fonts::default(), x, false);
            assert!(reference.data() == render(&fonts, x, true).data());
        }
        assert_eq!(fonts.material_cache_stats(), original);
        assert!(still.data() == render(&fonts, 0., false).data());
        assert_eq!(fonts.material_cache_stats().hits, 1);
    }

    #[test]
    fn catch_retraces_the_lip_without_painting_the_label_or_retaining_new_tiles() {
        let mut fonts = Fonts::default();
        let liquid = Theme {
            glass: true,
            liquid: true,
            ..Theme::default()
        };
        let face = rect(16., 12., 88., 32.);
        for isolated in [false, true] {
            fonts.set_isolated_surfaces(isolated);
            for scale in [1., 1.25, 2.] {
                let mut image = Surface::new((120. * scale) as u32, (56. * scale) as u32).unwrap();
                if !isolated {
                    image.fill(rgb(liquid.paper));
                }
                Canvas {
                    scale,
                    fonts: &fonts,
                    pixels: &mut image,
                }
                .surface(face, 16., liquid.well, liquid, Layer::Button);
                let stats = fonts.material_cache_stats();
                let render = |t, progress| {
                    let mut pixels = image.clone();
                    Canvas {
                        scale,
                        fonts: &fonts,
                        pixels: &mut pixels,
                    }
                    .glass_catch(face, 16., t, progress);
                    pixels
                };
                for pose in [0., 1., -0.02, 1.1, f32::NAN] {
                    assert!(image.data() == render(liquid, pose).data());
                }
                let mut quiet = liquid;
                quiet.design.playful = false;
                for t in [
                    quiet,
                    Theme::default(),
                    Theme {
                        liquid: false,
                        ..liquid
                    },
                ] {
                    assert!(image.data() == render(t, 0.5).data());
                }
                let early = render(liquid, 0.25);
                let late = render(liquid, 0.75);
                assert!(early.data() == render(liquid, 0.25).data());
                for (pixels, left) in [(&early, true), (&late, false)] {
                    let mut top = 0;
                    let mut bottom = 0;
                    for (i, (&a, &b)) in image.pixels().iter().zip(pixels.pixels()).enumerate() {
                        assert_eq!(a.alpha(), b.alpha());
                        assert!(b.red().max(b.green()).max(b.blue()) <= b.alpha());
                        if a == b {
                            continue;
                        }
                        let x = (i % image.width() as usize) as f32 / scale;
                        let y = (i / image.width() as usize) as f32 / scale;
                        assert!(!face.inset(6.).contains(x, y));
                        if y < face.cy() {
                            top += i32::from((x < face.cx()) == left);
                        } else {
                            bottom += i32::from((x > face.cx()) == left);
                        }
                    }
                    assert!(top > 20 && bottom > 20);
                }
                assert_eq!(fonts.material_cache_stats(), stats);
            }
        }
    }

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
    fn changing_backdrops_reuse_image_buffers_without_reusing_old_pixels() {
        let fonts = Fonts::default();
        let buffers = || {
            let cache = fonts.1.lock().unwrap();
            let tile = cache.recent.front().unwrap();
            (tile.before.as_ptr(), tile.after.as_ptr())
        };
        let initial = frame(&fonts, 0xffffff, 1., 0., false);
        let images = buffers();
        for accent in [0x78aadd, 0xaabb77, 0x112233] {
            let actual = frame(&fonts, accent, 1., 0., false);
            assert_eq!(buffers(), images);
            assert!(actual.data() != initial.data());
            assert!(actual.data() == frame(&Fonts::default(), accent, 1., 0., false).data());
        }
        assert_eq!(fonts.material_cache_stats().invalidations, 3);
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
