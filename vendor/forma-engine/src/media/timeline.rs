use super::{Id, Sequence};
mod feedback;
use crate::{mix, rect, Action, Canvas, Controls, FontStyle::Body, Rect, Role, Theme};
pub use feedback::EditTrace;
use std::ops::Range;

#[derive(Clone, Copy)]
struct Drag {
    id: Id,
    x: f32,
    value: f32,
}
/// Horizontal timeline. Reserve base IDs for scrub, trim in, trim out and
/// the pan grip. Waveform lane IDs are supplied by the caller.
pub struct Timeline {
    pub base: Id,
    visible: Range<u32>,
    frames: u32,
    ruler: Rect,
    drag: Option<Drag>,
    lanes: Vec<(Id, Rect)>,
    pointer: Option<(f32, f32)>,
    feedback: Option<feedback::Change>,
}
impl Timeline {
    pub fn new(base: Id, frames: u32) -> Self {
        assert!(frames > 0);
        Self {
            base,
            visible: 0..frames,
            frames,
            ruler: Rect::default(),
            drag: None,
            lanes: Vec::new(),
            pointer: None,
            feedback: None,
        }
    }
    pub fn visible(&self) -> Range<u32> {
        self.visible.clone()
    }
    pub fn x(&self, frame: u32) -> f32 {
        self.ruler.x
            + (frame as f32 - self.visible.start as f32) * self.ruler.w / self.visible.len() as f32
    }
    pub fn pan(&mut self, start: u32) {
        let n = self.visible.len() as u32;
        let from = start.min(self.frames - n);
        self.visible = from..from + n;
    }
    pub fn zoom(&mut self, focus: u32, closer: bool) {
        let span = self.visible.len() as u32;
        let n = if closer {
            (span / 2).max(12.min(self.frames))
        } else {
            span.saturating_mul(2).min(self.frames)
        };
        let anchor = focus.clamp(self.visible.start, self.visible.end);
        let before = ((anchor - self.visible.start) as u64 * n as u64 / span as u64) as u32;
        self.visible = 0..n;
        self.pan(anchor.saturating_sub(before))
    }
    pub fn reveal(&mut self, frame: u32) {
        if !self.visible.contains(&frame) {
            self.pan(frame.saturating_sub(self.visible.len() as u32 / 4))
        }
    }
    pub fn cancel(&mut self) {
        self.pointer = None;
        self.drag = None
    }
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }
    /// Route before Controls::pointer. Returns capture status and a frame change.
    pub fn pointer(
        &mut self,
        ui: &mut Controls,
        phase: u8,
        x: f32,
        y: f32,
    ) -> (bool, Option<Action>) {
        self.pointer = (phase < 2 && x.is_finite() && y.is_finite()).then_some((x, y));
        if phase == 3 || !x.is_finite() || !y.is_finite() {
            return (self.drag.take().is_some(), None);
        }
        if phase == 1 {
            let Some(h) = ui.hits.iter().rev().find(|h| h.rect.contains(x, y)) else {
                return (false, None);
            };
            if !h.state.enabled()
                || !((self.base..self.base + 4).contains(&h.id)
                    || self.lanes.iter().any(|&(id, _)| id == h.id))
            {
                return (false, None);
            }
            let Role::Slider { value, .. } = h.role else {
                return (false, None);
            };
            let id = h.id;
            self.drag = Some(Drag { id, x, value });
            ui.cancel_pointer();
            ui.focus = Some(id)
        }
        let Some(Drag {
            id,
            x: start,
            value,
        }) = self.drag
        else {
            return (false, None);
        };
        if phase == 2 {
            self.drag = None
        }
        let n = self.visible.len() as f32;
        let result = if id == self.base {
            self.frame_at(x) as f32
        } else {
            let scale = if id == self.base + 3 {
                self.frames as f32
            } else {
                n
            };
            value + ((x - start) * scale / self.ruler.w).round()
        };
        (true, Some(Action::Set(id, result)))
    }
    /// Paint a time ruler and a filmstrip. The callback receives exact source
    /// frames and non-overlapping tile bounds. Call finish after the waveforms.
    pub fn filmstrip(
        &mut self,
        ui: &mut Controls,
        p: &mut Canvas,
        r: Rect,
        fps: u32,
        frame: u32,
        mut tile: impl FnMut(&mut Canvas, Rect, u32),
    ) {
        self.lanes.clear();
        self.ruler = r;
        let t = ui.theme;
        let n = self.visible.len();
        let count = ((r.w / 94.).round() as usize).clamp(1, n);
        let spacing = r.w / count as f32;
        ui.register(
            self.base,
            r,
            "Playhead",
            Role::Slider {
                min: 0.,
                max: (self.frames - 1) as f32,
                value: frame as f32,
            },
        );
        for i in 0..count {
            let sample = self.visible.start + ((2 * i + 1) * n / (2 * count)) as u32;
            tile(
                p,
                rect(r.x + i as f32 * spacing, r.y + 25., spacing, r.h - 25.),
                sample,
            );
        }
        let fps = fps.max(1);
        let min = (n as f32 * 65. / r.w).ceil() as u32;
        let interval = if min >= fps {
            min.div_ceil(fps) * fps
        } else {
            [1, 2, 4, 6, 8, 12, 16, 24, 30, 60]
                .into_iter()
                .find(|&v| v >= min)
                .unwrap_or(min)
        };
        for f in (self.visible.start.div_ceil(interval) * interval..self.visible.end)
            .step_by(interval as usize)
        {
            let x = self.x(f);
            let label = if interval >= fps {
                format!("{}:{:02}", f / fps / 60, f / fps % 60)
            } else {
                format!("{}:{:02}f", f / fps, f % fps)
            };
            if x + 43. < r.right() {
                p.text(&label, x + 2., r.y + 9., 12., Body, t.secondary);
            }
            for i in 1..4 {
                let u = x + i as f32 * interval as f32 * r.w / n as f32 / 4.;
                if u < r.right() {
                    p.pixel(u, r.y + 20., 1.5, t.rail)
                }
            }
        }
    }
    /// A time-aligned draggable waveform. Peaks are uniformly spaced across the source.
    pub fn waveform<G: Copy + Into<f32>>(
        &mut self,
        ui: &mut Controls,
        p: &mut Canvas,
        id: Id,
        label: &str,
        r: Rect,
        (peaks, track): (&[f32], super::AudioTrack<G>),
    ) {
        let t = ui.theme;
        self.lanes.push((id, r));
        let limit = (self.frames - 1) as f32;
        ui.register(
            id,
            r,
            label,
            Role::Slider {
                min: -limit,
                max: limit,
                value: track.offset as f32,
            },
        );
        let held = self.drag.is_some_and(|d| d.id == id);
        let hot = ui
            .animate(
                id,
                12,
                if held || ui.hover == Some(id) { 1. } else { 0. },
                ui.feel.hover,
            )
            .clamp(0., 1.);
        let probe = self.pointer.map(|v| v.0).unwrap_or(-100.);
        let color = if track.muted {
            t.rail
        } else {
            mix(t.accent, t.ink, 0.12)
        };
        p.round(r, 9., mix(t.well, color, 0.105 + 0.085 * hot));
        let bars = (r.w / 3.).floor().max(1.) as usize;
        let stride = r.w / bars as f32;
        let sample = |i: usize| {
            let f = self.visible.start as f32 + i as f32 / bars as f32 * self.visible.len() as f32
                - track.offset as f32;
            (f / self.frames as f32 * peaks.len() as f32).clamp(0., peaks.len() as f32) as usize
        };
        let columns = (0..bars).filter_map(|i| {
            let a = sample(i);
            let b = sample(i + 1).max(a + 1).min(peaks.len());
            if a >= b
                || (self.visible.start as f32
                    + (i + 1) as f32 / bars as f32 * self.visible.len() as f32)
                    <= track.offset as f32
            {
                return None;
            }
            let peak = peaks[a..b].iter().copied().fold(0., f32::max);
            let h = 2. + (r.h - 6.) * (peak * track.gain.into() / 100.).clamp(0., 1.);
            Some((
                rect(
                    r.x + stride * i as f32 + 0.5,
                    r.cy() - h / 2.,
                    stride - 1.,
                    h,
                ),
                if track.muted {
                    color
                } else {
                    let dist = (r.x + stride * (i as f32 + 0.5) - probe).abs();
                    mix(color, t.ink, hot * 0.82 * (1. - dist / 42.).max(0.).powi(2))
                },
            ))
        });
        p.round_bars(1., columns);
    }
    pub fn finish(
        &self,
        ui: &mut Controls,
        p: &mut Canvas,
        seq: &Sequence,
        frame: u32,
        bottom: f32,
    ) {
        let t = ui.theme;
        let r = self.ruler;
        let top = r.y + 25.;
        let x = |f| self.x(f).clamp(r.x, r.right());
        let span = seq.span();
        let rows: Vec<_> = std::iter::once(rect(r.x, top, r.w, r.bottom() - top))
            .chain(self.lanes.iter().map(|(_, r)| *r))
            .collect();
        for gap in [0..span.start, span.end..self.frames]
            .iter()
            .chain(seq.omitted())
        {
            let width = x(gap.end) - x(gap.start);
            if width > 0. {
                for row in &rows {
                    shade(p, rect(x(gap.start), row.y, width, row.h), t)
                }
            }
        }
        // Mark exactly the section that a remove action would affect.
        if let Some(section) = seq.section(frame).filter(|s| s.len() < seq.len() as usize) {
            let width = x(section.end) - x(section.start);
            if width > 0. {
                p.round(
                    rect(x(section.start), r.bottom() - 3., width, 3.),
                    1.,
                    t.accent,
                );
            }
        }
        for &s in seq.splits().range(self.visible.clone()) {
            for row in &rows {
                p.round(rect(self.x(s) - 1.5, row.y, 3., row.h), 1., t.paper);
            }
        }
        for (i, f, label, min, max) in [
            (1, span.start, "Trim start", 0, span.end - 1),
            (2, span.end, "Trim end", span.start + 1, self.frames),
        ] {
            if f < self.visible.start || f > self.visible.end {
                continue;
            }
            let cx = x(f);
            let grip = rect(cx - 6., top - 2., 12., r.bottom() - top + 4.);
            let mut hit = grip.inset(-6.);
            // Give each handle its own half even for a single-frame range.
            let mid = (self.x(span.start) + self.x(span.end)) / 2.;
            if i == 1 {
                hit.w = hit.w.min(mid - hit.x)
            } else if hit.x < mid {
                hit.w = hit.right() - mid;
                hit.x = mid
            }
            ui.register(
                self.base + i,
                hit,
                label,
                Role::Slider {
                    min: min as f32,
                    max: max as f32,
                    value: f as f32,
                },
            );
            let id = self.base + i;
            let held = self.drag.is_some_and(|d| d.id == id);
            ui.trim_grip(p, id, grip, held);
        }
        if self.visible.contains(&frame) {
            let cx = self.x(frame);
            let mut y = r.y + 17.;
            for row in &rows {
                if row.y - y > 20. {
                    y = row.y - 2.
                }
                p.round(rect(cx - 1., y, 2., row.bottom() - y + 2.), 1., t.ink);
                y = row.bottom()
            }
            let held = self.drag.is_some_and(|d| d.id == self.base);
            let u = ui.animate(self.base, 13, if held { 1. } else { 0. }, ui.feel.release);
            p.round(
                rect(cx - 5. - u, r.y + 13. - u, 10. + 2. * u, 10. + 2. * u),
                3. + u,
                t.ink,
            );
        }
        if self.visible.len() < self.frames as usize {
            let rail = rect(r.x, bottom + 7., r.w, 16.);
            let w = r.w * self.visible.len() as f32 / self.frames as f32;
            let u = r.x + r.w * self.visible.start as f32 / self.frames as f32;
            p.round(rect(r.x, rail.cy() - 2., r.w, 4.), 2., t.well);
            p.round(rect(u, rail.cy() - 3., w, 6.), 3., t.secondary);
            ui.register(
                self.base + 3,
                rect(u, rail.y, w, rail.h),
                "Pan timeline",
                Role::Slider {
                    min: 0.,
                    max: (self.frames - self.visible.len() as u32) as f32,
                    value: self.visible.start as f32,
                },
            );
        }
    }
}
fn shade(p: &mut Canvas, r: Rect, t: Theme) {
    let s = p.scale;
    let stride = p.pixels.width() as usize;
    let data = p.pixels.pixels_mut();
    for y in
        (r.y * s).round() as usize..((r.bottom() * s).round() as usize).min(data.len() / stride)
    {
        let left = (r.x * s).round() as usize;
        let right = ((r.right() * s).round() as usize).min(stride);
        if left >= right {
            continue;
        }
        for v in &mut data[y * stride + left..y * stride + right] {
            let fade = |n: u8, shift: u32| {
                ((n as u16 * 3 + ((t.paper >> shift) & 255) as u16 * 7) / 10) as u8
            };
            *v = tiny_skia::PremultipliedColorU8::from_rgba(
                fade(v.red(), 16),
                fade(v.green(), 8),
                fade(v.blue(), 0),
                255,
            )
            .unwrap()
        }
    }
}
