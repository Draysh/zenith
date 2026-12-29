//! Paint-only adapter. No action from this view can change the Zenith edit.
use forma_engine::{Canvas, Controls, Fonts, GainRow, Surface, Theme, rect};
use std::ffi::{CStr, c_char};

pub struct Track {
    ui: Controls,
    pixels: Surface,
    fonts: Fonts,
    description: Vec<u8>,
    model: Option<serde_json::Value>,
    feedback_age: f32,
    entrance: u64,
    trace: Option<(u64, forma_engine::media::EditTrace)>,
}

#[unsafe(no_mangle)]
pub extern "C" fn forma_track_new() -> *mut Track {
    Box::into_raw(Box::new(Track {
        ui: Controls::default(),
        pixels: Surface::new(1, 1).unwrap(),
        fonts: Fonts::default(),
        description: Vec::new(),
        model: None,
        feedback_age: 0.,
        entrance: 0,
        trace: None,
    }))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn forma_track_drop(ptr: *mut Track) {
    // SAFETY: sole owner, called once after destroying the painted child.
    drop(unsafe { Box::from_raw(ptr) });
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn forma_track_render(
    track: &mut Track,
    w: u32,
    h: u32,
    scale: f32,
    dt: f32,
    name: *const c_char,
    surface: *const c_char,
    volume: f64,
    muted: bool,
    reduced: bool,
    hover: u32,
    down: u32,
    colors: &[u32; 7],
    moving: &mut bool,
) -> *const u8 {
    // SAFETY: a QByteArray holds the nul-terminated UTF-8 bytes throughout this call.
    let name = unsafe { CStr::from_ptr(name) }.to_string_lossy();
    let Track {
        ui,
        pixels,
        fonts,
        description,
        model,
        feedback_age,
        entrance,
        trace,
    } = track;
    if pixels.width() != w || pixels.height() != h {
        let Some(next) = Surface::new(w, h) else {
            return std::ptr::null();
        };
        *pixels = next;
    }
    pixels.data_mut().fill(0);
    let [paper, ink, secondary, rail, face, accent, record] = *colors;
    ui.theme = Theme {
        paper,
        ink,
        secondary,
        rail,
        face,
        ..Theme::new(paper > ink, accent)
    };
    ui.theme.status.record = record;
    ui.theme.design.density = forma_engine::Density::Compact;
    ui.finish_as(forma_engine::Finish::Balanced);
    // Critically damped, 90% in 34 ms. Keep Balanced press/release and
    // Precise slider mechanics. An enter just after a paint should already
    // show feedback in its first frame, even at high refresh rates.
    ui.feel.hover = forma_engine::Spring::new(13225., 230.);
    ui.reduced = reduced;
    let target = (hover != 0).then_some(hover);
    let entering = target.is_some() && target != ui.hover;
    ui.hover = target;
    for id in 1..=5 {
        if (down == id) != ui.pressed(id) {
            ui.key(id, down == id);
        }
    }
    ui.begin(if entering { dt.max(0.010) } else { dt });
    let mut p = Canvas {
        pixels,
        fonts,
        scale,
    };
    let area = rect(0., 0., w as f32 / scale, h as f32 / scale);
    // SAFETY: the C++ owner retains this QByteArray for the entire call.
    let json = unsafe { CStr::from_ptr(surface) }.to_bytes();
    // The animation clock advances while the label, glyph and options
    // normally stay fixed. Parse once for each change of the description.
    if json != description.as_slice() {
        description.clear();
        description.extend_from_slice(json);
        *model = serde_json::from_slice(json).ok();
    }
    if json.is_empty() {
        ui.finish_as(forma_engine::Finish::Precise);
        ui.gain_row(
            &mut p,
            [1, 2],
            area,
            GainRow {
                name: &name,
                gain: (volume * 100.) as f32,
                muted,
            },
        );
    } else if let Some(data) = model.as_ref() {
        if let Some(serial) = data["model"]["entrance"].as_u64()
            && serial != *entrance
        {
            *entrance = serial;
            ui.illuminate(1);
        }
        if data["kind"] == "saved" {
            ui.export_visit(&mut p, area, *feedback_age);
            *feedback_age += dt;
        } else if data["kind"] == "feedback" {
            use forma_engine::Feedback;
            let cue = match data["model"]["cue"].as_str() {
                Some("undo") => Feedback::Undo,
                Some("success") => Feedback::Success,
                Some("question") => Feedback::Question,
                Some("warning") => Feedback::Warning,
                _ => Feedback::Notice,
            };
            ui.feedback_mark(&mut p, area, cue, *feedback_age);
            *feedback_age += dt;
        } else if data["kind"] == "trace" {
            let d = &data["model"];
            let id = d["id"].as_u64().unwrap_or_default();
            if trace.as_ref().is_none_or(|(last, _)| *last != id) {
                *trace = Some((
                    id,
                    forma_engine::media::EditTrace::new(d["restoring"] == true),
                ));
            }
            let n = |k: &str| d[k].as_f64().unwrap_or_default() as f32;
            let film = rect(0., 22., area.w, n("film"));
            let height = n("track");
            let lanes = (0..n("lanes") as usize).map(|i| {
                rect(
                    0.,
                    film.bottom() + 8. + i as f32 * (height + 6.),
                    area.w,
                    height,
                )
            });
            if let Some((_, pulse)) = trace {
                pulse.paint(ui, &mut p, film, n("start")..n("stop"), lanes);
            }
        } else {
            inspector(ui, &mut p, area, data);
        }
    }
    ui.finish(&mut p);
    *moving = ui.moving;
    pixels.data().as_ptr()
}

fn option(data: &serde_json::Value) -> forma_engine::SettingRow<'_> {
    let detail = data["note"].as_str().unwrap_or_default();
    forma_engine::SettingRow {
        label: data["label"].as_str().unwrap_or_default(),
        detail,
        value: data["side"].as_str().unwrap_or_default(),
        error: (data["bad"] == true).then_some(detail),
    }
}

// Keep Zenith's public action names independent of the host control. In
// particular, the same control can move between a toolbar and a labelled
// action on resize without changing the icon or its motion.
fn action_glyph(name: &str) -> Option<forma_engine::Glyph> {
    use forma_engine::Glyph::*;
    Some(match name {
        "settings" => Settings,
        "search" => Search,
        "filter" => Filter,
        "folder" | "move" => Folder,
        "back" | "left" => Left,
        "next" | "right" => Right,
        "up" => Up,
        "chevron" | "down" => Down,
        "arrowLeft" => ArrowLeft,
        "arrowRight" => ArrowRight,
        "arrowUp" => ArrowUp,
        "star" => Favorite,
        "cinema" => Cinema,
        "grid" => Grid,
        "list" | "menu" => MenuBars,
        "more" => More,
        "sidebar" => SidebarRight,
        "x" | "close" => Close,
        "check" => Done,
        "refresh" | "reset" => Reset,
        "plus" => Plus,
        "minus" => Minus,
        "sort" => Sort,
        "squares" => Restore,
        "square" => Maximize,
        "camera" => Camera,
        "copy" => Copy,
        "export" | "download" => Download,
        "save" => Save,
        "link" | "open" => Open,
        "edit" | "tag" => Pencil,
        "split" | "scissors" => Scissors,
        "trash" => Remove,
        "undo" => Undo,
        "redo" => Redo,
        "startHere" => TrimStart,
        "endHere" => TrimEnd,
        "film" | "play" => Play,
        "pause" => Pause,
        "stop" => Stop,
        "restart" | "repeat" => Repeat,
        "first" | "prevCut" | "left2" => Previous,
        "nextCut" | "right2" => Next,
        "last" => LastFrame,
        "tracks" | "mixer" => Sine,
        "volume" => Speaker,
        "mute" => Muted,
        "solo" => Solo,
        "clock" => Clock,
        "gamepad" => Gamepad,
        "keyboard" => Keyboard,
        "warning" => Warning,
        "question" => Question,
        "notice" => Notice,
        _ => return None,
    })
}

fn inspector(ui: &mut Controls, p: &mut Canvas, r: forma_engine::Rect, props: &serde_json::Value) {
    use forma_engine::{ButtonStyle, FontStyle, Glyph, mix};
    let d = &props["model"];
    let t = &mut ui.theme;
    t.glass = true;
    t.liquid = true;
    // Match Theme.step on mid-tone custom backgrounds. Mixing towards
    // the text in this range would reduce the contrast of every control.
    let surface = if forma_engine::contrast(t.paper, t.ink) >= 8. {
        t.ink
    } else if t.dark() {
        0
    } else {
        0xffffff
    };
    t.well = mix(t.paper, surface, 0.055);
    t.face = mix(t.paper, surface, 0.17);
    t.edge = mix(t.paper, t.ink, 0.24);
    t.status.danger = t.status.record;
    // Qt composites the transparent margins over the actual host surface.
    // A solid window tint here would leak through the rounded corners.
    let kind = props["kind"].as_str().unwrap_or_default();
    let index = d["index"].as_u64().unwrap_or_default() as usize;
    match kind {
        "capsule" => p.surface(
            r,
            if r.w > 60. { r.h / 2. } else { 8. },
            t.face,
            *t,
            forma_engine::Layer::Button,
        ),
        "signal" => {
            use forma_engine::Signal;
            let state = match d["mode"].as_str() {
                Some("live") => Signal::Active,
                Some("warning") => Signal::Warning,
                Some("waiting") => Signal::Waiting,
                _ => Signal::Idle,
            };
            ui.signal_face(p, 1, r, state);
        }
        "nav" => {
            let g = match d["icon"].as_str() {
                Some("cover") => None,
                Some("film") => Some(Glyph::Grid),
                Some("star") => Some(forma_engine::media::FAVORITE_STAR),
                Some("tag") => Some(Glyph::Hash),
                Some("video") => Some(Glyph::Play),
                Some("sound") => Some(Glyph::Speaker),
                Some("edit") => Some(Glyph::Scissors),
                Some("feedback") => Some(Glyph::Bolt),
                Some("colors") => Some(Glyph::Swatches),
                Some("setup") => Some(Glyph::Done),
                Some("shortcut") => Some(Glyph::Keyboard),
                Some("update") => Some(Glyph::Download),
                _ => Some(Glyph::Gamepad),
            };
            ui.register(1, r, "", forma_engine::Role::Choice(d["selected"] == true));
            ui.navigation_face(p, 1, r, g, d["selected"] == true);
        }
        "brand" => {
            // A stepped diagonal cut with one detached pixel.
            p.glyph(
                Glyph::Custom([0x1ff, 0x1ff, 0xe, 0x1c, 0x38, 0x70, 0xe0, 0x1ff, 0x1ff]),
                r.cx(),
                r.cy(),
                22.,
                t.accent,
            );
            p.pixel(r.cx() + 7., r.cy() + 2., 3., t.ink);
        }
        "search" => {
            ui.compact_well(p, 1, r, d["focus"] == true, false);
            let ink = if d["focus"] == true {
                ui.theme.accent
            } else {
                ui.theme.secondary
            };
            ui.animated_glyph(p, 1, Glyph::Search, r.x + 19., r.cy(), 16., ink);
        }
        "stamp" => {
            if let Some(glyph) = action_glyph(d["icon"].as_str().unwrap_or_default()) {
                p.glyph(glyph, r.cx(), r.cy(), r.w.min(r.h), t.secondary);
            }
        }
        "shellAction" | "transport" => {
            let name = d["icon"].as_str().unwrap_or_default();
            let glyph = if name == "minus" && d["window"] == true {
                Glyph::Minimize
            } else {
                action_glyph(name).unwrap_or(Glyph::Question)
            };
            if d["danger"] == true {
                t.ink = 0xffffff;
            }
            forma_engine::media::media_action(
                ui,
                p,
                1,
                r,
                forma_engine::Item::new(name, glyph),
                d["selected"].as_bool(),
            );
        }
        "checkbox" => {
            // The SDK places the box centre 12 points from the row origin.
            ui.checkbox(p, 1, rect(r.cx() - 12., r.y, r.w, r.h), "", d["selected"] == true);
        }
        "switch" => ui.toggle(p, 1, r, "", d["selected"] == true),
        "shellSlider" => {
            // Include the end grip in the painted bounds. Qt retains the
            // original full-width input mapping and wheel step.
            ui.finish_as(forma_engine::Finish::Precise);
            ui.compact_slider(
                p,
                1,
                rect(r.x + 5., r.y, r.w - 10., r.h),
                "",
                forma_engine::Continuous {
                    min: 0.,
                    max: 1.,
                    value: d["value"].as_f64().unwrap_or_default() as f32,
                    key_step: 0.05,
                },
            );
        }
        "shellSegment" => {
            let x = d["x"].as_f64().unwrap_or_default() as f32;
            let width = d["width"].as_f64().unwrap_or_default() as f32;
            ui.segment_face(p, 1, r, rect(x, 3., width, r.h - 6.));
        }
        "pick" => ui.clip_pick(p, 1, r, d["selected"] == true),
        "favorite" => ui.clip_favorite(p, 1, r, d["selected"] == true),
        "empty" => p.empty_clips(r, *t),
        "cardProgress" => p.clip_progress(r, d["fraction"].as_f64().unwrap_or_default() as f32, *t),
        "cardIcon" => {
            let g = match d["icon"].as_str() {
                Some("tag") => Glyph::Pencil,
                Some("trash") => Glyph::Remove,
                _ => Glyph::Copy,
            };
            t.secondary = 0xe3e3ed;
            t.ink = if g == Glyph::Remove {
                0xff8888
            } else {
                0xffffff
            };
            forma_engine::media::media_action(ui, p, 1, r, forma_engine::Item::new("", g), None);
        }
        "play" => {
            t.paper = if forma_engine::contrast(t.ink, 0) > forma_engine::contrast(t.ink, 0xffffff)
            {
                0
            } else {
                0xffffff
            };
            forma_engine::media::play_button(ui, p, 1, r, d["playing"] == true, 13.);
        }
        "grip" => {
            ui.register(1, r, "Trim", forma_engine::Role::Button);
            ui.trim_grip(p, 1, rect(r.x + 2., r.y, r.w - 4., r.h), ui.pressed(1));
        }
        "preview" => p.preview_card(r, d["label"].as_str().unwrap_or(""), t.accent, *t),
        "field" => ui.compact_well(p, 1, r, d["focus"] == true, d["bad"] == true),
        "segment" => ui.segments(p, 1, r, &["Share file", "Full quality"], Some(index)),
        "preset" => ui.compact_dropdown(p, 1, r, option(d), d["open"] == true),
        "list" => {
            let rows: Vec<_> = d["rows"]
                .as_array()
                .into_iter()
                .flatten()
                .map(option)
                .collect();
            ui.compact_choices(p, 1, r, &rows, index);
        }
        "summary" => p.setting_row(r, option(d), *t),
        "taskProgress" => {
            ui.task_progress(p, 1, r, d["fraction"].as_f64().unwrap_or_default() as f32)
        }
        "progress" => p.progress(r, d["fraction"].as_f64().unwrap_or_default() as f32, *t),
        "title" => {
            let at = p.text(
                d["label"].as_str().unwrap_or("Export"),
                r.x,
                r.cy(),
                20.,
                FontStyle::Display,
                t.ink,
            );
            p.pixel(at + 5., r.cy() + 5., 3., t.accent);
        }
        "button" => {
            let name = d["icon"].as_str().unwrap_or_default();
            let icon = if name == "export" && d["text"] == "Save" {
                Some(Glyph::Save)
            } else {
                action_glyph(name)
            };
            let style = if d["text"] == "" {
                ButtonStyle::Icon
            } else if d["danger"] == true {
                ButtonStyle::Destructive
            } else if d["primary"] == true {
                ButtonStyle::Primary
            } else {
                ButtonStyle::Secondary
            };
            ui.compact_button(p, 1, r, d["text"].as_str().unwrap_or_default(), icon, style);
        }
        _ => {}
    }
}

/// Returns video, sidebar, timeline and transport in logical content coordinates.
#[unsafe(no_mangle)]
pub extern "C" fn forma_layout(width: f32, height: f32, tracks: u32, out: &mut [f32; 16]) -> bool {
    let Some(plan) = forma_engine::media::PlayerLayout::fit_tracks(rect(0., 0., width, height), tracks) else {
        return false;
    };
    for (dst, r) in
        out.chunks_exact_mut(4)
            .zip([plan.video, plan.sidebar, plan.timeline, plan.transport])
    {
        dst.copy_from_slice(&[r.x, r.y, r.w, r.h]);
    }
    true
}
