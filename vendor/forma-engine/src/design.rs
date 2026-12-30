//! Portable design decisions for a window or a subtree of controls.
//! All sizes are logical pixels. Device scaling belongs to the host.
use crate::{Appearance, Controls, Density, Ink};

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum TypeSize {
    Small,
    #[default]
    Regular,
    Large,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Corners {
    Crisp,
    /// Keep the native radius of each component and motion finish.
    #[default]
    Natural,
    Round,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Optics {
    Clear,
    #[default]
    Balanced,
    Frosted,
}

/// State colors remain legible independently of the brand accent.
/// Pair each with a word or icon when it carries meaning.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct StatusColors {
    pub success: Ink,
    pub warning: Ink,
    pub danger: Ink,
    pub record: Ink,
}
impl StatusColors {
    pub const fn new(light: bool) -> Self {
        if light {
            Self {
                success: 0x116742,
                warning: 0x854900,
                danger: 0xb02522,
                record: 0xb31040,
            }
        } else {
            Self {
                success: 0x79e0b0,
                warning: 0xffca76,
                danger: 0xff9088,
                record: 0xff6986,
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Design {
    pub density: Density,
    pub text: TypeSize,
    pub corners: Corners,
    pub optics: Optics,
    /// Secondary gestures and celebrations. Host reduced motion always wins.
    pub playful: bool,
}
impl Default for Design {
    fn default() -> Self {
        Self {
            density: Density::Standard,
            text: TypeSize::Regular,
            corners: Corners::Natural,
            optics: Optics::Balanced,
            playful: true,
        }
    }
}
impl Design {
    /// Apply to a controls instance before begin. No global mutable settings.
    pub fn apply(self, ui: &mut Controls, appearance: Appearance, light: bool) {
        appearance.apply(ui, light);
        ui.theme.design = self;
    }
    /// Scale a custom text size by one step, retaining a 12 px minimum.
    pub fn size(self, regular: f32) -> f32 {
        (regular
            + match self.text {
                TypeSize::Small => -1.,
                TypeSize::Regular => 0.,
                TypeSize::Large => 2.,
            })
        .max(12.)
    }
    pub fn caption(self) -> f32 {
        self.size(13.)
    }
    pub fn label(self) -> f32 {
        self.size(16.)
    }
    pub fn body(self) -> f32 {
        self.size(17.)
    }
    pub fn title(self) -> f32 {
        self.size(24.)
    }
    pub fn row(self) -> f32 {
        self.density.height()
    }
    pub fn gap(self) -> f32 {
        self.density.gap()
    }
    pub fn padding(self) -> f32 {
        self.gap() + 8.
    }
    /// Resolve once for a surface and reuse for its nested rings.
    pub fn radius(self, natural: f32) -> f32 {
        natural.max(0.)
            * match self.corners {
                Corners::Crisp => 0.52,
                Corners::Natural => 1.,
                Corners::Round => 1.65,
            }
    }
}
impl Controls {
    pub fn playful(&self) -> bool {
        self.theme.design.playful && !self.reduced
    }
}

/// Resolved measurements for inspectors, toolbar buttons and popup menus.
/// All values are logical pixels. The caller chooses final bounds so artwork
/// and host-owned focus and input targets use exactly the same geometry.
#[derive(Clone, Copy, PartialEq, Debug)]
#[non_exhaustive]
pub struct CompactMetrics {
    pub label: f32,
    pub detail: f32,
    pub action: f32,
    pub icon: f32,
    pub icon_gap: f32,
    pub control_radius: f32,
    pub item_radius: f32,
    pub popup_radius: f32,
    pub popup_inset: f32,
    /// Suggested pitch for a single-line choice or context action.
    pub row: f32,
    /// Suggested pitch for a label with a second line of detail or error text.
    pub summary_row: f32,
}

impl CompactMetrics {
    /// Taller actions get a larger label. Narrow toolbars retain caption size.
    pub fn button_label(self, height: f32) -> f32 {
        if height >= 40. {
            self.action
        } else {
            self.label
        }
    }

    /// Reserve both outer margins once, even for a long list.
    pub fn popup_height(self, count: usize, with_details: bool) -> f32 {
        if count == 0 {
            return 0.;
        }
        let pitch = if with_details {
            self.summary_row
        } else {
            self.row
        };
        2. * self.popup_inset + pitch * count as f32
    }
    /// Row bounds shared with [`Controls::compact_choices`] and
    /// [`Controls::compact_menu`]. Returns None for an empty or missing row.
    pub fn popup_row(self, bounds: crate::Rect, count: usize, index: usize) -> Option<crate::Rect> {
        let area = bounds.inset(self.popup_inset);
        if index >= count || area.w <= 0. || area.h <= 0. {
            return None;
        }
        let h = area.h / count as f32;
        Some(crate::rect(area.x, area.y + index as f32 * h, area.w, h))
    }
}

impl Design {
    /// Resolve editor sizing once per layout pass. Hosts may choose a fixed row
    /// height instead of using the recommendation. Recompute when preferences change.
    ///
    /// ```
    /// use forma_engine::{rect, Controls, Density};
    /// let mut ui = Controls::default();
    /// ui.theme.design.density = Density::Compact;
    /// let m = ui.theme.design.compact();
    /// let popup = rect(12., 20., 260., m.popup_height(2, false));
    /// let second = m.popup_row(popup, 2, 1).unwrap();
    /// assert_eq!(second.bottom(), popup.bottom() - m.popup_inset);
    /// ```
    pub fn compact(self) -> CompactMetrics {
        let row = self.row() - 8.;
        CompactMetrics {
            label: self.caption(),
            detail: self.size(11.5),
            action: self.size(15.),
            icon: 16.,
            icon_gap: 7.,
            control_radius: self.radius(9.),
            item_radius: self.radius(8.),
            popup_radius: self.radius(14.),
            popup_inset: 6.,
            row,
            summary_row: row + 12.,
        }
    }
}

/// Shared desktop timings, in seconds, and unit-mass spring curves.
/// Use [`Controls::playful`] before scheduling a secondary effect. For primary
/// interactions use [`Controls::animate`] so interrupted springs maintain
/// velocity and reduced motion snaps directly to the target.
pub struct MotionTokens;
impl MotionTokens {
    /// Default delay when crossing a toolbar. Use [`Controls::set_icon_dwell`]
    /// to adjust the timing for a particular surface.
    pub const ICON_DWELL: f32 = 0.085;
    pub const ICON_RETRIGGER: f32 = 0.320;
    /// Lifetime of one committed-change wave, including the last slider tick.
    pub const WAVE: f32 = 0.440;
    pub const SLIDER_CREST: f32 = Self::WAVE * 0.5;
    pub const GLASS_RELEASE: f32 = 0.390;
    /// Start delays for play, single frame, cut and end buttons respectively.
    pub const TRANSPORT_DELAYS: [f32; 4] = [0., 0.042, 0.086, 0.128];
    pub const TRANSPORT_HOP: f32 = 0.216;
    pub const PLAY_PAUSE: crate::Spring = crate::Spring::new(340., 27.);
    pub const MEDIA_PRESS: crate::Spring = crate::Spring::new(580., 33.);
    pub const SLIDER_PRESS: crate::Spring = crate::Spring::new(610., 34.);
    pub const MUTE: crate::Spring = crate::Spring::new(450., 36.);
}
