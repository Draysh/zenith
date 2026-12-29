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
        if t == 0. {
            self.polygon(&[(4.25, 0.75), (17.85, 9.), (4.25, 17.25)], 2.55);
            return;
        }
        let lerp = |a: f32, b: f32| a + (b - a) * t;
        let left = lerp(4.25, 3.3);
        let top = lerp(8.25, 6.85);
        let middle = lerp(5.37, 6.85);
        let tip = lerp(17.85, 14.7);
        let gap = 1.8 * t;
        let right = 6.85 * t;
        let r = lerp(2.55, 1.35);
        self.polygon(
            &[
                (left, 9. - top),
                (9. - gap, 9. - middle),
                (9. - gap, 9. + middle),
                (left, 9. + top),
            ],
            r,
        );
        self.polygon(
            &[
                (9. + gap, 9. - middle),
                (tip, 9. - right),
                (tip, 9. + right),
                (9. + gap, 9. + middle),
            ],
            r,
        );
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

impl Glyph {
    /// Filled and stroked SVG path data and round stroke width in a 0 0 18 18
    /// view box. Returns None for a pixel illustration or custom mask.
    pub fn vector_paths(self) -> Option<(String, String, f32)> {
        use tiny_skia::PathSegment::*;
        fn svg(p: Option<&Path>) -> String {
            use std::fmt::Write;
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
            Previous | Left | ArrowLeft | Undo | TrimStart => (-1.10, 0., 0., 0.),
            Play | Next | Right | ArrowRight | Redo | TrimEnd | LastFrame => (1.10, 0., 0., 0.),
            Open | Feather => (0.85, -0.85, 0., 0.),
            Up | ArrowUp | Save => (0., -1.10, 0., 0.),
            Down | Download | Sort | Filter => (0., 1.05, 0., 0.),
            Search => (-0.38, -0.38, -6., 0.07),
            Pencil => (0.95, -0.35, -8., 0.),
            Scissors => (0., -0.35, 7., -0.065),
            Settings | Repeat | Sun => (0., 0., 16., 0.),
            Reset => (0., 0., -19., 0.),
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
