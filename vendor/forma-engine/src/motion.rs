//! Unit-mass damped springs. Both the curve editor and the keys use this solution.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Spring {
    pub stiffness: f32,
    pub damping: f32,
}
impl Spring {
    pub const fn new(stiffness: f32, damping: f32) -> Self {
        assert!(stiffness > 0. && damping > 0.);
        Self { stiffness, damping }
    }
    // Return displacement and velocity relative to a stationary target.
    fn solve(self, t: f32, x: f32, v: f32) -> (f32, f32) {
        let a = self.damping / 2.;
        let q = self.stiffness - a * a;
        let (c, s) = if q.abs() < 0.0001 {
            let e = (-a * t).exp();
            (e, t * e)
        } else if q > 0. {
            let w = q.sqrt();
            let e = (-a * t).exp();
            (e * (w * t).cos(), e * (w * t).sin() / w)
        } else {
            let w = (-q).sqrt();
            let u = ((w - a) * t).exp();
            let b = ((-a - w) * t).exp();
            ((u + b) * 0.5, (u - b) * 0.5 / w)
        };
        (
            x * c + (v + a * x) * s,
            v * c - (self.stiffness * x + a * v) * s,
        )
    }
    pub fn sample(self, t: f32) -> f32 {
        1. + self.solve(t, -1., 0.).0
    }
    /// Preview time in seconds, for the editor's range of parameters.
    pub fn duration(self) -> f32 {
        for i in (84..=2000).rev() {
            if (self.sample(i as f32 * 0.005) - 1.).abs() >= 0.01 {
                return (i / 4 + 1) as f32 * 0.02;
            }
        }
        0.44
    }
    pub fn css(self) -> String {
        let t = self.duration();
        let mut points = (0..60)
            .map(|i| format!("{:.4}", self.sample(i as f32 * t / 60.)))
            .collect::<Vec<_>>();
        points.push("1".into());
        format!("@media (prefers-reduced-motion: no-preference) {{\n  .spring {{ transition: transform {:.0}ms linear({}); }}\n}}",t*1000.,points.join(", "))
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Motion {
    pub value: f32,
    pub velocity: f32,
}
impl Motion {
    pub fn at(value: f32) -> Self {
        Self {
            value,
            velocity: 0.,
        }
    }
    /// Changing target mid-flight keeps the current position and velocity.
    pub fn advance(&mut self, goal: f32, spring: Spring, dt: f32, reduced: bool) -> bool {
        if reduced || dt > 5. {
            *self = Self::at(goal);
            return false;
        }
        if self.value == goal && self.velocity == 0. {
            return false;
        }
        let (x, v) = spring.solve(dt.max(0.), self.value - goal, self.velocity);
        if x.abs() < 0.0008 && v.abs() < 0.012 {
            *self = Self::at(goal);
            return false;
        }
        self.value = goal + x;
        self.velocity = v;
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matches_at_different_refresh_rates() {
        let s = Spring::new(320., 12.);
        for rate in [60, 120, 240, 280] {
            let mut m = Motion::at(0.);
            for _ in 0..rate / 4 {
                m.advance(1., s, 1. / rate as f32, false);
            }
            assert!((m.value - s.sample(0.25)).abs() < 0.0001);
        }
    }
    #[test]
    fn reversal_and_rest() {
        let s = Spring::new(500., 35.);
        let mut m = Motion::at(0.);
        m.advance(1., s, 0.04, false);
        let v = m.velocity;
        m.advance(0., s, 0., false);
        assert_eq!(m.velocity, v);
        m.advance(0., s, 0., true);
        assert_eq!((m.value, m.velocity), (0., 0.));
    }
    #[test]
    fn critical_under_and_over() {
        for d in [4., 20., 75.] {
            let s = Spring::new(100., d);
            assert_eq!(s.sample(0.), 0.);
            assert!((s.sample(s.duration()) - 1.).abs() < 0.011);
        }
    }
}

/// Shared response curves. Components can override the key return without
/// altering the fast downstroke, hover, or detents throughout a project.
#[derive(Clone, Copy, Debug)]
pub struct Feel {
    pub contact: Spring,
    pub release: Spring,
    pub glide: Spring,
    pub latch: Spring,
    pub hover: Spring,
}
impl Default for Feel {
    fn default() -> Self {
        Self {
            contact: Spring::new(7400., 142.),
            release: Spring::new(1936., 51.),
            glide: Spring::new(1120., 51.),
            latch: Spring::new(1780., 57.),
            hover: Spring::new(850., 52.),
        }
    }
}
