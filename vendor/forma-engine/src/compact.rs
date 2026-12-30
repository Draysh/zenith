//! Dense editor controls. The app owns the full value, including while muted.
use crate::inspector::fit;
use crate::{mix, rect, Canvas, Controls, FontStyle::*, Glyph, Id, MotionTokens, Rect, Role};

#[derive(Clone, Copy, Debug)]
pub struct Continuous {
    pub min: f32,
    pub max: f32,
    pub value: f32,
    pub key_step: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct GainRow<'a> {
    pub name: &'a str,
    /// Percent of the original level, from zero to 200.
    pub gain: f32,
    pub muted: bool,
}

impl Controls {
    /// A full-width, unquantized slider. Allow 4 px on either end for the grip.
    pub fn compact_slider(
        &mut self,
        p: &mut Canvas,
        id: Id,
        r: Rect,
        name: &str,
        range: Continuous,
    ) {
        let Continuous {
            min,
            max,
            value,
            key_step,
        } = range;
        if !min.is_finite()
            || !(max - min).is_finite()
            || max <= min
            || !value.is_finite()
            || !key_step.is_finite()
            || key_step <= 0.
            || r.w < 1.
        {
            return;
        }
        let value = value.clamp(min, max);
        self.register(id, r, name, Role::Slider { min, max, value });
        self.continuous.insert(id, key_step);
        let t = self.theme;
        let h = self.hover_amount(id);
        let press = self.stroke(id, MotionTokens::SLIDER_PRESS);
        let x = r.x + r.w * (value - min) / (max - min);
        let y = r.cy();
        // Keep the central detent on a full tick, even on a short rail.
        let n = ((r.w / 40.).round().max(1.) as usize) * 10;
        let scale = p.scale;
        let pixel = 1. / scale;
        // Two short, diminishing crests run out from the exact thumb.
        // During scrubbing only the nearest ticks rise, even on a reversal.
        let age = self.fader_age(id, value);
        let reach = (r.w * 0.45).min(60.);
        let width = (1.65 * scale).round().max(1.) * pixel;
        let ticks = (0..=n).map(|i| {
            let at = r.x + r.w * i as f32 / n as f32;
            let tick = if i == n / 2 {
                10.
            } else if i % 5 == 0 {
                7.
            } else {
                4.
            };
            let crest = if age < MotionTokens::WAVE {
                let dist = (at - x).abs() / reach;
                let span = MotionTokens::SLIDER_CREST;
                let phase = ((age - dist * span) / span).clamp(0., 1.);
                (std::f32::consts::PI * phase).sin().powi(2) * (1. - dist).max(0.)
            } else {
                0.
            };
            let near = (1. - (at - x).abs() / 18.).max(0.);
            let shoulder = if self.playful() {
                press * near * near * 4.
            } else {
                0.
            };
            let height = tick + h * 1.5 + crest * 4.5 + shoulder;
            let color = if at <= x {
                mix(t.accent, t.ink, 0.5 * crest)
            } else {
                mix(t.rail, t.secondary, 0.65 * crest)
            };
            (
                rect(
                    (at * scale - width * scale * 0.5).round() * pixel,
                    y - height * 0.5,
                    width,
                    height,
                ),
                color,
            )
        });
        p.round_bars(width * 0.35, ticks);
        let height = 13. + h * 2. + press * 2.;
        let grip = rect(x - 3., y - height / 2., 6., height);
        p.round(grip.inset(-1.), 3., t.paper);
        p.round(grip, 2., mix(t.ink, t.accent, press * 0.28));
    }

    /// Mute and gain in a 168 x 40 editor gutter. The readout is the only rounded value.
    pub fn gain_row(
        &mut self,
        p: &mut Canvas,
        [mute, level]: [Id; 2],
        r: Rect,
        track: GainRow<'_>,
    ) {
        let GainRow { name, gain, muted } = track;
        let t = self.theme;
        let metrics = t.design.compact();
        let button = rect(r.x, r.cy() - 14., 28., 28.);
        let verb = if muted { "Unmute" } else { "Mute" };
        self.register(mute, button, &format!("{verb} {name}"), Role::Choice(muted));
        let h = self.hover_amount(mute);
        let k = self.stroke(mute, self.feel.release);
        let dim = self
            .animate(mute, 5, if muted { 1. } else { 0. }, MotionTokens::MUTE)
            .clamp(0., 1.);
        if h > 0.01 || k > 0.01 {
            p.round(
                button.inset(k),
                metrics.item_radius,
                mix(t.paper, t.face, 0.65 * h + 0.35 * k),
            );
        }
        self.animated_glyph(
            p,
            mute,
            if muted { Glyph::Muted } else { Glyph::Speaker },
            button.cx(),
            button.cy() + k,
            18.,
            if muted {
                t.status.record
            } else {
                mix(t.secondary, t.ink, h)
            },
        );
        let axis = rect(r.x + 34., r.cy() - 1., r.w - 50., 18.);
        let text = if muted {
            "muted".to_owned()
        } else {
            format!("{}%", gain.clamp(0., 200.).round())
        };
        let pos = axis.right() - p.width(&text, metrics.detail, Label);
        let y = r.cy() - 11.;
        p.text(
            &text,
            pos,
            y,
            metrics.detail,
            Label,
            if muted {
                t.status.record
            } else if (gain - 100.).abs() < 0.5 {
                t.secondary
            } else {
                t.ink
            },
        );
        let width = pos - axis.x - 5.;
        let title = fit(p, name, width, metrics.label, Label);
        p.text(
            &title,
            axis.x,
            y,
            metrics.label,
            Label,
            mix(t.ink, t.secondary, dim),
        );
        self.theme.accent = mix(t.accent, t.secondary, dim);
        self.theme.ink = mix(t.ink, t.secondary, dim);
        self.compact_slider(
            p,
            level,
            axis,
            &format!("{name} gain percent"),
            Continuous {
                min: 0.,
                max: 200.,
                value: gain,
                key_step: 1.,
            },
        );
        if gain.is_finite() {
            let mut text = format!("{:.3}", gain.clamp(0., 200.));
            text.truncate(text.trim_end_matches('0').trim_end_matches('.').len());
            text.push('%');
            if muted {
                text.push_str(", muted");
            }
            self.describe(level, text);
        }
        self.theme = t;
    }
}
