//! An application-owned, integer volume range. No system audio is touched.
//! Reserve `first` for the precise slider and `first + 1` for mute.
use crate::{rect, Action, Canvas, Controls, Id, Rect};
use std::num::NonZeroU16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Volume {
    maximum: NonZeroU16,
    level: u16,
    pub muted: bool,
}
impl Volume {
    pub fn new(maximum: NonZeroU16, level: u16) -> Self {
        Self {
            maximum,
            level: level.min(maximum.get()),
            muted: false,
        }
    }
    pub fn maximum(self) -> u16 {
        self.maximum.get()
    }
    pub fn level(self) -> u16 {
        self.level
    }
    pub fn output(self) -> u16 {
        if self.muted {
            0
        } else {
            self.level
        }
    }
    pub fn set_level(&mut self, value: u16) {
        self.level = value.min(self.maximum())
    }
    pub fn apply(&mut self, first: Id, action: Action) -> bool {
        match action {
            Action::Set(id, v) if id == first && v.is_finite() => self.set_level(v.round() as u16),
            Action::Activate(id) if id == first + 1 => self.muted = !self.muted,
            _ => return false,
        }
        true
    }
}
impl Controls {
    /// A 104 px tall volume row. Store the value in your application and
    /// pass changes to [Volume::apply]. Muting preserves the slider setting.
    pub fn volume(&mut self, p: &mut Canvas, first: Id, area: Rect, value: Volume) {
        self.precise_slider(
            p,
            first,
            rect(area.x, area.y, area.w, 44.),
            "Volume",
            (0., value.maximum() as f32),
            value.level() as f32,
        );
        let mut spoken = format!("{} of {}", value.level(), value.maximum());
        if value.muted {
            spoken.push_str(", muted");
        }
        self.describe(first, spoken);
        self.toggle(
            p,
            first + 1,
            rect(area.x, area.y + 52., area.w, 52.),
            "Mute",
            value.muted,
        );
    }
}
