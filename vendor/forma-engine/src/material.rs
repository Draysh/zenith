//! Geometry and response for the same controls. No simulated depth or lighting.
use crate::{Feel, Spring};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Finish {
    Fluid,
    #[default]
    Balanced,
    Precise,
}
impl Finish {
    pub fn feel(self) -> Feel {
        match self {
            Self::Fluid => Feel {
                contact: Spring::new(3600., 116.),
                release: Spring::new(720., 46.),
                glide: Spring::new(630., 42.),
                latch: Spring::new(920., 47.),
                hover: Spring::new(580., 46.),
            },
            Self::Balanced => Feel::default(),
            Self::Precise => Feel {
                contact: Spring::new(12100., 200.),
                release: Spring::new(3600., 104.),
                glide: Spring::new(3100., 102.),
                latch: Spring::new(4900., 122.),
                hover: Spring::new(2100., 91.),
            },
        }
    }
    pub(crate) fn pick(self, fluid: f32, balanced: f32, precise: f32) -> f32 {
        match self {
            Self::Fluid => fluid,
            Self::Balanced => balanced,
            Self::Precise => precise,
        }
    }
}
