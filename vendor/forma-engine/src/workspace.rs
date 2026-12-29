//! Two side docks around a flexible canvas. Hosts store the layout, never a gesture.
use crate::{rect, Canvas, ChoiceStyle, Controls, FontStyle, Id, Layer, Rect, SplitPane};

#[derive(Clone, Debug, PartialEq)]
pub struct DockState {
    pub tabs: [Vec<Id>; 2],
    pub selected: [Option<Id>; 2],
    pub widths: [f32; 2],
    pub collapsed: [bool; 2],
}
#[derive(Clone, Copy)]
struct Drag {
    id: Id,
    start: (f32, f32),
    at: (f32, f32),
    moved: bool,
}
/// Two tab strips, two split handles and a drop indicator. IDs belong to the caller.
pub struct Dock {
    tabs: [Vec<Id>; 2],
    selected: [Option<Id>; 2],
    panes: [SplitPane; 2],
    halves: [Rect; 2],
    drag: Option<Drag>,
    max: [f32; 2],
    min_width: f32,
    max_width: f32,
    handles: [Id; 2],
}
pub struct DockAreas {
    pub center: Rect,
    pub panels: [Option<(Id, Rect)>; 2],
}
impl Dock {
    /// Caller supplies unique tab and handle IDs. Use a single tab strip if the
    /// available width cannot accommodate two minimum widths and the canvas.
    pub fn new(tabs: [Vec<Id>; 2], handles: [Id; 2], width: f32, limits: (f32, f32)) -> Self {
        let selected = tabs.each_ref().map(|v| v.first().copied());
        Self {
            tabs,
            selected,
            handles,
            panes: handles.map(|_| SplitPane::new(width, limits.0, limits.1, 0.)),
            halves: Default::default(),
            drag: None,
            max: [limits.1; 2],
            min_width: limits.0,
            max_width: limits.1,
        }
    }
    pub fn state(&self) -> DockState {
        DockState {
            tabs: self.tabs.clone(),
            selected: self.selected,
            widths: self.panes.each_ref().map(|v| v.expanded_width()),
            collapsed: self.panes.each_ref().map(|v| v.collapsed),
        }
    }
    /// Reject stale layouts atomically when the tab set, active tabs or sizes changed.
    pub fn restore(&mut self, state: DockState) -> bool {
        let sorted = |groups: &[Vec<Id>; 2]| {
            let mut ids = groups.iter().flatten().copied().collect::<Vec<_>>();
            ids.sort_unstable();
            ids
        };
        if sorted(&self.tabs) != sorted(&state.tabs)
            || (0..2).any(|i| {
                !(self.min_width..=self.max_width).contains(&state.widths[i])
                    || !state.selected[i]
                        .map_or(state.tabs[i].is_empty(), |id| state.tabs[i].contains(&id))
            })
        {
            return false;
        }
        self.cancel();
        self.tabs = state.tabs;
        self.selected = state.selected;
        for i in 0..2 {
            self.panes[i].resize(state.widths[i]);
            self.panes[i].collapsed = state.collapsed[i]
        }
        true
    }
    pub fn side(&self, id: Id) -> Option<usize> {
        self.tabs.iter().position(|v| v.contains(&id))
    }
    pub fn active(&self, side: usize) -> Option<Id> {
        self.selected.get(side).copied().flatten()
    }
    pub fn open(&self, side: usize) -> bool {
        self.active(side).is_some() && !self.panes[side].collapsed
    }
    pub fn toggle(&mut self, side: usize) {
        if self.active(side).is_some() {
            self.panes[side].collapsed = !self.panes[side].collapsed
        }
    }
    pub fn select(&mut self, id: Id) {
        if let Some(i) = self.side(id) {
            self.selected[i] = Some(id);
            self.panes[i].collapsed = false;
        }
    }
    pub fn place(&mut self, id: Id, side: usize, slot: usize) {
        let Some(old) = self.side(id) else { return };
        if side > 1 {
            return;
        }
        self.tabs[old].retain(|&v| v != id);
        if self.selected[old] == Some(id) {
            self.selected[old] = self.tabs[old].first().copied();
        }
        let i = slot.min(self.tabs[side].len());
        self.tabs[side].insert(i, id);
        self.select(id);
    }
    pub fn cancel(&mut self) {
        self.drag = None;
        for p in &mut self.panes {
            p.cancel()
        }
    }
    pub fn dragging(&self) -> bool {
        self.drag.is_some() || self.panes.iter().any(SplitPane::dragging)
    }
    pub fn resize(&mut self, id: Id, value: f32) -> bool {
        if let Some(i) = self.handles.iter().position(|v| *v == id) {
            if value.is_finite() {
                self.panes[i].resize(value.min(self.max[i]))
            }
            return true;
        }
        false
    }
    fn target(&self, d: Drag) -> Option<(usize, usize)> {
        let side = self
            .halves
            .iter()
            .position(|r| r.contains(d.at.0, d.at.1))?;
        let r = self.halves[side];
        let count = self.tabs[side].len() - usize::from(self.side(d.id) == Some(side));
        let slot = (((d.at.0 - r.x) / r.w) * count as f32).round() as usize;
        Some((side, slot.min(count)))
    }
    /// Let simple tab clicks reach Controls. A drag takes over only after 6 px.
    pub fn pointer(&mut self, ui: &mut Controls, phase: u8, x: f32, y: f32) -> bool {
        if phase == 3 {
            self.cancel();
            return false;
        }
        for i in 0..2 {
            let axis = if i == 0 { 1. } else { -1. };
            if self.panes[i].pointer_axis(ui, self.handles[i], phase, x, y, axis, self.max[i]) {
                return true;
            }
        }
        if phase == 1 {
            self.drag = ui
                .hits
                .iter()
                .find(|h| self.side(h.id).is_some() && h.rect.contains(x, y) && h.state.enabled())
                .map(|hit| Drag {
                    id: hit.id,
                    start: (x, y),
                    at: (x, y),
                    moved: false,
                });
        }
        let Some(mut drag) = self.drag else {
            return false;
        };
        drag.at = (x, y);
        if !drag.moved && (drag.start.0 - x).hypot(drag.start.1 - y) > 6. {
            drag.moved = true;
            ui.cancel_pointer();
        }
        self.drag = (phase != 2).then_some(drag);
        if phase == 2 && drag.moved {
            if let Some((side, slot)) = self.target(drag) {
                self.place(drag.id, side, slot)
            }
        }
        drag.moved
    }
    /// Draw headers and handles. The center retains at least min_center pixels
    /// whenever the viewport fits the two minimum panes and two 24px gutters.
    pub fn show(
        &mut self,
        ui: &mut Controls,
        p: &mut Canvas,
        r: Rect,
        min_center: f32,
        labels: &[(Id, &str)],
    ) -> DockAreas {
        let gap = 24.;
        let mut center = r;
        let mut panels = [None, None];
        let count = (0..2).filter(|&i| self.open(i)).count() as f32;
        let budget = (r.w - min_center - count * gap).max(count * self.min_width);
        let mut widths = [0.; 2];
        for (i, w) in widths.iter_mut().enumerate() {
            if self.open(i) {
                *w = self.panes[i].width()
            }
        }
        let excess = (widths[0] + widths[1] - budget).max(0.);
        if excess > 0. {
            let spare = widths
                .iter()
                .map(|w| (w - self.min_width).max(0.))
                .sum::<f32>();
            for w in &mut widths {
                *w -= excess * (*w - self.min_width).max(0.) / spare.max(0.001)
            }
        }
        for i in 0..2 {
            self.max[i] = (budget - widths[1 - i]).clamp(self.min_width, self.max_width);
            let w = widths[i];
            let zone = w.max(self.min_width);
            let x = if i == 0 { r.x } else { r.right() - zone };
            self.halves[i] = rect(x, r.y, zone, r.h);
            if w <= 0. {
                continue;
            }
            let boundary = if i == 0 { x + w } else { x - gap };
            if i == 0 {
                center.x += w + gap
            }
            center.w -= w + gap;
            let grip = rect(boundary, r.y + 48., gap, r.h - 48.);
            self.panes[i].handle(
                ui,
                p,
                self.handles[i],
                grip,
                if i == 0 {
                    "Left panel width"
                } else {
                    "Right panel width"
                },
            );
            if let Some(hit) = ui.hits.last_mut() {
                hit.role = crate::Role::Slider {
                    min: self.min_width,
                    max: self.max[i],
                    value: w,
                };
            }
            let strip = rect(x, r.y, w, 39.);
            for (j, &id) in self.tabs[i].iter().enumerate() {
                let label = labels
                    .iter()
                    .find(|(k, _)| *k == id)
                    .map_or("", |(_, name)| *name);
                let a = strip.column(j, self.tabs[i].len(), 4.);
                if self.tabs[i].len() == 1 {
                    ui.register(id, a, label, crate::Role::Choice(true));
                    p.text(label, a.x + 5., a.cy(), 16., FontStyle::Label, ui.theme.ink);
                    let ink = crate::mix(ui.theme.secondary, ui.theme.accent, ui.hover_amount(id));
                    for col in 0..2 {
                        for row in 0..3 {
                            p.round(
                                rect(
                                    a.right() - 15. + col as f32 * 5.,
                                    a.cy() - 6. + row as f32 * 5.,
                                    2.,
                                    2.,
                                ),
                                1.,
                                ink,
                            );
                        }
                    }
                } else {
                    ui.choice(
                        p,
                        id,
                        a,
                        label,
                        self.selected[i] == Some(id),
                        ChoiceStyle::Tab,
                    );
                }
                ui.describe(
                    id,
                    if i == 0 {
                        "Left panel. Drag to move."
                    } else {
                        "Right panel. Drag to move."
                    },
                );
            }
            panels[i] = self.selected[i].map(|id| (id, rect(x, r.y + 48., w, r.h - 48.)));
        }
        DockAreas { center, panels }
    }
    /// Paint last, over the panel contents, without registering extra hits.
    pub fn drag_preview(&self, ui: &Controls, p: &mut Canvas, labels: &[(Id, &str)]) {
        let Some(d) = self.drag.filter(|d| d.moved) else {
            return;
        };
        let t = ui.theme;
        let dst = self.target(d);
        for (side, b) in self.halves.iter().enumerate() {
            let color = if dst.is_some_and(|(i, _)| i == side) {
                t.accent
            } else {
                t.secondary
            };
            p.ring(b.inset(1.), 15., 2., color);
            if let Some((i, slot)) = dst {
                if i == side {
                    let n = self.tabs[i].len() - usize::from(self.side(d.id) == Some(side));
                    let x = b.x + 5. + (b.w - 10.) * slot as f32 / n.max(1) as f32;
                    p.round(rect(x - 2., b.y + 6., 4., 28.), 2., t.accent);
                }
            }
        }
        if let Some((_, label)) = labels.iter().find(|(id, _)| *id == d.id) {
            let tag = rect(d.at.0 - 51., d.at.1 - 44., 102., 37.);
            p.surface(tag, 13., t.well, t, Layer::Popup);
            p.center(label, tag, 16., FontStyle::Label, t.ink);
        }
    }
}

/// Preorder index for virtual trees. IDs remain stable as branches open or filter.
/// A filter includes matching descendants and their ancestors without modifying
/// the user's expansion state. A depth of zero also works for a flat table.
#[derive(Default)]
pub struct TreeIndex {
    entries: Vec<(Id, usize, String)>,
    open: std::collections::BTreeSet<Id>,
    query: String,
    dirty: bool,
    rows: Vec<(Id, usize)>,
}
impl TreeIndex {
    pub fn new(rows: impl IntoIterator<Item = (Id, usize, String)>) -> Self {
        Self {
            entries: rows
                .into_iter()
                .map(|(id, depth, text)| (id, depth, text.to_lowercase()))
                .collect(),
            dirty: true,
            ..Self::default()
        }
    }
    pub fn expanded(&self, id: Id) -> bool {
        self.open.contains(&id)
    }
    pub fn toggle(&mut self, id: Id) {
        if !self.open.insert(id) {
            self.open.remove(&id);
        }
        self.dirty = true;
    }
    pub fn rows(&mut self, query: &str) -> &[(Id, usize)] {
        if self.dirty || self.query != query {
            self.query = query.to_owned();
            self.dirty = false;
            self.rows.clear();
            let lower = query.to_lowercase();
            let terms: Vec<_> = lower.split_whitespace().collect();
            let mut hidden_at = None;
            let mut ancestors: Vec<(Id, usize, bool)> = Vec::new();
            for (id, depth, name) in &self.entries {
                let (id, depth) = (*id, *depth);
                if terms.is_empty() {
                    if hidden_at.is_some_and(|d| d < depth) {
                        continue;
                    }
                    self.rows.push((id, depth));
                    hidden_at = (!self.expanded(id)).then_some(depth);
                } else {
                    while ancestors.last().is_some_and(|a| a.1 >= depth) {
                        ancestors.pop();
                    }
                    let ok = terms.iter().all(|word| name.contains(word));
                    if ok {
                        for (parent, d, seen) in &mut ancestors {
                            if !*seen {
                                self.rows.push((*parent, *d));
                                *seen = true
                            }
                        }
                        self.rows.push((id, depth));
                    }
                    ancestors.push((id, depth, ok));
                }
            }
        }
        &self.rows
    }
}
