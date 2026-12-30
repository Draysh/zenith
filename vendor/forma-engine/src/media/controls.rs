use super::{ClipGrid, Sequence, Transport};
use crate::{
    mix, rect, Canvas, Controls, FontStyle::*, Glyph, Id, Item, Layer, MotionTokens, Rect, Role,
};

/// Format a source or output frame as minutes, seconds and frames.
pub fn timecode(frame: u32, fps: u32) -> String {
    let fps = fps.max(1);
    format!(
        "{:02}:{:02}:{:02}",
        frame / fps / 60,
        frame / fps % 60,
        frame % fps
    )
}
// Only the ink moves. A staggered response starts at play and travels
// outwards in pairs. Qt and the single-surface host share this clock.
fn arrival(ui: &mut Controls, id: Id, glyph: Glyph) -> f32 {
    let [play, frame, cut, end] = MotionTokens::TRANSPORT_DELAYS;
    let delay = match glyph {
        Glyph::Play | Glyph::Pause => play,
        Glyph::PreviousFrame | Glyph::NextFrame | Glyph::Left | Glyph::Right => frame,
        Glyph::PreviousCut | Glyph::NextCut | Glyph::Previous | Glyph::Next => cut,
        Glyph::FirstFrame | Glyph::LastFrame | Glyph::Restart | Glyph::Repeat => end,
        _ => return 0.,
    };
    let t = (ui.wave_age(id) - delay) / MotionTokens::TRANSPORT_HOP;
    if (0.0..1.).contains(&t) {
        -3.2 * (std::f32::consts::TAU * t).sin() * (1. - t)
    } else {
        0.
    }
}

/// A compact media action, optionally with a selected state.
pub fn media_action(
    ui: &mut Controls,
    p: &mut Canvas,
    id: Id,
    r: Rect,
    item: Item,
    active: Option<bool>,
) {
    let t = ui.theme;
    ui.register(id, r, item.label, active.map_or(Role::Button, Role::Choice));
    let h = ui.hover_amount(id);
    let press = ui.stroke(id, MotionTokens::MEDIA_PRESS);
    let color = mix(
        mix(t.secondary, t.ink, h),
        t.accent,
        active.map_or(0., |on| ui.selection_amount(id, on)),
    );
    let y = r.cy() + press * 2. + arrival(ui, id, item.glyph);
    match item.glyph {
        Glyph::Play | Glyph::Pause => {
            let pose = playback_pose(ui, id, item.glyph == Glyph::Pause);
            p.play_pause((r.cx(), y), 18., color, pose);
        }
        glyph => ui.animated_glyph(p, id, glyph, r.cx(), y, 18., color),
    }
}

// One clock for the compact mark and the round button. Retarget the spring
// in place on every change so a reversal never restarts at an endpoint.
fn playback_pose(ui: &mut Controls, id: Id, playing: bool) -> f32 {
    ui.animate(id, 10, u8::from(playing) as f32, MotionTokens::PLAY_PAUSE)
        .clamp(0., 1.)
}

/// A fixed target with a spring-loaded face. The two halves of the play
/// triangle separate into two rounded bars as playback starts.
pub fn play_button(ui: &mut Controls, p: &mut Canvas, id: Id, b: Rect, playing: bool, radius: f32) {
    ui.register(id, b, if playing { "Pause" } else { "Play" }, Role::Button);
    let b = b.shift(0., arrival(ui, id, Glyph::Play));
    let t = ui.theme;
    let h = ui.hover_amount(id);
    let press = ui.stroke(id, ui.feel.release);
    let a = playback_pose(ui, id, playing);
    let lift = if ui.playful() && a > 0. && a < 1. {
        (std::f32::consts::PI * a).sin()
    } else {
        0.
    };
    p.dot(b.cx(), b.cy(), radius + h - 1.5 * press + lift, t.ink);
    p.play_pause(
        (b.cx(), b.cy()),
        Glyph::playback_size(2. * radius),
        t.paper,
        a,
    );
}

impl Transport {
    /// Cue the four playback controls once on entering a new workspace.
    pub fn arrive(ui: &mut Controls, base: Id) {
        for id in base..=base + 3 {
            ui.illuminate(id);
        }
    }

    /// Register play, previous frame, next frame and loop at base through
    /// base + 3. Dispatch their actions to toggle, step and looping. Both
    /// timecodes count only the frames retained in the output.
    pub fn controls(
        &self,
        ui: &mut Controls,
        p: &mut Canvas,
        base: Id,
        b: Rect,
        seq: &Sequence,
        fps: u32,
    ) {
        let fps = fps.max(1);
        let t = ui.theme;
        p.surface(b, t.design.radius(18.), t.well, t, Layer::Popup);
        let f = seq.output(self.frame());
        let tight = b.w < 386.;
        let short = if tight {
            format!("{:02}:{:02}", f / fps, f % fps)
        } else {
            timecode(f, fps)
        };
        let compact = b.h <= 38.;
        let unit = if tight {
            32.
        } else if compact {
            36.
        } else {
            42.
        };
        let cx = b.cx() - unit * 0.48;
        p.text(
            &short,
            b.x + if tight { 10. } else { 17. },
            b.cy(),
            if tight { 13. } else { 15. },
            Label,
            t.ink,
        );
        let total = if tight {
            format!("{:.1}s", seq.len() as f32 / fps as f32)
        } else {
            timecode(seq.len(), fps)
        };
        let size = if tight { 13. } else { 15. };
        p.text(
            &total,
            b.right() - p.width(&total, size, Body) - if tight { 10. } else { 17. },
            b.cy(),
            size,
            Body,
            t.secondary,
        );
        let height = b.h.min(36.);
        let slot = |i: f32| rect(cx + unit * (i - 0.5), b.cy() - height / 2., unit, height);
        media_action(
            ui,
            p,
            base + 1,
            slot(-1.),
            Item::new("Previous frame", Glyph::PreviousFrame),
            None,
        );
        play_button(
            ui,
            p,
            base,
            slot(0.),
            self.playing,
            if compact { 13. } else { 15. },
        );
        media_action(
            ui,
            p,
            base + 2,
            slot(1.),
            Item::new("Next frame", Glyph::NextFrame),
            None,
        );
        media_action(
            ui,
            p,
            base + 3,
            slot(2.),
            Item::new("Loop playback", Glyph::Repeat),
            Some(self.looping),
        );
    }
}

/// A visible entry in a virtual clip grid.
pub struct ClipTile<'a> {
    pub id: Id,
    pub name: &'a str,
    pub starred: bool,
}
impl ClipGrid {
    /// Register a card at base + clip ID. The caller supplies the requested
    /// thumbnail at the given bounds and corner radius.
    pub fn tile(
        &self,
        ui: &mut Controls,
        p: &mut Canvas,
        base: Id,
        card: Rect,
        clip: ClipTile<'_>,
        draw: impl FnOnce(&mut Canvas, Rect, f32),
    ) {
        let ClipTile { id, name, starred } = clip;
        let (x, y, width, height) = (card.x, card.y, card.w, card.h);
        let t = ui.theme;
        let yes = self.selected().contains(&id);
        ui.register(base + id, card, name, Role::Choice(yes));
        let hover = ui.hover_amount(base + id);
        let thumb = rect(x, y - hover * 2., width, height - 23.);
        let radius = t.design.radius(11.);
        draw(p, thumb, radius);
        let emphasis = ui.selection_amount(base + id, yes);
        if emphasis > 0.001 || hover > 0.01 {
            let neutral = mix(t.paper, t.secondary, hover);
            p.ring(
                thumb.inset(-2.),
                radius + 2.,
                1. + emphasis,
                mix(neutral, t.accent, emphasis),
            )
        }
        if starred {
            p.glyph(Glyph::Favorite, x + 15., y + 14., 16., 0xffea9e)
        }
        if self.selected().len() > 1 && yes {
            p.dot(thumb.right() - 15., thumb.y + 15., 9., t.accent);
            p.glyph(
                Glyph::Done,
                thumb.right() - 15.,
                thumb.y + 15.,
                10.,
                t.paper,
            )
        }
        p.text(
            name,
            x + 1.,
            card.bottom() - 7.,
            t.design.size(if width < 145. { 12. } else { 14. }),
            Label,
            mix(t.secondary, t.ink, emphasis),
        );
    }
}
