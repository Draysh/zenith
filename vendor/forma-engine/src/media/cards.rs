//! Clip affordances stay legible on light and dark footage. The host owns the
//! pixels underneath, hit targets never move with the animation.
use crate::{mix, rect, Canvas, Controls, Glyph, Id, Rect, Role, Spring, Theme};

pub const FAVORITE_STAR: Glyph = Glyph::Favorite;

impl Controls {
    pub fn clip_favorite(&mut self, p: &mut Canvas, id: Id, r: Rect, on: bool) {
        self.register(
            id,
            r,
            if on { "Unstar clip" } else { "Star clip" },
            Role::Choice(on),
        );
        let h = self.hover_amount(id);
        let k = self.stroke(id, self.feel.release);
        let target = if on { 1. } else { 0. };
        let a = self.animate(id, 5, target, Spring::new(285., 23.));
        let age = self.change_age(id, target);
        let x = r.cx();
        let y = r.cy() + k * 1.5;
        let gold = 0xffdb77;
        let size = (r.w.min(r.h) - 2.).min(30.);
        let face = mix(0x171820, 0x37373f, h);
        p.dot(x, y, size * 0.5, face);
        // Hop, land, rebound. A pair of motes leave the shoulders at
        // different times. Never replay on a pre-starred card's first frame.
        let hop = |start: f32, span: f32| {
            let u = ((age - start) / span).clamp(0., 1.);
            4. * u * (1. - u)
        };
        let lift = if on {
            4. * hop(0., 0.235) + 1.2 * hop(0.235, 0.135)
        } else {
            0.
        };
        p.glyph(
            FAVORITE_STAR,
            x,
            y - lift,
            18.,
            mix(mix(0xd0d0da, 0xffffff, h), gold, a),
        );
        if on && age < 0.44 && size >= 24. {
            for (sign, delay) in [(1., 0.045), (-1., 0.13)] {
                let u = ((age - delay) / 0.30).clamp(0., 1.);
                let energy = 4. * u * (1. - u);
                let px = x + sign * (size * 0.28 + 3. * u);
                let py = y - 2. - 6. * energy + 5. * u;
                p.spark(px, py, 2.3 * energy, mix(face, gold, energy.sqrt()));
            }
        }
    }

    pub fn clip_pick(&mut self, p: &mut Canvas, id: Id, r: Rect, on: bool) {
        self.register(
            id,
            r,
            if on { "Deselect clip" } else { "Select clip" },
            Role::Choice(on),
        );
        let h = self.hover_amount(id);
        let k = self.stroke(id, self.feel.release);
        let a = self.animate(id, 12, if on { 1. } else { 0. }, Spring::new(400., 26.));
        let t = self.theme;
        let d = r.w.min(r.h).min(22.) - 2. * k;
        let b = rect(r.cx() - d / 2., r.cy() - d / 2., d, d);
        let bg = mix(0x171820, t.accent, a);
        p.round(b, 6., bg);
        p.ring(b, 6., 1.5, mix(mix(0xbdbec8, 0xffffff, h), t.accent, a));
        let ink = if crate::contrast(t.accent, 0) > crate::contrast(t.accent, 0xffffff) {
            0
        } else {
            0xffffff
        };
        if a > 0.02 {
            p.glyph(
                Glyph::Done,
                b.cx(),
                b.cy() + 2. * (1. - a),
                14.,
                mix(bg, ink, a),
            );
        }
    }
}

impl Canvas<'_> {
    /// Paint inside a strip at least 8 logical pixels high.
    pub fn clip_progress(&mut self, r: Rect, fraction: f32, t: Theme) {
        let w = (r.w - 8.).max(0.);
        let played = w * fraction.clamp(0., 1.);
        let y = r.cy();
        self.round(rect(r.x, y - 3., r.w, 6.), 3., 0x191922);
        self.round(rect(r.x + 2., y - 1.5, played + 2., 3.), 1.5, t.accent);
        self.round(rect(r.x + played, y - 4., 8., 8.), 2., 0xffffff);
    }

    /// The library's one resident, perched behind a small stack of frames.
    pub fn empty_clips(&mut self, r: Rect, t: Theme) {
        let (x, y) = (r.cx().round(), r.cy().round());
        for i in [2, 1, 0] {
            let a = i as f32;
            let b = rect(x - 34. + a * 5., y - 10. - a * 5., 68. - a * 10., 42.);
            self.round(b, 7., mix(t.paper, t.ink, 0.16 - a * 0.035));
            self.ring(b, 7., 1., mix(t.paper, t.ink, 0.32 - a * 0.06));
        }
        self.cat((x, y - 25.), 0., 0., true, t.ink);
        for dx in [-1., 1.] {
            self.round(rect(x + dx * 8. - 3., y - 20., 6., 4.), 1., t.ink);
            for j in 0..4 {
                self.round(
                    rect(x + dx * 27. - 2., y - 3. + 8. * j as f32, 4., 4.),
                    0.,
                    t.paper,
                );
            }
        }
        self.glyph(Glyph::Play, x + 1., y + 11., 18., t.accent);
        self.spark(x + 30., y - 28., 2., t.accent);
        self.spark(x - 43., y + 8., 1., t.secondary);
    }
}
