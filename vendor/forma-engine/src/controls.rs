use crate::{mix, rect, Canvas, FontStyle::*, Ink, Motion, Rect, Spring};
use crate::{pixel::SliderTrack, Feel, Finish, Glyph};
use crate::{ControlState, Layer, MotionTokens};
use std::collections::{BTreeMap, BTreeSet};

pub type Id = u32;

/// The position is one-based and includes matches outside the visible page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandOption {
    pub query: Id,
    pub key: Id,
    pub position: usize,
    pub total: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SliderMode {
    Direct,
    Linked,
    Comet,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    Button,
    Text,
    Checkbox(bool),
    Dropdown(bool),
    Toggle(bool),
    Choice(bool),
    /// A cyclic numeric column, with independent up/down stepping.
    Wheel {
        count: u8,
        value: u8,
    },
    Slider {
        min: f32,
        max: f32,
        value: f32,
    },
}
#[derive(Clone, Debug)]
pub struct Hit {
    pub id: Id,
    pub rect: Rect,
    pub label: String,
    pub role: Role,
    pub state: ControlState,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Activate(Id),
    Set(Id, f32),
}
#[derive(Clone, Copy)]
pub struct Theme {
    pub design: crate::Design,
    pub status: crate::StatusColors,
    pub glass: bool,
    /// Use the refractive variant when glass is enabled.
    pub liquid: bool,
    /// Pointer highlight in logical pixels, supplied by Controls::begin.
    pub reflection: Option<(f32, f32)>,
    pub paper: Ink,
    pub ink: Ink,
    pub secondary: Ink,
    pub well: Ink,
    pub face: Ink,
    pub edge: Ink,
    pub rail: Ink,
    pub accent: Ink,
}
impl Theme {
    pub fn new(light: bool, accent: Ink) -> Self {
        if light {
            Self {
                design: Default::default(),
                status: crate::StatusColors::new(light),
                glass: false,
                liquid: false,
                reflection: None,
                paper: 0xf7f5ef,
                ink: 0x16161b,
                secondary: 0x585761,
                well: 0xdeddd9,
                face: 0xffffff,
                edge: 0xc2c0bd,
                rail: 0xb3b2b4,
                accent,
            }
        } else {
            Self {
                design: Default::default(),
                status: crate::StatusColors::new(light),
                glass: false,
                liquid: false,
                reflection: None,
                paper: 0x080809,
                ink: 0xf8f8f6,
                secondary: 0xb8b8bf,
                well: 0x171719,
                face: 0x39393e,
                edge: 0x454549,
                rail: 0x4b4b50,
                accent,
            }
        }
    }
    pub fn dark(self) -> bool {
        self.paper < self.ink
    }
}
impl Default for Theme {
    fn default() -> Self {
        Self::new(false, 0xb0aaff)
    }
}

/// Portable style for a key row. Travel controls the maximum inward motion of each side in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyStyle {
    pub travel: f32,
    pub release: Spring,
    pub backlight: bool,
}
impl Default for KeyStyle {
    fn default() -> Self {
        Self {
            travel: 2.,
            release: Feel::default().release,
            backlight: true,
        }
    }
}
#[derive(Clone, Copy)]
struct SwitchDrag {
    id: Id,
    origin: f32,
    start: f32,
    position: f32,
    dragging: bool,
}

#[derive(Default)]
pub struct Controls {
    pub theme: Theme,
    pub feel: Feel,
    pub finish: Finish,
    waves: BTreeMap<Id, f32>,
    switch_drag: Option<SwitchDrag>,
    grab_offset: f32,
    pub(crate) continuous: BTreeMap<Id, f32>,
    page_steps: BTreeMap<Id, u16>,
    pub(crate) options: BTreeMap<Id, CommandOption>,
    pub(crate) wheels: crate::time::Wheels,
    release_waves: BTreeSet<Id>,
    pub reduced: bool,
    pub hits: Vec<Hit>,
    descriptions: BTreeMap<Id, String>,
    pub focus: Option<Id>,
    pub hover: Option<Id>,
    cursor: Option<(f32, f32)>,
    held: Option<Id>,
    keyboard: BTreeSet<Id>,
    taps: BTreeSet<Id>,
    icon_dwell: Option<f32>,
    icon_ages: BTreeMap<Id, f32>,
    last_hover: Option<Id>,
    last_focus: Option<Id>,
    motion: BTreeMap<(Id, u8), Motion>,
    // Live hover springs only. The flag records a visit in the previous frame.
    hovers: BTreeMap<Id, (Motion, bool)>,
    selections: BTreeMap<Id, (Motion, bool)>,
    strokes: BTreeMap<Id, (Motion, bool)>,
    pub(crate) dt: f32,
    pub moving: bool,
}
impl Controls {
    /// Delay in seconds before a new hover starts an icon gesture on this
    /// surface. Zero starts immediately. Negative or non-finite values restore
    /// [`MotionTokens::ICON_DWELL`]. Press and keyboard focus skip the delay.
    pub fn set_icon_dwell(&mut self, seconds: f32) {
        self.icon_dwell = (seconds.is_finite() && seconds >= 0.).then_some(seconds);
    }

    /// Set both surface and mechanics. Individual springs remain editable.
    pub fn finish_as(&mut self, finish: Finish) {
        self.finish = finish;
        self.feel = finish.feel();
    }

    pub fn hit(&self, id: Id) -> Option<&Hit> {
        self.hits.iter().find(|h| h.id == id)
    }
    fn at(&self, x: f32, y: f32) -> Option<Id> {
        self.hits
            .iter()
            .rev()
            .find(|h| h.rect.contains(x, y))
            .filter(|h| h.state.enabled())
            .map(|h| h.id)
    }
    pub fn pressed(&self, id: Id) -> bool {
        self.keyboard.contains(&id) || (self.held == Some(id) && self.hover == Some(id))
    }
    pub fn dragging(&self, id: Id) -> bool {
        self.held == Some(id)
    }
    pub fn pointer(&mut self, phase: u8, x: f32, y: f32) -> Option<Action> {
        self.hover = self.at(x, y);
        self.cursor = self.hover.map(|_| (x, y));
        if phase == 1 {
            self.keyboard.clear();
            self.focus = None;
            self.wheels.cancel();
            self.held = self.hover;
            if let Some(id) = self.held {
                self.taps.insert(id);
            }
        }
        if phase == 3 {
            self.cancel_pointer();
            return None;
        }
        let id = self.held?;
        if phase == 2 {
            self.held = None;
        }
        let (role, r) = self
            .hit(id)
            .filter(|h| h.state.enabled())
            .map(|h| (h.role, h.rect))?;
        if let Role::Wheel { count, value } = role {
            let inside = self.hover == Some(id);
            let change = self.wheels.pointer(id, phase, y, r, (value, count), inside);
            if phase == 2 && inside && change.is_none() {
                self.focus = Some(id)
            }
            return change;
        }
        if let Role::Toggle(on) = role {
            if phase == 1 && x > r.right() - 56. && r.w >= 56. {
                let start = self
                    .motion
                    .get(&(id, 1))
                    .map_or(if on { 1. } else { 0. }, |m| m.value.clamp(0., 1.));
                self.switch_drag = Some(SwitchDrag {
                    id,
                    origin: x,
                    start,
                    position: start,
                    dragging: false,
                });
            }
            if let Some(drag) = self.switch_drag.as_mut().filter(|d| d.id == id) {
                let delta = x - drag.origin;
                drag.dragging |= delta.abs() > 3.;
                if drag.dragging {
                    drag.position = (drag.start + delta / 24.).clamp(0., 1.);
                    let target = drag.position >= 0.5;
                    if phase == 2 {
                        self.switch_drag = None;
                        let inside = y >= r.y - 14.
                            && y <= r.bottom() + 14.
                            && x >= r.right() - 80.
                            && x <= r.right() + 24.;
                        return (inside && target != on).then_some(Action::Activate(id));
                    }
                    return None;
                }
                if phase == 2 {
                    self.switch_drag = None;
                }
            }
        }
        if let Role::Slider { min, max, value } = role {
            // Keep the next key on the range the pointer just adjusted.
            if phase == 1 {
                self.focus = Some(id);
            }
            if self.continuous.contains_key(&id) {
                if phase == 2 && self.release_waves.contains(&id) {
                    self.illuminate(id);
                }
                let fraction = ((x - r.x) / r.w.max(1.)).clamp(0., 1.);
                return Some(Action::Set(id, min + fraction * (max - min)));
            }
            let pad = 13.;
            let span = (r.w - 2. * pad).max(1.);
            if phase == 1 {
                // Pick up a grip at the actual contact point. Bare tracks seek immediately.
                let offset = x - (r.x + pad + span * (value - min) / (max - min));
                self.grab_offset = if offset.abs() <= pad && r.h < 70. {
                    offset
                } else {
                    0.
                };
            }
            let amount = ((x - self.grab_offset - r.x - pad) / span).clamp(0., 1.);
            return Some(Action::Set(id, (min + amount * (max - min)).round()));
        }
        if phase == 2 && self.hover == Some(id) {
            if self.release_waves.contains(&id) {
                self.illuminate(id)
            }
            return Some(Action::Activate(id));
        }
        None
    }
    pub fn cancel_pointer(&mut self) {
        self.held = None;
        self.switch_drag = None;
        self.wheels.cancel();
        self.hover = None;
        self.cursor = None;
    }
    // A transient action may reuse its ID for a different operation. Never
    // let the old press commit the new operation, or interrupt another drag.
    pub(crate) fn retire_action(&mut self, id: Id) {
        if self.held == Some(id) {
            self.held = None;
        }
        if self.focus == Some(id) {
            self.focus = None;
        }
        if self.hover == Some(id) {
            self.hover = None;
        }
        self.keyboard.remove(&id);
        self.taps.remove(&id);
        self.hovers.remove(&id);
        self.strokes.remove(&id);
        self.selections.remove(&id);
    }
    pub fn cancel(&mut self) {
        self.cancel_pointer();
        self.keyboard.clear();
        self.icon_ages.clear();
        self.taps.clear();
    }
    /// Release a key without firing its action, for example on a focus change.
    pub fn cancel_key(&mut self, id: Id) {
        self.keyboard.remove(&id);
        self.taps.remove(&id);
    }
    pub fn key(&mut self, id: Id, down: bool) -> Option<Action> {
        if down && self.hit(id).is_some_and(|h| h.state.enabled()) && self.keyboard.insert(id) {
            self.taps.insert(id);
        }
        if !down && self.keyboard.remove(&id) && self.hit(id).is_some_and(|h| h.state.enabled()) {
            if self.release_waves.contains(&id) {
                self.illuminate(id)
            }
            return Some(Action::Activate(id));
        }
        None
    }
    /// Keyboard and accessibility increment for continuous sliders.
    pub fn slider_step(&self, id: Id) -> Option<f32> {
        self.continuous.get(&id).copied()
    }
    /// Override the default ten increments per page after drawing a slider.
    /// The override lasts for this frame, like the range itself.
    pub fn set_page_steps(&mut self, id: Id, steps: u16) {
        if steps > 0
            && self
                .hit(id)
                .is_some_and(|h| matches!(h.role, Role::Slider { .. }))
        {
            self.page_steps.insert(id, steps);
        }
    }
    pub fn page_steps(&self, id: Id) -> u16 {
        self.page_steps.get(&id).copied().unwrap_or(10)
    }
    /// The same absolute edit for assistive tools and host-owned numeric inputs.
    /// Continuous sliders keep sub-step values, even after a keyboard nudge.
    pub fn range_value(&self, id: Id, value: f64) -> Option<Action> {
        if !value.is_finite() {
            return None;
        }
        let bounded = match self.hit(id).filter(|h| h.state.enabled())?.role {
            Role::Wheel { count, .. } if count > 0 => value.round().clamp(0., f64::from(count - 1)),
            Role::Slider { min, max, .. } if min.is_finite() && max.is_finite() && max >= min => {
                let v = if self.continuous.contains_key(&id) {
                    value
                } else {
                    value.round()
                };
                v.clamp(f64::from(min), f64::from(max))
            }
            _ => return None,
        };
        Some(Action::Set(id, bounded as f32))
    }
    /// Position and logical identity of a currently painted command result.
    pub fn command_option(&self, id: Id) -> Option<CommandOption> {
        self.options.get(&id).copied()
    }
    pub fn step(&self, id: Id, direction: i32) -> Option<Action> {
        match self.hit(id).filter(|h| h.state.enabled())?.role {
            Role::Slider { min, max, value } => {
                let step = self.slider_step(id).unwrap_or(1.);
                let next = match direction {
                    -100000 => min,
                    100000 => max,
                    d => value + d as f32 * step,
                };
                Some(Action::Set(id, next.clamp(min, max)))
            }
            Role::Wheel { count, value } => {
                if count == 0 {
                    return None;
                }
                let n = i32::from(count);
                let next = match direction {
                    -100000 => 0,
                    100000 => n - 1,
                    d => (i32::from(value) + d % n).rem_euclid(n),
                };
                Some(Action::Set(id, next as f32))
            }
            _ => None,
        }
    }
    /// Advance within an embedded panel. At an edge, return false so the host can move focus out.
    pub fn tab_within(&mut self, reverse: bool) -> bool {
        self.wheels.prefix = None;
        let current = self.hits.iter().position(|h| Some(h.id) == self.focus);
        let mut available = self
            .hits
            .iter()
            .enumerate()
            .filter(|(_, h)| h.state.enabled());
        let next = if reverse {
            available.rfind(|(i, _)| current.is_none_or(|j| *i < j))
        } else {
            available.find(|(i, _)| current.is_none_or(|j| *i > j))
        };
        if let Some((_, hit)) = next {
            self.keyboard.clear();
            self.focus = Some(hit.id);
            true
        } else {
            false
        }
    }
    pub fn tab(&mut self, reverse: bool) {
        if !self.tab_within(reverse) {
            self.focus = None;
            self.tab_within(reverse);
        }
    }

    /// Apply presentation and interaction policy to a group of controls.
    /// Hosts should expose Hit::state to their own accessibility trees.
    pub fn with_state(&mut self, state: ControlState, draw: impl FnOnce(&mut Self)) {
        let start = self.hits.len();
        let original = self.theme;
        if !state.enabled() {
            let t = &mut self.theme;
            t.design.playful = false;
            t.ink = mix(t.paper, t.ink, 0.5);
            t.accent = mix(t.paper, t.accent, 0.45);
            t.secondary = mix(t.paper, t.secondary, 0.6);
            t.reflection = None;
        } else if matches!(state, ControlState::Invalid | ControlState::Destructive) {
            let warning = original.status.danger;
            self.theme.accent = warning;
            self.theme.ink = warning;
        }
        draw(self);
        self.theme = original;
        for h in &mut self.hits[start..] {
            if h.state == ControlState::Ready || !state.enabled() {
                h.state = state;
            }
            if !h.state.enabled() {
                if self.focus == Some(h.id) {
                    self.focus = None;
                }
                if self.held == Some(h.id) {
                    self.held = None;
                    self.switch_drag = None;
                }
                if self.hover == Some(h.id) {
                    self.hover = None;
                }
                self.keyboard.remove(&h.id);
            }
        }
    }
    pub fn begin(&mut self, dt: f32) {
        self.dt = dt.max(0.);
        self.theme.reflection = if self.reduced || self.hover.is_none() {
            None
        } else {
            self.cursor
        };
        let playful = self.playful();
        // Virtual rows can disappear in the middle of a hover. Discard
        // their springs instead of resuming stale highlights on reentry.
        self.hovers.retain(|_, (_, seen)| std::mem::take(seen));
        self.strokes.retain(|_, (_, seen)| std::mem::take(seen));
        self.selections.retain(|_, (_, seen)| std::mem::take(seen));
        self.icon_ages.retain(|&id, age| {
            if !playful || (*age < 0. && self.hover != Some(id)) {
                return false;
            }
            *age += self.dt;
            *age < Glyph::MOTION_STEPS as f32 * Glyph::STEP_MS as f32 / 1000.
        });
        self.waves.retain(|_, t| {
            *t += self.dt;
            *t < MotionTokens::WAVE && playful
        });
        self.moving = false;
        self.continuous.clear();
        self.options.clear();
        self.page_steps.clear();
        self.release_waves.clear();
        self.descriptions.clear();
        self.hits.clear()
    }
    /// Optional context for a control, refreshed on each draw. Keeps the
    /// short action name stable as its data changes.
    pub fn describe(&mut self, id: Id, text: impl Into<String>) {
        self.descriptions.insert(id, text.into());
    }
    pub fn description(&self, id: Id) -> Option<&str> {
        self.descriptions.get(&id).map(String::as_str)
    }
    pub fn register(&mut self, id: Id, r: Rect, label: &str, role: Role) {
        debug_assert!(self.hit(id).is_none());
        self.hits.push(Hit {
            id,
            rect: r,
            label: label.into(),
            role,
            state: ControlState::Ready,
        })
    }
    /// Draw a one-shot gesture for a registered control. Wait briefly on
    /// hover so crossing a toolbar doesn't set the whole row in motion.
    #[allow(clippy::too_many_arguments)]
    pub fn animated_glyph(
        &mut self,
        p: &mut Canvas,
        id: Id,
        glyph: Glyph,
        x: f32,
        y: f32,
        size: f32,
        ink: Ink,
    ) {
        let mut phase = 0.;
        if self.playful() && !matches!(glyph, Glyph::Custom(_)) {
            let press = self.taps.contains(&id);
            let focus = self.focus == Some(id) && self.last_focus != self.focus;
            let enter = self.hover == Some(id) && self.last_hover != self.hover;
            if press || focus {
                let age = self.icon_ages.entry(id).or_default();
                if *age < 0. || (press && *age > MotionTokens::ICON_RETRIGGER) {
                    *age = 0.
                }
            } else if enter {
                self.icon_ages
                    .entry(id)
                    .or_insert(-self.icon_dwell.unwrap_or(MotionTokens::ICON_DWELL));
            }
            if let Some(age) = self.icon_ages.get(&id) {
                phase = (*age * 1000. / Glyph::STEP_MS as f32).max(0.);
                self.moving = true;
            }
        }
        p.glyph_at(glyph, x, y, size, ink, phase);
    }
    pub fn finish(&mut self, p: &mut Canvas) {
        self.keyboard
            .retain(|id| self.hits.iter().any(|h| h.id == *id && h.state.enabled()));
        self.last_hover = self.hover;
        self.last_focus = self.focus;
        self.taps.clear();
        if let Some(hit) = self.focus.and_then(|id| self.hit(id)).filter(|h| {
            h.rect.h > 0.
                && h.rect.w > 0.
                && h.state.enabled()
                && !matches!(h.role, Role::Text | Role::Wheel { .. })
        }) {
            p.ring(
                hit.rect.inset(-crate::tokens::FOCUS_OFFSET),
                self.theme.design.radius(11.),
                crate::tokens::FOCUS_WIDTH,
                crate::tokens::readable(
                    self.theme.accent,
                    self.theme.paper,
                    crate::tokens::CONTROL_CONTRAST,
                ),
            )
        }
    }
    pub fn animate(&mut self, id: Id, channel: u8, goal: f32, s: Spring) -> f32 {
        let m = self.motion.entry((id, channel)).or_insert(Motion::at(goal));
        self.moving |= m.advance(goal, s, self.dt, self.reduced);
        m.value
    }
    pub fn hover_amount(&mut self, id: Id) -> f32 {
        let over = self.hover == Some(id);
        let (m, seen) = if over {
            self.hovers.entry(id).or_default()
        } else if let Some(state) = self.hovers.get_mut(&id) {
            state
        } else {
            return 0.;
        };
        let active = m.advance(over as u8 as f32, self.feel.hover, self.dt, self.reduced);
        self.moving |= active;
        *seen = over || active;
        m.value
    }
    /// Blend the old and new row highlights. Call once per visible row each
    /// frame, with a stable item ID. A recycled row starts at its true state.
    pub fn selection_amount(&mut self, id: Id, on: bool) -> f32 {
        let goal = u8::from(on) as f32;
        let (m, seen) = self
            .selections
            .entry(id)
            .or_insert((Motion::at(goal), true));
        *seen = true;
        self.moving |= m.advance(goal, Spring::new(900., 60.), self.dt, self.reduced);
        m.value.clamp(0., 1.)
    }

    // Keep velocity during a reversal. Supply a minimum stroke only when
    // down and up both arrived before the next presentation.
    pub(crate) fn stroke(&mut self, id: Id, release: Spring) -> f32 {
        let held = self.pressed(id);
        let tapped = self.taps.contains(&id) && !held && !self.reduced;
        let (m, seen) = if held || tapped {
            self.strokes.entry(id).or_default()
        } else if let Some(state) = self.strokes.get_mut(&id) {
            state
        } else {
            return 0.;
        };
        if tapped && m.value < 0.57 {
            *m = Motion::at(0.57);
        }
        let active = m.advance(
            u8::from(held) as f32,
            if held { self.feel.contact } else { release },
            self.dt,
            self.reduced,
        );
        if m.value > 1. {
            *m = Motion::at(1.);
        }
        *seen = held || active;
        self.moving |= active;
        m.value.clamp(-0.74, 1.)
    }

    /// A fixed hit box and a moving face. The returned rect carries the legend.
    pub fn keycap(
        &mut self,
        p: &mut Canvas,
        id: Id,
        r: Rect,
        label: &str,
        primary: bool,
        release: Spring,
    ) -> Rect {
        let travel = if primary { 1.2 } else { 2. };
        self.key_face(
            p,
            id,
            r,
            label,
            primary,
            KeyStyle {
                travel,
                release,
                backlight: true,
            },
        )
    }

    fn key_face(
        &mut self,
        p: &mut Canvas,
        id: Id,
        r: Rect,
        label: &str,
        primary: bool,
        style: KeyStyle,
    ) -> Rect {
        self.register(id, r, label, Role::Button);
        let t = self.theme;
        let over = self.hover_amount(id);
        let travel = self.stroke(id, style.release);
        let pressure = travel.clamp(0., 1.);
        // Shrink in place on contact. All sides move equally and the hit box stays fixed.
        let amount = if self.reduced {
            0.
        } else {
            style.travel.clamp(0., r.h.min(r.w) * 0.12) * travel - 0.45 * over * (1. - pressure)
        };
        let face = r.inset(amount);
        let rad = t
            .design
            .radius(self.finish.pick(face.h * 0.5, (face.h * 0.25).min(18.), 7.));
        let base = if primary {
            t.ink
        } else {
            mix(t.well, t.face, 0.16)
        };
        let hover = mix(base, if primary { t.accent } else { t.ink }, over * 0.075);
        let color = mix(
            hover,
            t.accent,
            pressure * if primary { 0.26 } else { 0.29 },
        );
        p.moving_surface(
            face,
            rad,
            color,
            t,
            if primary { Layer::Solid } else { Layer::Button },
            (travel != 0. && travel != 1.) || (over != 0. && over != 1.),
        );
        if self.playful() && !primary {
            p.glass_catch(face, rad, t, pressure);
        }
        // Keep the label area clear. Two pixels slip out at the corners
        // and return to the face when a button is released.
        if primary && self.playful() && face.w > 64. {
            let energy = (over * 0.52 + pressure + (-travel).max(0.) * 2.).min(1.);
            if energy > 0.02 {
                for sign in [-1., 1.] {
                    let x = face.cx() + sign * (face.w * 0.5 - 9. + energy * 7.);
                    let y = face.cy() - sign * (face.h * 0.5 - 4. + energy * 5.);
                    p.spark(x, y, energy * 4.2, t.accent);
                    p.pixel(x - sign * 9., y - sign * 4., energy * 3., t.accent);
                }
            }
        }
        face
    }

    /// Momentary action without any app-specific painting.
    pub fn button(&mut self, p: &mut Canvas, id: Id, r: Rect, label: &str) {
        let face = self.keycap(p, id, r, label, true, self.feel.release);
        p.center(
            label,
            face,
            self.theme.design.label(),
            Label,
            self.theme.paper,
        );
    }

    /// A shortcut row. The accent passes from one label to the next on release.
    pub fn key_row(
        &mut self,
        p: &mut Canvas,
        first: Id,
        r: Rect,
        labels: &[&str],
        style: KeyStyle,
    ) {
        if labels.is_empty() {
            return;
        }
        let n = labels.len() as f32;
        let gap = ((r.w * 0.026).clamp(7., 14.) + self.theme.design.gap() - 10.).max(5.);
        let side = (r.w - (n - 1.) * gap) / n;
        let h = r.h.min(side);
        if side < 20. || h < 24. {
            return;
        }
        let t = self.theme;
        for (i, label) in labels.iter().enumerate() {
            let id = first + i as Id;
            self.release_waves.insert(id);
            let cap = rect(r.x + (side + gap) * i as f32, r.cy() - h / 2., side, h);
            let face = self.key_face(p, id, cap, label, false, style);
            let size = side.min(h);
            let travel = self.strokes.get(&id).map_or(0., |(m, _)| m.value);
            let power = self
                .animate(
                    id,
                    2,
                    if style.backlight { 1. } else { 0. },
                    self.feel.glide,
                )
                .clamp(0., 1.);
            let mut level = travel.clamp(0., 1.);
            let mut hop: f32 = 0.;
            if style.backlight && self.playful() {
                for (&source, &elapsed) in self.waves.range(first..first + labels.len() as u32) {
                    let distance = id.abs_diff(source);
                    if distance > 3 {
                        continue;
                    }
                    let f = (elapsed - 0.042 * distance as f32) / 0.31;
                    if (0.0..1.).contains(&f) {
                        // The legend rides the leading edge of its own light,
                        // passing a smaller impulse on to the next key.
                        let gain = 1. - 0.19 * distance as f32;
                        level = level.max(gain * (f * std::f32::consts::PI).sin().powi(2));
                        let phase = (f * 1.34).min(1.);
                        hop = hop.max(gain * 4. * phase * (1. - phase));
                    }
                    self.moving = true;
                }
            }
            let letter = (size * 0.33).clamp(14., 42.);
            let pulse = level * power;
            let rise = hop
                * power
                * (1. - travel.clamp(0., 1.))
                * size.min(94.)
                * self.finish.pick(0.055, 0.043, 0.02);
            p.center(
                label,
                face.shift(0., -rise),
                letter,
                Display,
                mix(t.ink, t.accent, pulse),
            );
            // The ripple passes through the row at a fixed speed, including
            // the spaces between keys. Multiple notes share the same baseline.
            if size >= 42. && power > 0.01 {
                let unit = (size / 15.).min(7.);
                for j in -3i32..=3 {
                    let local = j as f32 * 0.09;
                    let mut energy = travel.clamp(0., 1.) * (1. - local.abs() * 2.2);
                    if !self.reduced {
                        for (&source, &elapsed) in
                            self.waves.range(first..first + labels.len() as u32)
                        {
                            let distance = (id as f32 - source as f32 + local).abs();
                            let phase = (elapsed - distance * 0.056) / 0.24;
                            if (0.0..1.).contains(&phase) {
                                energy = energy.max(
                                    (phase * std::f32::consts::PI).sin().powi(2)
                                        * (1. - distance * 0.145),
                                );
                            }
                        }
                    }
                    let offset = if self.reduced {
                        0.
                    } else {
                        energy * size * 0.09
                    };
                    let x = face.cx() + j as f32 * unit;
                    let y = face.cy() + size * 0.286 - offset;
                    let c = mix(t.well, t.accent, power * (0.24 + 0.76 * energy));
                    let d = unit * (0.4 + 0.21 * energy);
                    if self.playful() && j == 0 && energy > 0.65 {
                        p.spark(x, y, d, c)
                    } else {
                        p.pixel(x, y, d, c)
                    }
                }
            }
        }
    }

    // A compact glass face and a keyboard row both respond to a release
    // inside the hit area. Register each frame so cancelled taps stay quiet.
    pub(crate) fn release_age(&mut self, id: Id) -> f32 {
        self.release_waves.insert(id);
        self.wave_age(id)
    }

    pub(crate) fn wave_age(&mut self, id: Id) -> f32 {
        let age = self.waves.get(&id).copied().unwrap_or(1.);
        self.moving |= age < MotionTokens::WAVE;
        age
    }

    /// Trigger a wave from a key on a successful release.
    pub fn illuminate(&mut self, id: Id) {
        if self.playful() {
            self.waves.insert(id, 0.);
        }
    }

    // Elapsed seconds for a short response to a *committed* change. A hover
    // preview or a cancelled drag must not start a celebration. Reversals
    // replace the previous cue, and begin() drops expired waves.
    pub(crate) fn change_age(&mut self, id: Id, target: f32) -> f32 {
        let was = self.motion.insert((id, 12), Motion::at(target));
        if was.is_some_and(|v| v.value != target) && self.playful() && self.dt < MotionTokens::WAVE
        {
            self.waves.insert(id, self.dt);
        }
        self.wave_age(id)
    }

    // A held fader compresses its immediate neighbours. Let the ripple
    // travel only after release, even if the pointer paused before lifting.
    pub(crate) fn fader_age(&mut self, id: Id, value: f32) -> f32 {
        self.release_waves.insert(id);
        if self.dragging(id) || self.pressed(id) {
            self.waves.remove(&id);
            self.motion.insert((id, 12), Motion::at(value));
            1.
        } else {
            self.change_age(id, value)
        }
    }

    pub fn toggle(&mut self, p: &mut Canvas, id: Id, r: Rect, label: &str, on: bool) {
        self.toggle_with_icon(p, id, r, label, on, None)
    }

    /// Opt into a nine-pixel mark for this switch. Glyph::Cat wakes on hover
    /// and jumps across the track. None is the ordinary unmarked switch.
    pub fn toggle_with_icon(
        &mut self,
        p: &mut Canvas,
        id: Id,
        r: Rect,
        label: &str,
        on: bool,
        icon: Option<Glyph>,
    ) {
        self.register(id, r, label, Role::Toggle(on));
        let t = self.theme;
        let hover = self.hover_amount(id);
        let drag = self.switch_drag.filter(|d| d.id == id && d.dragging);
        let target = if on { 1. } else { 0. };
        let age = self.change_age(id, target);
        let f = if let Some(d) = drag {
            self.motion.insert((id, 1), Motion::at(d.position));
            d.position
        } else {
            self.animate(id, 1, target, self.feel.latch)
        };
        let color = self.animate(id, 3, f.clamp(0., 1.), self.feel.glide);
        let down = self.animate(
            id,
            2,
            if self.pressed(id) || drag.is_some() {
                1.
            } else {
                0.
            },
            self.feel.contact,
        );
        p.text(label, r.x, r.cy(), t.design.body(), Body, t.ink);
        let h = self.finish.pick(30., 28., 26.) + if icon.is_some() { 2. } else { 0. };
        // Keep exactly 24 px of travel for every shape and for pointer pickup.
        let width = if icon.is_some() { 56. } else { h + 24. };
        let track = rect(r.right() - width, r.cy() - h / 2., width, h);
        let base = if t.dark() {
            t.rail
        } else {
            mix(t.rail, t.ink, 0.31)
        };
        let bg = mix(mix(base, t.ink, hover * 0.09), t.accent, color);
        let rad = t.design.radius(self.finish.pick(h / 2., 12., 7.));
        p.moving_surface(
            track,
            rad,
            bg,
            t,
            Layer::Solid,
            f != target || color != target || (hover != 0. && hover != 1.),
        );
        let speed = self.motion[&(id, 1)].velocity;
        let progress = f.clamp(0., 1.);
        if self.playful() {
            p.glass_catch(track, rad, t, progress);
        }
        let jump = if !self.playful() {
            0.
        } else {
            4. * progress * (1. - progress)
        };
        let x = track.cx() + 24. * (f.clamp(-0.02, 1.02) - 0.5);
        let y = track.cy() - jump * self.finish.pick(6., 4., 2.);
        let fg = if t.dark() {
            if color > 0.28 {
                t.paper
            } else {
                t.ink
            }
        } else {
            0xffffff
        };
        match icon {
            None => {
                // Stretch along the direction of travel, then tuck in on landing.
                // The center stays under a dragging finger even at half travel.
                let glide = jump * self.finish.pick(1., 0.8, 0.45);
                let press = if self.reduced {
                    0.
                } else {
                    down + 0.25 * hover
                };
                let d = h - 8.;
                // Compress on landing, then give back the last bit of height.
                // Keep the thumb clear of the track rim even at the extremes.
                let settle = if drag.is_none() {
                    let phase = ((age - 0.070) / 0.25).clamp(0., 1.);
                    (std::f32::consts::TAU * phase).sin()
                        * (1. - phase)
                        * self.finish.pick(2.6, 2., 0.8)
                } else {
                    0.
                };
                let w = d + 6. * glide + 2. * press + settle;
                let height = d - 2. * glide - 2. * press - settle;
                let cy = track.cy() - 2. * glide + settle * 0.5;
                p.moving_surface(
                    rect(x - w / 2., cy - height / 2., w, height),
                    t.design.radius(self.finish.pick(height / 2., 8., 4.)),
                    fg,
                    t,
                    Layer::Solid,
                    f != target
                        || color != target
                        || settle != 0.
                        || (down != 0. && down != 1.)
                        || (hover != 0. && hover != 1.),
                );
            }
            Some(Glyph::Cat) => {
                let blink = (0.16..0.23).contains(&age);
                let awake = (progress > 0.55 || hover > 0.55) && !blink && down < 0.65;
                let lean = (speed * 0.14).clamp(-2., 2.);
                let squash = if self.reduced {
                    0.
                } else {
                    down + if blink { 0.58 } else { 0. }
                };
                p.cat((x, y + 1.4 * squash), lean, squash, awake, fg);
                if t.design.playful && progress > 0.67 {
                    let k = (progress - 0.67) / 0.33;
                    p.spark(track.x + 13., track.cy() + 1., k * (3.3 + hover), fg);
                    p.pixel(track.x + 20., track.cy() - 5., k * 2., fg);
                } else if t.design.playful && progress < 0.33 {
                    let u = 1. - progress / 0.33;
                    for j in 0..2 {
                        let x = track.right() - 18. + j as f32 * 6.;
                        p.pixel(x, y + 3. - j as f32 * 5., 2.3 * u, mix(bg, fg, 0.66));
                    }
                }
            }
            Some(mark) => self.animated_glyph(p, id, mark, x, y + down, 18., fg),
        }
        if age < MotionTokens::WAVE {
            for (lag, dx, dy) in [(0.01, -10., -18.), (0.06, 2., -22.), (0.12, 12., -14.)] {
                let v = ((age - lag) / 0.30).clamp(0., 1.);
                let d = (v * std::f32::consts::PI).sin() * 3.2;
                let k = 1. - (1. - v).powi(3);
                if d > 0.1 {
                    let px = x + dx * k;
                    let py = track.cy() - 7. + dy * k;
                    if icon.is_some() || dx == 2. {
                        p.spark(px, py, d, t.accent)
                    } else {
                        p.pixel(px, py, d * 0.8, t.accent)
                    }
                }
            }
            self.moving = true;
        }
    }
    pub fn segments(
        &mut self,
        p: &mut Canvas,
        first: Id,
        r: Rect,
        labels: &[&str],
        selected: Option<usize>,
    ) {
        self.segments_with_icons(p, first, r, labels, &[], selected)
    }

    /// Icons are optional and independent of label text and localization.
    pub fn segments_with_icons(
        &mut self,
        p: &mut Canvas,
        first: Id,
        r: Rect,
        labels: &[&str],
        icons: &[Glyph],
        selected: Option<usize>,
    ) {
        if labels.is_empty() || r.w < 14. || r.h < 12. {
            return;
        }
        let selected = selected.filter(|&i| i < labels.len());
        let t = self.theme;
        let count = labels.len() as f32;
        let slot = (r.w - 10.) / count;
        let rad = t
            .design
            .radius(self.finish.pick(r.h / 2., 14., 6.))
            .min(r.h / 2.);
        let icon_size = if slot < 95. { 15. } else { 18. };
        let gap = if slot < 95. { 5. } else { 8. };
        let base_size = t.design.size(if r.h <= 38. {
            13.
        } else {
            (slot * 0.166).clamp(13., 17.)
        });
        let has_icons = icons.len() == labels.len()
            && slot >= 62.
            && labels
                .iter()
                .all(|l| p.width(l, base_size, Label) + icon_size + gap <= slot - 7.);
        let prev = self
            .motion
            .insert((first, 10), Motion::at(selected.map_or(-1., |i| i as f32)));
        if let (Some(old), Some(index)) = (prev, selected) {
            if old.value != index as f32 && self.playful() && self.dt < MotionTokens::WAVE {
                self.waves.insert(first + index as Id, self.dt);
            }
        }
        if self.finish != Finish::Precise {
            p.surface(r, rad, t.well, t, Layer::Field);
        }
        // Keep the seat where it was when a custom value clears selection.
        let previous = self.motion.get(&(first, 4)).map_or(0., |m| m.value);
        let target = selected.map_or(previous, |x| x as f32);
        let position = self.animate(first, 4, target, self.feel.glide);
        let presence = self
            .animate(
                first,
                5,
                if selected.is_some() { 1. } else { 0. },
                self.feel.latch,
            )
            .clamp(0., 1.);
        let speed = self.motion[&(first, 4)].velocity;
        let drift = (speed * self.finish.pick(0.9, 0.35, 0.)).clamp(-14., 14.);
        let compression = selected.is_some_and(|i| self.pressed(first + i as Id));
        let press = self.animate(
            first,
            6,
            if compression { 1. } else { 0. },
            self.feel.contact,
        );
        let inset = if self.reduced { 0. } else { press * 1.1 };
        if presence > 0.01 {
            let x = (r.x + 5. + slot * position).clamp(r.x + 4., r.right() - 4. - slot);
            let start = (x - drift.max(0.)).max(r.x + 4.);
            let end = (x + slot - drift.min(0.)).min(r.right() - 4.);
            if self.finish == Finish::Precise {
                let w = slot * 0.35;
                p.round(
                    rect(x + (slot - w) / 2., r.bottom() - 5., w, 2.),
                    1.,
                    mix(t.paper, t.accent, presence),
                );
            } else {
                let seat = rect(start, r.y + 4., end - start, r.h - 8.).inset(inset);
                p.surface(
                    seat,
                    (rad - 4.).max(1.),
                    mix(t.well, mix(t.face, t.accent, 0.11 + press * 0.17), presence),
                    t,
                    Layer::Button,
                );
            }
        }
        for (i, label) in labels.iter().enumerate() {
            let id = first + i as Id;
            let active = selected == Some(i);
            let cell = rect(r.x + 5. + slot * i as f32, r.y + 2., slot, r.h - 4.);
            self.register(id, cell, label, Role::Choice(active));
            let hover = self.hover_amount(id);
            let arrival = (1. - (position - i as f32).abs() * 1.8).clamp(0., 1.);
            let led = self
                .animate(id, 2, if active { arrival } else { 0. }, self.feel.latch)
                .clamp(0., 1.);
            let pressure = self.animate(
                id,
                3,
                if self.pressed(id) { 1. } else { 0. },
                self.feel.contact,
            );
            let mut size = base_size;
            let mut width = p.width(label, size, Label);
            let icon = has_icons;
            let room = slot
                - if self.finish == Finish::Balanced {
                    24.
                } else {
                    14.
                };
            if !icon && width > room {
                size *= (room / width).clamp(0.7, 1.);
                width = p.width(label, size, Label);
            }

            let a = (arrival * presence).max(hover * 0.7);
            let marker = !icon && self.finish == Finish::Balanced;
            let offset = if icon {
                (icon_size + gap) / 2.
            } else if marker {
                6. * led
            } else {
                0.
            };
            let text = cell.shift(offset, 0.);
            let age = self.waves.get(&id).copied().unwrap_or(1.);
            if active && age < MotionTokens::WAVE {
                self.moving = true
            }
            let beat = if active {
                ((age - 0.04) / 0.38).clamp(0., 1.)
            } else {
                1.
            };
            let hop = (beat * std::f32::consts::PI).sin().max(0.);
            if icon {
                let x = text.cx() - width / 2. - gap - icon_size / 2.;
                let lift = if self.reduced {
                    0.
                } else {
                    hop * self.finish.pick(6., 4.5, 3.) + hover * 2. - pressure * 2.
                };
                let y = cell.cy() - lift;
                self.animated_glyph(
                    p,
                    id,
                    icons[i],
                    x,
                    y,
                    icon_size,
                    mix(t.secondary, t.accent, a.max(led)),
                );
                if hop > 0.02 {
                    for side in [-1., 1.] {
                        let d = hop * 2.4;
                        p.spark(x + side * (8. + beat * 4.), y - 3. - beat * 6., d, t.accent);
                    }
                }
            }
            let ink = if self.finish == Finish::Precise {
                t.accent
            } else {
                t.ink
            };
            p.center(
                label,
                text,
                size,
                Label,
                mix(mix(t.secondary, ink, a), t.accent, 0.33 * pressure),
            );
            if marker && led > 0.1 {
                let x = text.cx() - p.width(label, size, Label) / 2. - 10.;
                let d = led * 5.8;
                if self.playful() && active {
                    let spread = led * (1. - led) * 4.;
                    for dy in [-1., 1.] {
                        let s = spread * 2.7;
                        p.round(
                            rect(x - s / 2., text.cy() + dy * spread * 9. - s / 2., s, s),
                            0.35,
                            t.accent,
                        )
                    }
                }
                p.round(
                    rect(x - d / 2., text.cy() - d / 2., d, d),
                    d * 0.14,
                    t.accent,
                );
            }
        }
    }

    pub fn slider(
        &mut self,
        p: &mut Canvas,
        id: Id,
        r: Rect,
        label: &str,
        range: (f32, f32),
        value: f32,
    ) {
        self.draw_slider(p, id, r, label, range, (value, SliderMode::Direct));
    }
    /// Use the fine tick track with the surrounding controls' current finish.
    pub fn precise_slider(
        &mut self,
        p: &mut Canvas,
        id: Id,
        r: Rect,
        label: &str,
        range: (f32, f32),
        value: f32,
    ) {
        let saved = (self.finish, self.feel);
        self.finish_as(Finish::Precise);
        self.slider(p, id, r, label, range, value);
        (self.finish, self.feel) = saved;
    }

    /// External updates follow this finish's spring while the active drag
    /// stays under the pointer. Semantics always expose the chosen value.
    pub fn linked_slider(
        &mut self,
        p: &mut Canvas,
        id: Id,
        r: Rect,
        label: &str,
        range: (f32, f32),
        value: f32,
    ) {
        self.draw_slider(p, id, r, label, range, (value, SliderMode::Linked));
    }

    /// A special linked slider with a star and a persistent comet tail.
    pub fn comet_slider(
        &mut self,
        p: &mut Canvas,
        id: Id,
        r: Rect,
        label: &str,
        range: (f32, f32),
        value: f32,
    ) {
        self.draw_slider(p, id, r, label, range, (value, SliderMode::Comet));
    }

    fn draw_slider(
        &mut self,
        p: &mut Canvas,
        id: Id,
        r: Rect,
        label: &str,
        range: (f32, f32),
        (value, mode): (f32, SliderMode),
    ) {
        let (min, max) = range;
        if max <= min || r.w <= 26. {
            return;
        }
        let value = value.clamp(min, max);
        self.register(id, r, label, Role::Slider { min, max, value });
        let t = self.theme;
        let over = self.hover_amount(id);
        let down = self.animate(
            id,
            1,
            if self.dragging(id) { 1. } else { 0. },
            self.feel.latch,
        );
        let display = if mode == SliderMode::Direct {
            value
        } else if self.dragging(id) {
            self.motion.insert((id, 9), Motion::at(value));
            value
        } else {
            self.animate(id, 9, value, self.feel.glide)
        };
        let fraction = (display.clamp(min, max) - min) / (max - min);
        // Long, widely spaced detents ease into their selected positions.
        // Continuous tracks and the transport always report the current value.
        let displayed = if self.dragging(id) {
            // A detent can ease on a keypress, but never lag the pointer.
            if max - min <= 12. {
                self.motion.insert((id, 2), Motion::at(fraction));
            }
            fraction
        } else if max - min <= 12. {
            self.animate(id, 2, fraction, Spring::new(3400., 105.))
                .clamp(0., 1.)
        } else {
            fraction
        };
        let x = r.x + 13. + (r.w - 26.) * displayed;
        let touch = if self.reduced {
            0.
        } else {
            (over * 0.33 + down).min(1.)
        };
        let trail = if self.playful() {
            self.animate(id, 11, displayed, Spring::new(380., 31.))
        } else {
            self.motion.insert((id, 11), Motion::at(displayed));
            displayed
        };
        let wake = ((displayed - trail) * 9.).clamp(-1., 1.);
        SliderTrack {
            comet: mode == SliderMode::Comet && t.design.playful,
            center: x,
            wake,
            touch,
            finish: self.finish,
            theme: t,
        }
        .draw(p, r);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_handoff_is_continuous_bounded_and_quiet_on_reentry() {
        let mut ui = Controls::default();
        ui.begin(0.);
        assert_eq!(ui.selection_amount(1, true), 1.);
        assert_eq!(ui.selection_amount(2, false), 0.);
        ui.begin(0.04);
        let from = ui.selection_amount(1, false);
        let to = ui.selection_amount(2, true);
        assert!(to > 0. && from < 1. && (from + to - 1.).abs() < 0.0001);
        ui.begin(0.);
        assert_eq!(ui.selection_amount(2, false), to);
        ui.reduced = true;
        ui.begin(0.01);
        assert_eq!(ui.selection_amount(2, false), 0.);
        assert!(!ui.moving);
        ui.reduced = false;
        for id in 3..4096 {
            ui.begin(0.016);
            assert_eq!(ui.selection_amount(id, true), 1.);
            assert!(ui.selections.len() <= 2 && !ui.moving);
        }
        ui.begin(0.016);
        assert_eq!(ui.selection_amount(1, false), 0.);
    }

    #[test]
    fn virtual_rows_only_retain_active_hover_springs() {
        let mut ui = Controls::default();
        for row in 0..4096 {
            ui.begin(0.016);
            assert_eq!(ui.hover_amount(row), 0.);
            assert_eq!(ui.stroke(row, ui.feel.release), 0.);
            assert!(ui.strokes.is_empty());
        }
        assert!(ui.motion.is_empty() && ui.hovers.is_empty());
        for row in 0..4096 {
            ui.hover = Some(row);
            ui.begin(0.016);
            let amount = ui.hover_amount(row);
            assert!(amount > 0. && amount < 1.);
            assert!(ui.hovers.len() <= 2);
        }
        ui.hover = None;
        ui.begin(0.016);
        assert!(ui.hover_amount(4095) > 0.);
        ui.begin(1.);
        assert_eq!(ui.hover_amount(4095), 0.);
        ui.begin(0.016);
        assert!(ui.hovers.is_empty() && !ui.moving);
    }
}
