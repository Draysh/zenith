//! Shared high-DPI software drawing surface. Coordinates use logical pixels.
use ab_glyph::{point, Font, FontRef, ScaleFont, VariableFont};
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke, Transform,
};

pub type Ink = u32;
pub fn mix(a: Ink, b: Ink, t: f32) -> Ink {
    let t = t.clamp(0., 1.);
    let part =
        |n: u32| (((a >> n) & 255) as f32 * (1. - t) + ((b >> n) & 255) as f32 * t).round() as u32;
    part(16) << 16 | part(8) << 8 | part(0)
}
pub fn rgb(c: Ink) -> Color {
    Color::from_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, 255)
}

#[derive(Default, Debug, PartialEq, Clone, Copy)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}
impl Rect {
    pub fn cx(self) -> f32 {
        self.x + self.w / 2.
    }
    pub fn cy(self) -> f32 {
        self.y + self.h / 2.
    }
    pub fn right(self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(self) -> f32 {
        self.y + self.h
    }
    pub fn inset(self, d: f32) -> Self {
        rect(self.x + d, self.y + d, self.w - d * 2., self.h - d * 2.)
    }
    pub fn shift(self, x: f32, y: f32) -> Self {
        rect(self.x + x, self.y + y, self.w, self.h)
    }
    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
}
pub(crate) fn path(r: Rect, radius: f32) -> Path {
    let mut p = PathBuilder::with_capacity(10, 17);
    append_round(&mut p, r, radius);
    p.finish().unwrap()
}
fn append_round(p: &mut PathBuilder, r: Rect, radius: f32) {
    let a = radius.min(r.w / 2.).min(r.h / 2.).max(0.);
    let b = a * 0.447715;
    let (x, y, u, v) = (r.x, r.y, r.right(), r.bottom());
    p.move_to(x + a, y);
    p.line_to(u - a, y);
    p.cubic_to(u - b, y, u, y + b, u, y + a);
    p.line_to(u, v - a);
    p.cubic_to(u, v - b, u - b, v, u - a, v);
    p.line_to(x + a, v);
    p.cubic_to(x + b, v, x, v - b, x, v - a);
    p.line_to(x, y + a);
    p.cubic_to(x, y + b, x + b, y, x + a, y);
    p.close();
}
#[derive(Clone, Copy)]
pub enum FontStyle {
    Body,
    Label,
    Display,
}
#[path = "shaping.rs"]
mod shaping;
use shaping::Line;

struct Face {
    raster: FontRef<'static>,
    shape: swash::FontRef<'static>,
}
impl Face {
    fn new(data: &'static [u8]) -> Option<Self> {
        Some(Self {
            raster: FontRef::try_from_slice(data).ok()?,
            shape: swash::FontRef::from_index(data, 0)?,
        })
    }
}
pub struct Fonts(
    Vec<Face>,
    pub(crate) std::sync::Mutex<crate::glass::TileCache>,
    bool,
);
impl Default for Fonts {
    fn default() -> Self {
        let mut display = Face::new(include_bytes!("../assets/SpaceGrotesk-VF.ttf")).unwrap();
        display.raster.set_variation(b"wght", 655.);
        Self(
            vec![
                Face::new(include_bytes!("../assets/Outfit-Regular.ttf")).unwrap(),
                Face::new(include_bytes!("../assets/Outfit-SemiBold.ttf")).unwrap(),
                display,
            ],
            Default::default(),
            false,
        )
    }
}
impl Fonts {
    /// Opt this renderer into painting glass controls as independent overlays.
    /// Set once before constructing canvases for an isolated host. Implicit
    /// [`Canvas::surface`] calls then use translucency without sampling the
    /// destination. Solid themes and explicit [`Canvas::host_surface`] calls
    /// keep their own policies. The default is full-frame composition.
    pub fn set_isolated_surfaces(&mut self, isolated: bool) {
        if self.2 != isolated {
            self.clear_material_cache();
            self.2 = isolated;
        }
    }

    pub(crate) fn isolated_surfaces(&self) -> bool {
        self.2
    }

    /// Add a host-supplied OpenType fallback for scripts beyond the bundled fonts.
    /// Use the same embedded font bytes on both targets for matching output.
    pub fn add_fallback(&mut self, data: &'static [u8]) -> bool {
        let Some(face) = Face::new(data) else {
            return false;
        };
        self.0.push(face);
        true
    }
}
pub struct Canvas<'a> {
    pub pixels: &'a mut Pixmap,
    pub scale: f32,
    pub fonts: &'a Fonts,
}
impl Canvas<'_> {
    fn transform(&self) -> Transform {
        Transform::from_scale(self.scale, self.scale)
    }
    pub fn round(&mut self, r: Rect, radius: f32, c: Ink) {
        if r.w <= 0. || r.h <= 0. {
            return;
        }
        self.fill_path(path(r, radius), c);
    }
    fn fill_path(&mut self, path: Path, c: Ink) -> PathBuilder {
        // Transform our owned path in place. Passing a non-identity transform
        // to tiny-skia would make a second copy on high-DPI displays.
        let Some(path) = path.transform(self.transform()) else {
            return PathBuilder::new();
        };
        let mut paint = Paint::default();
        paint.set_color(rgb(c));
        self.pixels.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
        path.clear()
    }
    /// Share a rasterization pass across same-color waveform bars or ticks.
    /// Keep separate passes for clipped shapes and shared antialias pixels.
    pub(crate) fn round_bars(&mut self, radius: f32, bars: impl Iterator<Item = (Rect, Ink)>) {
        let scale = self.scale;
        // tiny-skia switches AA modes above 8191 device pixels.
        let width = self.pixels.width().min(8191) as f32;
        let height = self.pixels.height().min(8191) as f32;
        let inside = |r: Rect| {
            r.x >= 0. && r.y >= 0. && r.right() * scale <= width && r.bottom() * scale <= height
        };
        // Three contours share rasterizer scratch space while keeping the edge sort small.
        const GROUP: usize = 3;
        let mut batch = PathBuilder::with_capacity(GROUP * 10, GROUP * 17);
        let mut bars = bars.filter(|(r, _)| r.w > 0. && r.h > 0.).peekable();
        while let Some((r, c)) = bars.next() {
            append_round(&mut batch, r, radius);
            if batch.len() < GROUP * 10
                && inside(r)
                && bars.peek().is_some_and(|&(next, color)| {
                    color == c && inside(next) && next.x * scale >= (r.right() * scale).ceil()
                })
            {
                continue;
            }
            batch = self.fill_path(batch.finish().unwrap(), c);
        }
    }
    pub fn dot(&mut self, x: f32, y: f32, r: f32, c: Ink) {
        self.round(rect(x - r, y - r, r * 2., r * 2.), r, c)
    }
    fn stroke(&mut self, p: &Path, width: f32, c: Ink) {
        let mut paint = Paint::default();
        paint.set_color(rgb(c));
        self.pixels.stroke_path(
            p,
            &paint,
            &Stroke {
                width,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Default::default()
            },
            self.transform(),
            None,
        )
    }
    pub fn ring(&mut self, r: Rect, radius: f32, width: f32, c: Ink) {
        self.stroke(&path(r, radius), width, c)
    }
    pub fn line(&mut self, pts: &[(f32, f32)], width: f32, c: Ink) {
        let mut p = PathBuilder::new();
        p.move_to(pts[0].0, pts[0].1);
        for &(x, y) in &pts[1..] {
            p.line_to(x, y)
        }
        if let Some(p) = p.finish() {
            self.stroke(&p, width, c)
        }
    }
    pub fn width(&self, text: &str, size: f32, style: FontStyle) -> f32 {
        if !text.is_ascii() {
            return self.fonts.shape(text, size, style).width;
        }
        let f = &self.fonts.0[style as usize].raster;
        let font = f.as_scaled(size * f.height_unscaled() / f.units_per_em().unwrap());
        text.chars()
            .map(|ch| font.h_advance(font.glyph_id(ch)) + spacing(size, style))
            .sum()
    }
    /// Left aligned, vertically centered on the capital letters.
    pub fn text(&mut self, text: &str, x: f32, y: f32, size: f32, style: FontStyle, c: Ink) -> f32 {
        if !text.is_ascii() {
            let line = self.fonts.shape(text, size, style);
            self.draw_run(&line, x, y, size, c, 0.0..f32::INFINITY);
            return x + line.width;
        }
        // Keep the original tracking and fast path for static ASCII labels.
        let f = &self.fonts.0[style as usize].raster;
        let s = self.scale;
        let font = f.as_scaled(size * s * f.height_unscaled() / f.units_per_em().unwrap());
        let mut pen = x * s;
        let base = (y * s + size * s * 0.346).round();
        let glyphs = text.chars().map(|ch| {
            let mut g = font.scaled_glyph(ch);
            g.position = point(pen, base);
            pen += font.h_advance(g.id) + spacing(size, style) * s;
            (f, g)
        });
        draw_glyphs(self.pixels, glyphs, c, 0..i32::MAX);
        pen / s
    }
    pub(crate) fn edit_line(&self, text: &str, size: f32) -> Line {
        self.fonts.shape(text, size, FontStyle::Body)
    }
    pub(crate) fn draw_run(
        &mut self,
        line: &Line,
        x: f32,
        y: f32,
        size: f32,
        c: Ink,
        clip: std::ops::Range<f32>,
    ) {
        let s = self.scale;
        let base = (y * s + size * s * 0.346).round();
        let glyphs = line.glyphs.iter().map(|g| {
            let f = &self.fonts.0[g.face].raster;
            let scale = size * s * f.height_unscaled() / f.units_per_em().unwrap();
            (
                f,
                ab_glyph::GlyphId(g.id)
                    .with_scale_and_position(scale, point((x + g.x) * s, base - g.y * s)),
            )
        });
        draw_glyphs(
            self.pixels,
            glyphs,
            c,
            (clip.start * s).round() as i32..(clip.end * s).round() as i32,
        );
    }
    pub fn center(&mut self, text: &str, r: Rect, size: f32, style: FontStyle, c: Ink) {
        self.text(
            text,
            r.cx() - self.width(text, size, style) / 2.,
            r.cy(),
            size,
            style,
            c,
        );
    }
}
fn spacing(size: f32, style: FontStyle) -> f32 {
    match style {
        FontStyle::Display => -0.058 * size,
        FontStyle::Label => -0.018 * size,
        FontStyle::Body => -0.012 * size,
    }
}

fn draw_glyphs<'a>(
    pixels: &mut Pixmap,
    glyphs: impl Iterator<Item = (&'a FontRef<'static>, ab_glyph::Glyph)>,
    c: Ink,
    clip: std::ops::Range<i32>,
) {
    let (w, h) = (pixels.width() as i32, pixels.height() as i32);
    let buf = pixels.data_mut();
    let channels = [(c >> 16) as u8, (c >> 8) as u8, c as u8];
    for (f, g) in glyphs {
        if let Some(o) = f.outline_glyph(g) {
            let b = o.px_bounds();
            o.draw(|i, j, alpha| {
                let x = b.min.x as i32 + i as i32;
                let y = b.min.y as i32 + j as i32;
                if clip.contains(&x) && x >= 0 && x < w && y >= 0 && y < h {
                    let offset = ((y * w + x) * 4) as usize;
                    // Preserve glyph coverage when the canvas is a transparent overlay.
                    let dst = buf[offset + 3] as f32;
                    buf[offset + 3] = (dst + (255. - dst) * alpha).round() as u8;
                    for n in 0..3 {
                        let v = buf[offset + n] as f32;
                        buf[offset + n] = (v + (channels[n] as f32 - v) * alpha).round() as u8;
                    }
                }
            });
        }
    }
}

#[test]
fn batched_bars_match_individual_antialiasing() {
    let fonts = Fonts::default();
    for scale in [0.5, 1., 1.25, 1.5, 2., 3.] {
        for pitch in [1.4, 3.01, 4.] {
            let bars = (0..55).map(|i| {
                let h = 2. + ((i * 13) % 31) as f32 * 0.75;
                let r = rect(i as f32 * pitch - 1.3, 12. - h * 0.5, 2., h);
                (r, if i < 21 { 0xaaaaff } else { 0x445566 })
            });
            let mut reference = Pixmap::new(200, 80).unwrap();
            reference.fill(Color::from_rgba8(47, 21, 65, 123));
            let mut batched = reference.clone();
            let mut canvas = Canvas {
                pixels: &mut reference,
                scale,
                fonts: &fonts,
            };
            for (r, c) in bars.clone() {
                canvas.round(r, 1., c);
            }
            canvas.pixels = &mut batched;
            canvas.round_bars(1., bars);
            assert!(
                reference.data() == batched.data(),
                "scale={scale}, pitch={pitch}"
            );
        }
    }
}
