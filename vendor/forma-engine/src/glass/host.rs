//! A host can draw one face without granting access to its window or video.
use super::{Canvas, Ink, Layer, Rect, Theme};
use crate::Surface;

/// How the host wants a surface composited.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SurfaceMode {
    /// Opaque fill. Anti-aliased edges still follow the requested shape.
    #[default]
    Solid,
    /// Alpha-composited optics without any refraction or background sampling.
    Translucent,
    /// Apply the liquid lens to an explicitly supplied snapshot.
    Refractive,
}

/// A borrowed, opaque sRGB snapshot, usually a crop of the host's static art.
/// No window capture or live media sampling is performed by Forma.
#[derive(Clone, Copy)]
pub struct Backdrop<'a> {
    /// A snapshot separate from the drawing destination.
    pub pixels: &'a Surface,
    /// Entire snapshot in logical coordinates of the destination canvas.
    /// Include a margin around the face for blur. Samples outside the crop
    /// clamp to its edges. The crop must cover the visible face.
    pub bounds: Rect,
    /// Source pixels per logical pixel, independent of the canvas scale.
    /// Each physical dimension is the corresponding logical extent times
    /// this scale, rounded to the nearest pixel or up for an enclosing crop.
    pub scale: f32,
    /// Bump when replacing the snapshot. The sampled colors are checked too.
    /// Clear the font resource's material cache when retiring sensitive art.
    pub revision: u64,
}

/// Explicit policy for a host-composited face. The default is opaque.
#[derive(Clone, Copy, Default)]
pub struct HostMaterial<'a> {
    pub mode: SurfaceMode,
    pub backdrop: Option<Backdrop<'a>>,
    /// Takes priority over the requested mode, independent of reduced motion.
    pub reduced_transparency: bool,
}

pub(super) enum Source<'a> {
    Frame { moving: bool },
    Translucent,
    Snapshot(Backdrop<'a>),
}

fn valid(r: Rect) -> bool {
    r.w > 0.
        && r.h > 0.
        && r.x.is_finite()
        && r.y.is_finite()
        && r.right().is_finite()
        && r.bottom().is_finite()
}

impl Backdrop<'_> {
    fn covers(self, p: &Canvas, r: Rect) -> bool {
        let b = self.bounds;
        let fits = |extent: f32, pixels: u32| {
            let n = extent * self.scale;
            n.round() == pixels as f32 || n.ceil() == pixels as f32
        };
        valid(b)
            && self.scale.is_finite()
            && self.scale > 0.
            && fits(b.w, self.pixels.width())
            && fits(b.h, self.pixels.height())
            && b.x <= r.x.max(0.)
            && b.y <= r.y.max(0.)
            && b.right() >= r.right().min(p.pixels.width() as f32 / p.scale)
            && b.bottom() >= r.bottom().min(p.pixels.height() as f32 / p.scale)
    }

    /// Map destination pixel centers to the supplied crop, never the canvas.
    pub(super) fn sample(self, x: i32, y: i32, scale: f32) -> Option<[u8; 3]> {
        let index = |i: i32, offset: f32, size: u32| {
            ((((i as f32 + 0.5) / scale - offset) * self.scale) as u32).min(size - 1)
        };
        let sx = index(x, self.bounds.x, self.pixels.width());
        let sy = index(y, self.bounds.y, self.pixels.height());
        let at = (sy as usize * self.pixels.width() as usize + sx as usize) * 4;
        let data = self.pixels.data();
        // Transparent samples are missing information. Do not bend the
        // premultiplied black of a transparent overlay into the face.
        (data[at + 3] == 255).then(|| [data[at], data[at + 1], data[at + 2]])
    }
}

impl Canvas<'_> {
    /// Draw a host-composited face and return the effective mode. The policy
    /// replaces the theme's glass flags. Optics, shape and tint still apply.
    /// A missing, uncovered, malformed or non-opaque sample falls back to
    /// translucency. Only an explicit snapshot can enable refraction here.
    pub fn host_surface(
        &mut self,
        r: Rect,
        radius: f32,
        ink: Ink,
        t: Theme,
        layer: Layer,
        material: HostMaterial<'_>,
    ) -> SurfaceMode {
        if !valid(r)
            || !radius.is_finite()
            || !self.scale.is_finite()
            || self.scale <= 0.
            || self.scale > i32::MAX as f32 / 128.
        {
            return SurfaceMode::Solid;
        }
        let radius = radius.max(0.);
        if material.reduced_transparency || material.mode == SurfaceMode::Solid {
            self.round(r, radius, ink);
            return SurfaceMode::Solid;
        }
        let source = match (material.mode, material.backdrop) {
            (SurfaceMode::Refractive, Some(b)) if b.covers(self, r) => Source::Snapshot(b),
            _ => Source::Translucent,
        };
        self.glass_surface(r, radius, ink, t, layer, source)
    }
}
