//! Compact tracks. The 13px end insets match Controls::pointer and the
//! standard slider, so a detent, the grip and its hit target share one axis.
use crate::{mix, rect, Canvas, Controls, Id, Layer, Rect, Role, Spring};

#[derive(Clone, Copy)]
pub enum ScaleTrack<'a> {
    /// Number of selectable values, including the two ends.
    Steps(usize),
    Ratio,
    Gradient,
    /// One stop per normalized sample.
    Histogram(&'a [f32]),
    Ruler,
}

impl Controls {
    /// Steps and histograms return a zero-based index. Other scales return 0–100.
    pub fn scale_slider(
        &mut self,
        p: &mut Canvas,
        id: Id,
        r: Rect,
        label: &str,
        track: ScaleTrack,
        value: usize,
    ) {
        use ScaleTrack::*;
        let n = match track {
            Steps(n) => n,
            Histogram(values) => values.len(),
            _ => 101,
        };
        if r.w <= 26. || n < 2 {
            return;
        }
        let value = value.min(n - 1);
        let max = (n - 1) as f32;
        self.register(
            id,
            r,
            label,
            Role::Slider {
                min: 0.,
                max,
                value: value as f32,
            },
        );
        let t = self.theme;
        let (left, w, y) = (r.x + 13., r.w - 26., r.cy());
        let target = value as f32 / max;
        let f = if matches!(track, Steps(_)) {
            self.animate(id, 2, target, Spring::new(3400., 105.))
                .clamp(0., 1.)
        } else {
            target
        };
        let x = left + w * f;
        let hover = self.hover_amount(id);
        let press = self.stroke(id, self.feel.release);
        let lift = if self.reduced {
            0.
        } else {
            hover - press * 1.6
        };
        let quiet = mix(t.rail, t.secondary, 0.42);
        match track {
            Steps(_) => {
                self.describe(id, format!("{} of {n}", value + 1));
                p.round(rect(left, y - 1.5, w, 3.), 1.5, quiet);
                if x > left {
                    p.round(rect(left, y - 1.5, x - left, 3.), 1.5, t.accent)
                }
                for i in 0..n {
                    let u = left + w * i as f32 / max;
                    p.round(
                        rect(u - 1.5, y - 7., 3., 14.),
                        1.5,
                        if i <= value { t.accent } else { t.secondary },
                    );
                }
            }
            Ratio => {
                self.describe(id, format!("{value} to {}", 100 - value));
                p.round(rect(left - 5., y - 5., w + 10., 10.), 5., quiet);
                if x > left {
                    p.round(rect(left - 5., y - 5., x - left + 10., 10.), 5., t.accent)
                }
                p.dot(left + w, y, 2.5, t.paper);
            }
            Gradient => {
                self.describe(id, format!("{value}% tint"));
                let low = mix(t.well, t.secondary, 0.18);
                for i in 0..100 {
                    let u = left + w * i as f32 / 100.;
                    p.round(
                        rect(u, y - 7., w / 100. + 0.5, 14.),
                        0.,
                        mix(low, t.accent, i as f32 / 99.),
                    )
                }
                for (u, color) in [(left, low), (left + w, t.accent)] {
                    p.dot(u, y, 7., color)
                }
                p.dot(x, y, 12. + lift, t.paper);
                p.dot(x, y, 10. + lift, t.ink);
                p.dot(x, y, 7. + lift, mix(low, t.accent, f));
                return;
            }
            Histogram(samples) => {
                self.describe(
                    id,
                    format!("Bin {} of {n}, {:.0}%", value + 1, samples[value] * 100.),
                );
                let bar = (w / max * 0.68).min(16.);
                for (i, s) in samples.iter().enumerate() {
                    let u = left + w * i as f32 / max;
                    let h = s.clamp(0., 1.) * 33. + 3.;
                    p.round(
                        rect(u - bar / 2., y - 14. - h, bar, h),
                        2.,
                        if i == value { t.accent } else { quiet },
                    )
                }
                p.round(rect(left, y - 1., w, 2.), 1., quiet);
            }
            Ruler => {
                self.describe(id, format!("{value} px"));
                for i in 0..=50 {
                    let u = left + w * i as f32 / 50.;
                    let h = if i % 5 == 0 { 22. } else { 8. };
                    p.round(
                        rect(u - 1., y - h / 2., 2., h),
                        1.,
                        if u <= x { t.accent } else { quiet },
                    );
                }
            }
        }
        let grip = rect(x - 6., y - 12. - lift, 12., 24. + 2. * lift);
        p.round(grip.inset(-2.), 5., t.paper);
        p.surface(grip, 3., t.ink, t, Layer::Solid);
    }
}
