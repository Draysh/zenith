//! All utility icons share an 18-unit master. The Rust host and website use
//! these same contours and motion matrices. Leave pixel illustrations in the
//! original renderer so their cells and expression survive at every scale.
use crate::{rgb, Canvas, Glyph, Ink};
use tiny_skia::{FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Stroke, Transform};

mod shapes;

/// A compact path vocabulary shared by the optical masters and transport morph.
#[derive(Default)]
struct Pen(PathBuilder);

impl Pen {
    fn line(&mut self, pts: &[(f32, f32)]) {
        self.0.move_to(pts[0].0, pts[0].1);
        for &(x, y) in &pts[1..] {
            self.0.line_to(x, y);
        }
    }

    fn circle(&mut self, x: f32, y: f32, r: f32) {
        self.0.push_circle(x, y, r);
    }

    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        self.0
            .push_path(&crate::paint::path(crate::rect(x, y, w, h), r));
    }

    /// Quadratic fillets stop short of the middle of both adjacent edges.
    fn polygon(&mut self, pts: &[(f32, f32)], cut: f32) {
        for (i, &(x, y)) in pts.iter().enumerate() {
            let towards = |(qx, qy): (f32, f32)| {
                let k = (cut / (qx - x).hypot(qy - y).max(0.001)).min(0.49);
                (x + (qx - x) * k, y + (qy - y) * k)
            };
            let (ax, ay) = towards(pts[(i + pts.len() - 1) % pts.len()]);
            let (bx, by) = towards(pts[(i + 1) % pts.len()]);
            if i == 0 {
                self.0.move_to(ax, ay)
            } else {
                self.0.line_to(ax, ay)
            }
            self.0.quad_to(x, y, bx, by);
        }
        self.0.close();
    }

    fn play(&mut self, progress: f32) {
        let t = progress.clamp(0., 1.);
        let (x, y, tip, cut) = (4.25_f32, 0.75_f32, 17.85_f32, 2.55_f32);
        if t == 0. {
            self.polygon(&[(x, y), (tip, 9.), (x, 18. - y)], cut);
            return;
        }
        let bars = [(3.3, 7.2), (10.8, 14.7)];
        let (top, r) = (9. - 6.85, 1.35);
        if t == 1. {
            for (l, h) in bars {
                self.polygon(&[(l, top), (h, top), (h, 18. - top), (l, 18. - top)], r);
            }
            return;
        }

        // Cut the rounded Play master at x=9. At the seam the rounding
        // starts at zero. Split the tip's Bézier at its midpoint so the
        // two new corners unfold continuously, even on a rapid reversal.
        let (dx, dy) = (tip - x, 9. - y);
        let k = cut / dx.hypot(dy);
        let seam = (9., y + (9. - x) * dy / dx);
        let nose = tip - k * dx * 0.5;
        let left = [
            (x, y + cut),
            (x, y),
            (x + k * dx, y + k * dy),
            seam,
            seam,
            seam,
        ];
        let right = [
            seam,
            seam,
            seam,
            (tip - k * dx, 9. - k * dy),
            (nose, 9. - k * dy * 0.5),
            (nose, 9.),
        ];
        // Let the spine lead, then the tip catch up. Both use the same
        // spring position, with no second timer or direction-dependent pose.
        let lead = 0.4 * t * (1. - t);
        for ((l, h), from, phase) in [(bars[0], left, t + lead), (bars[1], right, t - lead)] {
            let to = [
                (l, top + r),
                (l, top),
                (l + r, top),
                (h - r, top),
                (h, top),
                (h, top + r),
            ];
            let [a, b, c, d, e, f] = std::array::from_fn(|i| {
                let (u, v) = from[i];
                (u + (to[i].0 - u) * phase, v + (to[i].1 - v) * phase)
            });
            self.0.move_to(a.0, a.1);
            self.0.quad_to(b.0, b.1, c.0, c.1);
            self.0.line_to(d.0, d.1);
            self.0.quad_to(e.0, e.1, f.0, f.1);
            self.0.line_to(f.0, 18. - f.1);
            self.0.quad_to(e.0, 18. - e.1, d.0, 18. - d.1);
            self.0.line_to(c.0, 18. - c.1);
            self.0.quad_to(b.0, 18. - b.1, a.0, 18. - a.1);
            self.0.close();
        }
    }
}

pub(crate) struct Symbol {
    fill: Option<Path>,
    lines: Option<Path>,
    width: f32,
    // Expand once on first use rather than recomputing joins and caps per frame.
    outline: Option<Path>,
}

impl Symbol {
    pub(crate) fn build(g: Glyph) -> Option<Self> {
        let mut fill = Pen::default();
        let mut lines = Pen::default();
        let width = shapes::draw(g, &mut fill, &mut lines)?;
        let lines = lines.0.finish();
        let outline = lines.as_ref().and_then(|path| {
            path.stroke(
                &Stroke {
                    width,
                    line_cap: LineCap::Round,
                    line_join: LineJoin::Round,
                    ..Default::default()
                },
                4.,
            )
        });
        Some(Self {
            fill: fill.0.finish(),
            lines,
            width,
            outline,
        })
    }

    pub(crate) fn draw(
        &self,
        p: &mut Canvas,
        center: (f32, f32),
        size: f32,
        ink: Ink,
        pose: [f32; 6],
    ) {
        let [a, b, c, d, tx, ty] = pose;
        let scale = size * p.scale / 18.;
        let t = Transform::from_row(
            a * scale,
            b * scale,
            c * scale,
            d * scale,
            center.0 * p.scale + (tx - 9.) * scale,
            center.1 * p.scale + (ty - 9.) * scale,
        );
        let mut paint = Paint::default();
        paint.set_color(rgb(ink));
        for path in self.fill.iter().chain(self.outline.iter()) {
            p.pixels.fill_path(path, &paint, FillRule::Winding, t, None);
        }
    }
}

impl Canvas<'_> {
    /// Keep the exact static masters at both ends of a reversible morph.
    pub(crate) fn play_pause(&mut self, center: (f32, f32), size: f32, ink: Ink, progress: f32) {
        if progress <= 0. || progress >= 1. {
            let glyph = if progress >= 1. {
                Glyph::Pause
            } else {
                Glyph::Play
            };
            self.glyph(glyph, center.0, center.1, size, ink);
            return;
        }
        let mut p = Pen::default();
        p.play(progress);
        let symbol = Symbol {
            fill: p.0.finish(),
            lines: None,
            width: 0.,
            outline: None,
        };
        symbol.draw(self, center, size, ink, Glyph::Play.vector_pose(0));
    }
}

fn svg(p: Option<&Path>) -> String {
    use std::fmt::Write;
    use tiny_skia::PathSegment::*;
    let mut s = String::new();
    for op in p.into_iter().flat_map(|p| p.segments()) {
        match op {
            MoveTo(a) => write!(s, "M{} {}", a.x, a.y),
            LineTo(a) => write!(s, "L{} {}", a.x, a.y),
            QuadTo(a, b) => write!(s, "Q{} {} {} {}", a.x, a.y, b.x, b.y),
            CubicTo(a, b, c) => {
                write!(s, "C{} {} {} {} {} {}", a.x, a.y, b.x, b.y, c.x, c.y)
            }
            Close => write!(s, "Z"),
        }
        .unwrap();
    }
    s
}

impl Glyph {
    /// Master coordinates [x, y, width, height] for the default drawing.
    /// Vectors use 18 units. Pixel illustrations keep their cell coordinates.
    pub fn view_box(self) -> [f32; 4] {
        let side = if self.symbol().is_some() {
            18.
        } else if self.detail_frame(0).is_some() {
            16.
        } else {
            self.grid().len() as f32
        };
        [0., 0., side, side]
    }

    /// Suggested inline baseline, measured from the top of the master.
    /// Reserve two units below the line, or one on a compact pixel grid.
    pub fn baseline(self) -> f32 {
        let side = self.view_box()[3];
        side - if side >= 16. { 2. } else { 1. }
    }

    /// Resting ink [x, y, width, height] in the default view box, including
    /// rounded strokes. Use the full view box for layout. Empty masks have no ink.
    pub fn ink_bounds(self) -> Option<[f32; 4]> {
        if let Some(mark) = self.symbol() {
            // Use the same expanded stroke as Symbol::draw. Centerline bounds
            // alone lose the caps and joins, while control points can overstate ink.
            let mut paths = mark.fill.iter().chain(mark.outline.iter());
            let mut bounds = paths.next()?.compute_tight_bounds()?;
            for path in paths {
                bounds = bounds.join(&path.compute_tight_bounds()?)?;
            }
            return Some([bounds.x(), bounds.y(), bounds.width(), bounds.height()]);
        }

        let detail = self.detail_frame(0);
        let rows = detail
            .as_ref()
            .map_or_else(|| self.grid(), |m| m.as_slice());
        let n = rows.len();
        let (mut left, mut top, mut right, mut bottom) = (n, n, 0, 0);
        for (y, bits) in rows.iter().enumerate() {
            for x in 0..n {
                if bits & (1 << (n - 1 - x)) != 0 {
                    left = left.min(x);
                    top = top.min(y);
                    right = right.max(x + 1);
                    bottom = bottom.max(y + 1);
                }
            }
        }
        (right > left).then(|| {
            [
                left as f32,
                top as f32,
                (right - left) as f32,
                (bottom - top) as f32,
            ]
        })
    }

    /// Button diameter and glyph viewport in logical pixels. The rounded ink
    /// occupies about 76% of its viewport. Keep compact transports legible.
    pub const PLAYBACK_SIZES: [(f32, f32); 5] =
        [(0., 0.), (26., 18.), (30., 18.), (40., 24.), (62., 34.)];

    /// Interpolate between optical sizes without changing the hit target.
    pub fn playback_size(diameter: f32) -> f32 {
        let d = diameter.max(0.);
        for pair in Self::PLAYBACK_SIZES.windows(2) {
            let ((x, a), (y, b)) = (pair[0], pair[1]);
            if d <= y {
                return a + (b - a) * (d - x) / (y - x);
            }
        }
        let (x, a) = Self::PLAYBACK_SIZES.last().unwrap();
        d * a / x
    }

    /// Filled SVG geometry on the same 18-unit master as vector_paths.
    /// 0 is play, 1 is pause. Clip overshoot to the exact resting symbols.
    pub fn playback_path(progress: f32) -> String {
        let mut pen = Pen::default();
        pen.play(progress.max(0.));
        svg(pen.0.finish().as_ref())
    }

    /// Filled and stroked SVG path data and round stroke width in a 0 0 18 18
    /// view box. Returns None for a pixel illustration or custom mask.
    pub fn vector_paths(self) -> Option<(String, String, f32)> {
        let mark = self.symbol()?;
        Some((
            svg(mark.fill.as_ref()),
            svg(mark.lines.as_ref()),
            mark.width,
        ))
    }

    /// A single, non-looping gesture. The affine matrix uses SVG order and
    /// the same timeline as pixel masks. Passing zero always draws at rest.
    pub fn vector_pose(self, step: usize) -> [f32; 6] {
        use Glyph::*;
        // Anticipation, one soft beat, recoil and settle. Restrict travel
        // inside tight toolbars. Each group moves toward its own affordance.
        const BEAT: [f32; 13] = [
            0., -0.16, -0.23, 0.18, 0.73, 1., 0.87, 0.46, 0.09, -0.12, -0.1, -0.04, 0.,
        ];
        let k = BEAT.get(step).copied().unwrap_or_default();
        if k == 0. {
            return [1., 0., 0., 1., 0., 0.];
        }
        let (x, y, angle, zoom) = match self {
            Previous | FirstFrame | PreviousFrame | PreviousCut | Left | ArrowLeft | Undo
            | TrimStart => (-1.10, 0., 0., 0.),
            Play | Next | NextFrame | NextCut | Right | ArrowRight | Redo | TrimEnd | LastFrame => {
                (1.10, 0., 0., 0.)
            }
            Open | Feather => (0.85, -0.85, 0., 0.),
            Up | ArrowUp | Save => (0., -1.10, 0., 0.),
            Down | Download | Sort | Filter => (0., 1.05, 0., 0.),
            Search => (-0.38, -0.38, -6., 0.07),
            Pencil => (0.95, -0.35, -8., 0.),
            Scissors => (0., -0.35, 7., -0.065),
            Settings | Repeat | Sun => (0., 0., 16., 0.),
            Restart | Reset => (0., 0., -19., 0.),
            Favorite | Star | Heart | HeartOutline | Done | Camera => (0., -0.30, -4., 0.10),
            Question | Notice | Remove | Clock | Gamepad => (0., -0.68, -7., -0.015),
            Plus | Close | Hash | Diamond => (0., 0., 8., 0.04),
            Minus | Stop | Pause | Grid | GridFilled | Minimize => (0., 0., 0., -0.12),
            Copy | Folder | Restore | Book | Swatches => (0.5, -0.8, 0., 0.),
            _ => (0., -0.72, 0., 0.),
        };
        let (sin, cos) = (angle * k).to_radians().sin_cos();
        let a = cos * (1. + zoom * k);
        let b = sin * (1. + zoom * k);
        [
            a,
            b,
            -b,
            a,
            9. * (1. - a + b) + x * k,
            9. * (1. - a - b) + y * k,
        ]
    }
}
