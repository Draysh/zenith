//! Portable appearance settings, independent of application or interaction state.
use crate::{ColorPicker, Controls, Finish, Ink, Theme};

/// Backdrop treatment, independent of control geometry and response.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    Solid,
    Glass,
    Liquid,
}

/// A reusable pair of accent colors, material and interaction finish.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Appearance {
    pub dark_accent: Ink,
    pub light_accent: Ink,
    pub material: Material,
    pub finish: Finish,
}

impl Appearance {
    /// Derive the two accents from one sRGB value against Forma's standard backgrounds.
    pub fn from_ink(ink: Ink, material: Material, finish: Finish) -> Self {
        let picker = ColorPicker::new(ink);
        Self {
            dark_accent: picker.accent(false),
            light_accent: picker.accent(true),
            material,
            finish,
        }
    }
    /// Apply before Controls::begin. This leaves focus, pointer capture, animations
    /// and the host's reduced-motion preference intact.
    pub fn apply(self, ui: &mut Controls, light: bool) {
        ui.theme = Theme {
            design: ui.theme.design,
            glass: self.material != Material::Solid,
            liquid: self.material == Material::Liquid,
            ..Theme::new(
                light,
                if light {
                    self.light_accent
                } else {
                    self.dark_accent
                },
            )
        };
        ui.finish_as(self.finish);
    }
}
impl Theme {
    pub fn material(&self) -> Material {
        if !self.glass {
            Material::Solid
        } else if self.liquid {
            Material::Liquid
        } else {
            Material::Glass
        }
    }
}
