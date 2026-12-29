//! Application primitives shared by the hosts. No timers or window dependencies.
use crate::{rect, Canvas, Controls, Id, Motion, Rect, Spring, Surface};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlState {
    #[default]
    Ready,
    Disabled,
    Loading,
    ReadOnly,
    Invalid,
    Destructive,
}
impl ControlState {
    pub fn enabled(self) -> bool {
        matches!(self, Self::Ready | Self::Invalid | Self::Destructive)
    }
}

/// An editable value and its last accepted version. Incoming updates preserve
/// unsaved edits. Call accept only after the application has accepted the value.
#[derive(Clone, Debug)]
pub struct Draft<T> {
    saved: T,
    pub value: T,
}
impl<T: Clone + PartialEq> Draft<T> {
    pub fn new(value: T) -> Self {
        Self {
            saved: value.clone(),
            value,
        }
    }
    pub fn saved(&self) -> &T {
        &self.saved
    }
    pub fn dirty(&self) -> bool {
        self.saved != self.value
    }
    pub fn refresh(&mut self, new: T) {
        if !self.dirty() {
            self.value = new.clone();
        }
        self.saved = new;
    }
    pub fn accept(&mut self) {
        self.saved = self.value.clone();
    }
    pub fn revert(&mut self) {
        self.value = self.saved.clone();
    }
}

/// Focus scopes for modal dialogs and anchored menus. Draw only the top
/// overlay's interactive content after calling isolate.
#[derive(Default)]
pub struct Overlays(Vec<(Id, Option<Id>)>);
impl Overlays {
    pub fn top(&self) -> Option<Id> {
        self.0.last().map(|entry| entry.0)
    }
    pub fn open(&mut self, ui: &mut Controls, id: Id, first_focus: Id) {
        if self.top() == Some(id) {
            return;
        }
        self.0.push((id, ui.focus));
        ui.cancel();
        ui.hits.clear();
        ui.focus = Some(first_focus);
    }
    pub fn close(&mut self, ui: &mut Controls) -> bool {
        if let Some((_, focus)) = self.0.pop() {
            ui.cancel();
            ui.hits.clear();
            ui.focus = focus;
            return true;
        }
        false
    }
    pub fn isolate(&self, ui: &mut Controls) {
        if self.top().is_some() {
            ui.hits.clear();
        }
    }
    /// Prefer below the anchor. Flip above when it has more room and clamp to the viewport.
    pub fn place(view: Rect, anchor: Rect, width: f32, height: f32, gap: f32) -> Rect {
        let w = width.max(0.).min(view.w.max(0.));
        let h = height.max(0.).min(view.h.max(0.));
        let below = anchor.bottom() + gap;
        let above = anchor.y - gap;
        let y = if below + h > view.bottom() && above - view.y > view.bottom() - below {
            above - h
        } else {
            below
        };
        rect(
            anchor.x.max(view.x).min(view.right() - w),
            y.max(view.y).min(view.bottom() - h),
            w,
            h,
        )
    }
}

/// A vertical viewport. The scratch surface is the size of the viewport,
/// independent of content height. All child drawing uses local coordinates.
#[derive(Default)]
pub struct ScrollArea {
    pub bounds: Rect,
    /// Optional soft clipping, in logical pixels, on edges with more content.
    pub edge_fade: f32,
    // Integrate displacement from the target. At the end of long lists
    // absolute f32 offsets round away the last spring steps and never rest.
    displacement: Motion,
    target: f32,
    limit: f32,
    tile: Option<Surface>,
    rows: Vec<(Id, Rect)>,
    last_focus: Option<Id>,
    grip: Option<f32>,
}
impl ScrollArea {
    pub fn dragging(&self) -> bool {
        self.grip.is_some()
    }
    pub fn offset(&self) -> f32 {
        self.target + self.displacement.value
    }
    pub fn limit(&self) -> f32 {
        self.limit
    }
    /// Forward the unused distance to a parent scroll area.
    pub fn scroll(&mut self, delta: f32) -> f32 {
        if !delta.is_finite() {
            return 0.;
        }
        let old = self.target;
        self.retarget((old + delta).clamp(0., self.limit));
        delta - (self.target - old)
    }
    fn retarget(&mut self, next: f32) {
        self.displacement.value += self.target - next;
        self.target = next;
    }
    pub fn reveal(&mut self, id: Id) {
        if let Some((_, r)) = self.rows.iter().find(|row| row.0 == id) {
            let pad = self
                .edge_fade
                .max(5.)
                .min(((self.bounds.h - r.h) * 0.5).max(0.));
            let next = self
                .target
                .min(r.y - pad)
                .max(r.bottom() + pad - self.bounds.h);
            self.target = next.clamp(0., self.limit);
            self.displacement = Motion::default();
        }
    }
    fn thumb(&self) -> Rect {
        let r = self.bounds;
        let h = (r.h * r.h / (r.h + self.limit)).max(24.).min(r.h);
        rect(
            r.right() - 4.,
            r.y + (r.h - h) * self.offset() / self.limit.max(f32::EPSILON),
            3.,
            h,
        )
    }
    /// Call before dispatching to children. Phases match Controls::pointer.
    pub fn pointer(&mut self, phase: u8, x: f32, y: f32) -> bool {
        let thumb = self.thumb();
        if phase == 1 && self.limit > 0. && self.bounds.contains(x, y) && x >= thumb.x - 7. {
            self.grip = Some(if y >= thumb.y && y <= thumb.bottom() {
                y - thumb.y
            } else {
                thumb.h / 2.
            });
        }
        let Some(grab) = self.grip else { return false };
        if phase != 3 {
            self.target = ((y - self.bounds.y - grab) / (self.bounds.h - thumb.h).max(1.))
                .clamp(0., 1.)
                * self.limit;
            self.displacement = Motion::default();
        }
        if phase >= 2 {
            self.grip = None;
        }
        true
    }
    /// Immediately seek a fixed-height list, even before its first draw.
    pub fn seek_row(&mut self, index: usize, pitch: f32) {
        self.target = (index as f32 * pitch).max(0.);
        self.displacement = Motion::default();
        self.last_focus = None;
        self.rows.clear();
    }
    /// Only visible rows register hits or paint. Use stable IDs, independent of slot.
    pub fn show_rows(
        &mut self,
        ui: &mut Controls,
        p: &mut Canvas,
        area: Rect,
        count: usize,
        pitch: f32,
        mut paint: impl FnMut(&mut Controls, &mut Canvas, usize, Rect),
    ) {
        let pitch = pitch.max(1.);
        self.show(ui, p, area, count as f32 * pitch, |ui, p, body| {
            let first = (-body.y / pitch).floor() as usize;
            let end = ((area.h - body.y) / pitch).ceil() as usize;
            for index in first..end.min(count) {
                paint(
                    ui,
                    p,
                    index,
                    rect(body.x, body.y + index as f32 * pitch, body.w, pitch),
                );
            }
        });
    }
    pub fn show(
        &mut self,
        ui: &mut Controls,
        p: &mut Canvas,
        area: Rect,
        content_height: f32,
        paint: impl FnOnce(&mut Controls, &mut Canvas, Rect),
    ) {
        let s = p.scale;
        let stride = p.pixels.width() as usize;
        let r = area.intersection(rect(
            0.,
            0.,
            stride as f32 / s,
            p.pixels.height() as f32 / s,
        ));
        self.bounds = r;
        self.limit = (content_height - r.h).max(0.);
        if self.limit < 0.001 {
            self.limit = 0.;
        }
        let x = (r.x * s).round() as usize;
        let y = (r.y * s).round() as usize;
        let w = ((r.right() * s).round() as usize)
            .min(stride)
            .saturating_sub(x);
        let h = ((r.bottom() * s).round() as usize)
            .min(p.pixels.height() as usize)
            .saturating_sub(y);
        if w == 0 || h == 0 {
            self.grip = None;
            return;
        }
        if self.last_focus != ui.focus {
            if let Some(id) = ui.focus {
                self.reveal(id);
            }
            self.last_focus = ui.focus;
        }
        self.retarget(self.target.clamp(0., self.limit));
        ui.moving |= self
            .displacement
            .advance(0., Spring::new(560., 48.), ui.dt, ui.reduced);
        self.displacement.value = self
            .displacement
            .value
            .clamp(-self.target, self.limit - self.target);
        let dy = self.offset();
        let scroll = self.limit > 0.;
        if !scroll {
            self.grip = None;
        }
        if self.tile.as_ref().map(|t| (t.width(), t.height())) != Some((w as u32, h as u32)) {
            self.tile = Surface::new(w as u32, h as u32);
        }
        let Some(tile) = self.tile.as_mut() else {
            return;
        };
        for j in 0..h {
            let at = (j + y) * stride + x;
            tile.pixels_mut()[j * w..(j + 1) * w].copy_from_slice(&p.pixels.pixels()[at..at + w]);
        }
        let start = ui.hits.len();
        let reflection = ui.theme.reflection;
        ui.theme.reflection = reflection.map(|(x, y)| (x - r.x, y - r.y));
        paint(
            ui,
            &mut Canvas {
                pixels: tile,
                fonts: p.fonts,
                scale: s,
            },
            rect(
                0.,
                -dy,
                (r.w - if scroll { 12. } else { 0. }).max(0.),
                content_height,
            ),
        );
        ui.theme.reflection = reflection;
        for j in 0..h {
            let at = (j + y) * stride + x;
            let top = (dy * s).min(self.edge_fade * s);
            let bottom = ((self.limit - dy) * s).min(self.edge_fade * s);
            let fade =
                ((j as f32 + 0.5) / top.max(0.01)).min(((h - j) as f32 - 0.5) / bottom.max(0.01));
            if fade >= 1. {
                p.pixels.pixels_mut()[at..at + w]
                    .copy_from_slice(&tile.pixels()[j * w..(j + 1) * w]);
            } else {
                let alpha = fade * fade * (3. - 2. * fade);
                let dest = &mut p.pixels.data_mut()[at * 4..(at + w) * 4];
                for (d, v) in dest
                    .iter_mut()
                    .zip(&tile.data()[j * w * 4..(j + 1) * w * 4])
                {
                    *d = ((*v as f32 - *d as f32) * alpha + *d as f32).round() as u8;
                }
            }
        }
        self.rows.clear();
        for hit in &mut ui.hits[start..] {
            self.rows.push((hit.id, hit.rect.shift(0., dy)));
            hit.rect = hit.rect.shift(r.x, r.y).intersection(r);
            if hit.rect.h == 0. {
                hit.rect.y = hit.rect.y.clamp(r.y, r.bottom());
            }
        }
        if scroll {
            p.round(self.thumb(), 1.5, ui.theme.rail);
        }
    }
}

/// Resolve a shortcut against the current focus scope. The host translates
/// Command (macOS) and Control (other platforms) to the same primary flag.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Shortcut {
    pub key: char,
    pub primary: bool,
    pub shift: bool,
}
impl Controls {
    pub fn shortcut_action(
        &self,
        pressed: Shortcut,
        bindings: &[(Shortcut, Id)],
    ) -> Option<crate::Action> {
        if self
            .focus
            .and_then(|id| self.hit(id))
            .is_some_and(|h| h.role == crate::Role::Text)
        {
            return None;
        }
        bindings.iter().find_map(|(binding, id)| {
            (binding.primary == pressed.primary
                && binding.shift == pressed.shift
                && binding.key.eq_ignore_ascii_case(&pressed.key)
                && self.hit(*id).is_some_and(|h| h.state.enabled()))
            .then_some(crate::Action::Activate(*id))
        })
    }
}

/// One tooltip per window. Show only after the pointer rests on a target.
#[derive(Default)]
pub struct Tooltip {
    target: Option<Id>,
    elapsed: f32,
}
impl Tooltip {
    pub fn show(&mut self, ui: &mut Controls, p: &mut Canvas, view: Rect, hints: &[(Id, &str)]) {
        let Some((id, text)) = hints
            .iter()
            .find(|(id, _)| ui.hover == Some(*id) && !ui.dragging(*id))
        else {
            self.target = None;
            return;
        };
        let Some(hit) = ui.hit(*id) else {
            self.target = None;
            return;
        };
        if self.target != Some(*id) {
            self.target = Some(*id);
            self.elapsed = 0.;
        }
        self.elapsed += ui.dt.min(0.1);
        if self.elapsed < 0.5 {
            ui.moving = true;
            return;
        }
        let text_width = p.width(text, 14., crate::FontStyle::Label);
        if text_width + 24. > view.w {
            return;
        }
        let at = Overlays::place(view, hit.rect, text_width + 24., 34., 7.);
        p.surface(at, 11., ui.theme.well, ui.theme, crate::Layer::Popup);
        p.center(text, at, 14., crate::FontStyle::Label, ui.theme.ink);
    }
}
