//! Optional interaction layer. Animation never feeds back into the edit model.
use super::*;
use crate::{FontStyle::Label, Layer, Spring};

impl Controls {
    /// Paint only. The timeline or native host owns the larger drag target.
    pub fn trim_grip(&mut self, p: &mut Canvas, id: Id, grip: Rect, held: bool) {
        let t = self.theme;
        let h = self.hover_amount(id);
        let k = self.animate(id, 11, if held { 1. } else { 0. }, self.feel.release);
        let d = h * 0.65 + k * 0.9;
        let face = rect(grip.x - d, grip.y + k, grip.w + d * 2., grip.h - k * 2.);
        p.round(face, 5., mix(t.accent, t.ink, 0.12 * h + 0.1 * k));
        let m = 7. + h * 2. - k * 3.;
        p.round(rect(grip.cx() - 1., grip.cy() - m, 2., m * 2.), 1., t.paper);
    }
}

pub(super) struct Change {
    span: Range<u32>,
    pulse: EditTrace,
}

/// A 380 ms response to a committed edit. Hosts provide coordinates in the
/// same logical units as the film row. No storage for source frames is needed.
#[derive(Default)]
pub struct EditTrace {
    restoring: bool,
    age: f32,
}
impl EditTrace {
    pub fn new(restoring: bool) -> Self {
        Self { restoring, age: 0. }
    }
    /// Draw across the film and audio rows, returning false once settled.
    pub fn paint(
        &mut self,
        ui: &mut Controls,
        p: &mut Canvas,
        r: Rect,
        edges: Range<f32>,
        lanes: impl Iterator<Item = Rect>,
    ) -> bool {
        if ui.reduced || self.age >= 0.38 {
            return false;
        }
        let u = self.age / 0.38;
        self.age += ui.dt;
        let restoring = self.restoring;
        let ink = if restoring {
            ui.theme.ink
        } else {
            ui.theme.accent
        };
        let split = edges.start == edges.end;
        let a = edges.start;
        let b = edges.end;
        if b < r.x || a > r.right() {
            return false;
        }
        ui.moving = true;
        let left = a.max(r.x);
        let right = b.min(r.right());
        let d = if restoring { 1. - u } else { u };
        let y = r.y;
        // The seam travels down the lanes. Removing moves the two ends
        // apart, undo returns them to their original meeting point.
        for (i, row) in std::iter::once(r).chain(lanes).enumerate() {
            let time = ((u - i.min(8) as f32 * 0.036) / 0.70).clamp(0., 1.);
            if time <= 0. || time >= 1. {
                continue;
            }
            let w = (1. - time).powi(2) * 3.5;
            for sign in [-1., 1.] {
                let x = if split {
                    a + sign * (2. + time * 7.)
                } else {
                    (left + right) * 0.5 + sign * d * (right - left) * 0.5
                };
                if x >= r.x && x <= r.right() {
                    let h = row.h * (1. - time);
                    p.round(rect(x - w / 2., row.cy() - h / 2., w, h), w / 2., ink);
                }
            }
        }
        if ui.playful() {
            for sign in [-1., 1.] {
                let x = if sign < 0. { left } else { right };
                p.spark(
                    x + sign * (5. + 13. * d),
                    y - 3. - 12. * (std::f32::consts::PI * u).sin(),
                    3.5 * (1. - u),
                    ink,
                );
            }
        }
        true
    }
}

impl Timeline {
    /// Hosts must keep forwarding moves inside these controls, even when
    /// reflections and decorative motion are disabled.
    pub fn tracks_hover(&self, id: Id) -> bool {
        (self.base..self.base + 3).contains(&id) || self.lanes.iter().any(|&(k, _)| k == id)
    }

    /// Source frame under a logical x coordinate, including when zoomed.
    pub fn frame_at(&self, x: f32) -> u32 {
        let n = self.visible.len() as f32;
        let local = (x - self.ruler.x) / self.ruler.w * n;
        // Exact logical boundaries must round-trip through x() at fractional scales.
        let nearest = local.round().clamp(0., n - 1.) as u32;
        let index = if x == self.x(self.visible.start + nearest) {
            nearest
        } else {
            local.floor().clamp(0., n - 1.) as u32
        };
        self.visible.start + index
    }

    /// Queue a single response to a committed split, cut or its inverse.
    /// A range of zero length marks a split. No continuous trim animation.
    pub fn edited(&mut self, before: &Sequence, after: &Sequence) {
        let restoring = after.omitted().len() < before.omitted().len()
            || after.splits().len() < before.splits().len();
        let (a, b) = if restoring {
            (after, before)
        } else {
            (before, after)
        };
        let span = if a.omitted().len() != b.omitted().len() {
            b.omitted()
                .iter()
                .zip(a.omitted())
                .find(|(b, a)| a != b)
                .map(|(r, _)| r)
                .or_else(|| b.omitted().last())
                .cloned()
        } else {
            b.splits().difference(a.splits()).next().map(|&f| f..f)
        };
        self.feedback = span.map(|span| Change {
            span,
            pulse: EditTrace::new(restoring),
        });
    }

    fn trace(&mut self, ui: &mut Controls, p: &mut Canvas) {
        let Some(mut event) = self.feedback.take() else {
            return;
        };
        let r = self.ruler;
        let film = rect(r.x, r.y + 25., r.w, r.h - 25.);
        let edges = self.x(event.span.start)..self.x(event.span.end);
        if event
            .pulse
            .paint(ui, p, film, edges, self.lanes.iter().map(|(_, r)| *r))
        {
            self.feedback = Some(event);
        }
    }

    /// Call after finish, before modal overlays. The callback draws one
    /// source thumbnail. Hovering never seeks or changes the waveform data.
    pub fn preview(
        &mut self,
        ui: &mut Controls,
        p: &mut Canvas,
        seq: &Sequence,
        fps: u32,
        view: Rect,
        mut tile: impl FnMut(&mut Canvas, Rect, u32),
    ) {
        self.trace(ui, p);
        let r = self.ruler;
        let target = self.drag.map(|d| d.id).or(ui.hover);
        let probe = self.pointer.zip(target).filter(|&((x, y), id)| {
            self.tracks_hover(id)
                && ui
                    .hit(id)
                    .is_some_and(|h| self.drag.is_some() || h.rect.contains(x, y))
        });
        let a = ui.animate(
            self.base,
            14,
            if probe.is_some() { 1. } else { 0. },
            Spring::new(520., 36.),
        );
        let Some(((px, _), id)) = probe else { return };
        let lane = self.lanes.iter().find(|&&(k, _)| k == id);
        let t = ui.theme;
        let bounds = lane.map_or(r, |(_, row)| *row);
        let offset = lane.is_some() && self.drag.is_some();
        let span = seq.span();
        let (frame, x) = if id == self.base + 1 {
            (span.start, self.x(span.start))
        } else if id == self.base + 2 {
            (span.end - 1, self.x(span.end))
        } else {
            (self.frame_at(px), px.clamp(r.x, r.right()))
        };
        let text = if offset {
            let value = ui
                .hit(id)
                .and_then(|h| match h.role {
                    Role::Slider { value, .. } => Some(value),
                    _ => None,
                })
                .unwrap_or_default();
            format!("{:+} frames", value as i32)
        } else {
            super::super::timecode(frame, fps)
        };
        let w = if offset { 106. } else { 132. };
        let h = if offset { 28. } else { 98. };
        if view.w < w || view.h < h {
            return;
        }
        // Keep the picture level across tracks. If the toolbar is above
        // the viewport, flip below the hovered lane instead of clipping.
        let anchor = if offset { bounds.y } else { r.y };
        let top = view.y + 4.;
        let limit = (view.bottom() - h - 4.).max(top);
        let y = if bounds.y - h - 9. < top {
            bounds.bottom() + 9.
        } else {
            anchor - h - 9. + (1. - a) * 7.
        };
        let card = rect(
            (x - w / 2.).clamp(view.x, view.right() - w),
            y.clamp(top, limit),
            w,
            h,
        );
        let tint = if offset || seq.contains(frame) {
            t.accent
        } else {
            t.secondary
        };
        if self.drag.is_none() || offset {
            let top = if lane.is_some() {
                bounds.y
            } else {
                bounds.y + 21.
            };
            p.round(rect(x - 0.8, top, 1.6, bounds.bottom() - top), 0.8, tint);
        }
        p.preview_card(card, &text, tint, t);
        if !offset {
            tile(p, rect(card.x + 4., card.y + 4., card.w - 8., 69.), frame);
        }
    }
}

impl Canvas<'_> {
    /// Backing and label for the timeline preview. The host can composite
    /// its own 124 × 69 thumbnail with a four-pixel inset on top.
    pub fn preview_card(&mut self, card: Rect, text: &str, tint: crate::Ink, t: Theme) {
        self.surface(card, 12., t.well, t, Layer::Popup);
        let width = self.width(text, 13., Label);
        self.pixel(card.cx() - width / 2. - 5., card.bottom() - 13., 4., tint);
        self.text(
            text,
            card.cx() - width / 2. + 4.,
            card.bottom() - 13.,
            13.,
            Label,
            t.ink,
        );
    }
}
