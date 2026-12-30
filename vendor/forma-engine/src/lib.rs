//! Platform-independent controls, animation and drawing for Forma.
mod motion;
mod paint;
pub use motion::*;
pub use paint::*;
mod controls;
mod scale;
pub use controls::*;
pub use scale::ScaleTrack;

/// RGBA surface for consumers that do not need a separate renderer dependency.
pub use tiny_skia::Pixmap as Surface;

mod material;
pub use material::Finish;

mod detail;
mod icon_motion;
mod icons;
mod pixel;
mod symbols;
pub use icons::Glyph;

mod fields;
pub use fields::*;

mod kitten;
pub use kitten::Kitten;

mod collection;
pub use collection::{ChoiceStyle, Month, YearMonth};
mod display;
mod feedback;
mod shell;
pub use display::*;
pub use feedback::Feedback;
pub use shell::{Signal, SETTINGS_ICON};
mod data;
mod glass;
pub use glass::{Backdrop, HostMaterial, Layer, MaterialCacheStats, SurfaceMode};

mod volume;
pub use volume::Volume;

mod countdown;
pub use countdown::Countdown;

mod time;
pub use time::time_change;

mod commands;
pub use commands::{Command, CommandMenu};

mod color;
pub use color::{contrast, ColorPicker};

mod appearance;
pub use appearance::{Appearance, Material};

mod layout;
pub use layout::{Align, Density, Track};
mod application;
pub use application::{ControlState, Draft, Overlays, ScrollArea, Shortcut, Tooltip};

mod workspace;
pub use workspace::{Dock, DockAreas, DockState, TreeIndex};
mod desktop;
pub use desktop::{History, Hotkey, IntegerField, SplitPane, Toast};

/// Shared clip selection, frame editing, controls and PCM mixing.
pub mod media;

mod design;
pub mod tokens;
pub use design::{CompactMetrics, Corners, Design, MotionTokens, Optics, StatusColors, TypeSize};

mod compact;
pub use compact::{Continuous, GainRow};

mod inspector;
pub use inspector::{ButtonStyle, SettingRow};
