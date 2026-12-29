//! Single-line shaping for editable text and international labels.
use super::{spacing, FontStyle, Fonts};
use std::cell::RefCell;
use swash::{
    shape::{Direction, ShapeContext},
    text::{Codepoint, Script},
};
use unicode_bidi::ParagraphBidiInfo;
use unicode_segmentation::UnicodeSegmentation;

thread_local! {
    static SHAPER: RefCell<ShapeContext> = RefCell::new(ShapeContext::new());
}

pub(super) struct Positioned {
    pub face: usize,
    pub id: u16,
    pub x: f32,
    pub y: f32,
}

#[derive(Default)]
pub(crate) struct Line {
    pub(super) glyphs: Vec<Positioned>,
    pub width: f32,
    // Directed start/end of each scalar, indexed in logical order.
    spans: Vec<(f32, f32)>,
}
impl Line {
    pub fn stops(&self) -> impl Iterator<Item = f32> + '_ {
        self.spans
            .iter()
            .map(|s| s.0)
            .chain(std::iter::once(self.spans.last().map_or(0., |s| s.1)))
    }
    pub fn ranges(&self, a: usize, b: usize) -> Vec<(f32, f32)> {
        let mut out: Vec<(f32, f32)> = Vec::new();
        for &(x, y) in &self.spans[a.min(b)..a.max(b)] {
            if let Some((_, end)) = out.last_mut() {
                if (*end - x).abs() < 0.01 {
                    *end = y;
                    continue;
                }
            }
            out.push((x, y));
        }
        out
    }
}

struct Run {
    face: usize,
    script: Script,
    start: usize,
    end: usize,
    scalar: usize,
}

impl Fonts {
    pub(super) fn shape(&self, text: &str, size: f32, style: FontStyle) -> Line {
        if text.is_empty() {
            return Line::default();
        }
        let mut line = Line {
            spans: vec![(0., 0.); text.chars().count()],
            ..Line::default()
        };
        let bidi = ParagraphBidiInfo::new(text, None);
        let (levels, visual) = bidi.visual_runs(0..text.len());
        let preferred = style as usize;
        let mut runs: Vec<Run> = Vec::new();
        for range in visual {
            let rtl = levels[range.start].is_rtl();
            let mut scalar = text[..range.start].chars().count();
            runs.clear();
            for (i, g) in text[range.clone()].grapheme_indices(true) {
                let start = range.start + i;
                let script = g
                    .chars()
                    .map(|c| c.script())
                    .find(|s| !matches!(s, Script::Common | Script::Unknown | Script::Inherited))
                    .unwrap_or_else(|| runs.last().map_or(Script::Latin, |r| r.script));
                let face = std::iter::once(preferred)
                    .chain(3..self.0.len())
                    .chain(0..3)
                    .find(|f| {
                        let cmap = self.0[*f].shape.charmap();
                        g.chars().all(|c| cmap.map(c) != 0)
                    })
                    .unwrap_or(preferred);
                if let Some(last) = runs
                    .last_mut()
                    .filter(|r| r.script == script && r.face == face)
                {
                    last.end += g.len();
                } else {
                    runs.push(Run {
                        face,
                        script,
                        start,
                        end: start + g.len(),
                        scalar,
                    });
                }
                scalar += g.chars().count();
            }
            if rtl {
                runs.reverse();
            }
            for run in &runs {
                let fragment = &text[run.start..run.end];
                SHAPER.with_borrow_mut(|ctx| {
                    let mut builder = ctx
                        .builder(self.0[run.face].shape)
                        .script(run.script)
                        .direction(if rtl {
                            Direction::RightToLeft
                        } else {
                            Direction::LeftToRight
                        })
                        .size(size);
                    if run.face == FontStyle::Display as usize {
                        builder = builder.variations([("wght", 655.)]);
                    }
                    let mut shaper = builder.build();
                    shaper.add_str(fragment);
                    let mut pos = run.scalar;
                    let first = line.glyphs.len();
                    let origin = line.width;
                    shaper.shape_with(|cluster| {
                        let len = fragment
                            [cluster.source.start as usize..cluster.source.end as usize]
                            .chars()
                            .count();
                        let tracking = if !cluster.is_empty() && run.script == Script::Latin {
                            spacing(size, style)
                        } else {
                            0.
                        };
                        let advance = (cluster.advance() + tracking).max(0.);
                        let mut x = if rtl {
                            origin - line.width - advance
                        } else {
                            line.width
                        };
                        for g in cluster.glyphs {
                            line.glyphs.push(Positioned {
                                face: run.face,
                                id: g.id,
                                x: x + g.x,
                                y: g.y,
                            });
                            x += g.advance;
                        }
                        // Ligatures share their advance. The editor suppresses
                        // internal stops for non-breakable grapheme sequences.
                        let step = advance / len.max(1) as f32;
                        let mut pen = if rtl { origin - line.width } else { line.width };
                        for span in line.spans.iter_mut().skip(pos).take(len) {
                            let next = if rtl { pen - step } else { pen + step };
                            *span = (pen, next);
                            pen = next;
                        }
                        line.width += advance;
                        pos += len;
                    });
                    if rtl {
                        // Reverse cluster placement without reversing the
                        // mark order within individual clusters.
                        for g in &mut line.glyphs[first..] {
                            g.x += line.width;
                        }
                        for (a, b) in &mut line.spans[run.scalar..pos] {
                            *a += line.width;
                            *b += line.width;
                        }
                    }
                });
            }
        }
        line
    }
}
