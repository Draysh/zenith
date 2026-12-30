//! Paint-only adapter. No action from this view can change the Zenith edit.
use forma_engine::{Canvas, Controls, Fonts, GainRow, Surface, Theme, rect};
use std::ffi::{CStr, c_char};
use std::sync::{Arc, Mutex, Weak};

pub struct Track {
    ui: Controls,
    pixels: Surface,
    fonts: Arc<Fonts>,
    description: Vec<u8>,
    model: Option<serde_json::Value>,
    feedback_age: f32,
    entrance: u64,
    trace: Option<(u64, forma_engine::media::EditTrace)>,
}

#[unsafe(no_mangle)]
pub extern "C" fn forma_track_new() -> *mut Track {
    let mut ui = Controls::default();
    ui.set_icon_dwell(0.052);
    // The paint-only items in this app share a single 8 MiB tile budget.
    // Keep no strong global reference once the last window goes away.
    static SHARED: Mutex<Weak<Fonts>> = Mutex::new(Weak::new());
    let mut slot = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    let fonts = slot.upgrade().unwrap_or_else(|| {
        let mut fonts = Fonts::default();
        // Transparent Qt items have no underlying scene pixels to sample.
        fonts.set_isolated_surfaces(true);
        let fonts = Arc::new(fonts);
        *slot = Arc::downgrade(&fonts);
        fonts
    });
    Box::into_raw(Box::new(Track {
        ui,
        pixels: Surface::new(1, 1).unwrap(),
        fonts,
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
    gain_moonrise: bool,
    gain_opaque: bool,
    hover: u32,
    down: u32,
    colors: &[u32; 7],
    moving: &mut bool,
) -> *const u8 {
    // Null cancels the frame and leaves the native face visible.
    *moving = false;
    if w == 0 || h == 0 || !scale.is_finite() || scale <= 0. {
        return std::ptr::null();
    }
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
    // Only the typed gain row has no JSON description.
    let json = if surface.is_null() {
        &[][..]
    } else {
        // SAFETY: the C++ owner retains this QByteArray for the entire call.
        let bytes = unsafe { CStr::from_ptr(surface) }.to_bytes();
        if bytes.is_empty() {
            return std::ptr::null();
        }
        bytes
    };
    // The animation clock advances while the label, glyph and options
    // normally stay fixed. Parse once for each change of the description.
    if json != description.as_slice() {
        description.clear();
        description.extend_from_slice(json);
        *model = serde_json::from_slice::<serde_json::Value>(json)
            .ok()
            .filter(|value| {
                value["kind"].is_string()
                    && value["model"].is_object()
                    && value
                        .get("reduceTransparency")
                        .is_none_or(|v| v.is_boolean())
            });
    }
    if !json.is_empty() && model.is_none() {
        return std::ptr::null();
    }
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
    // The gain bridge carries typed flags. Every other layer receives
    // its profile in the cached skin description, including feedback.
    let (moonrise, opaque) = model.as_ref().map_or((gain_moonrise, gain_opaque), |data| {
        (data["moonrise"] == true, data["reduceTransparency"] == true)
    });
    let reduce_transparency = moonrise || opaque;
    // Keep the original matte defaults for legacy non-inspector layers.
    let legacy_direct = !moonrise
        && model.as_ref().is_none_or(|data| {
            matches!(data["kind"].as_str(), Some("saved" | "feedback" | "trace"))
        });
    if !legacy_direct {
        apply_profile(&mut ui.theme, moonrise, reduce_transparency);
    }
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
        } else if !inspector(ui, &mut p, area, data) {
            ui.finish(&mut p);
            return std::ptr::null();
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
    use forma_engine::Glyph::{self, *};
    // Icon.qml has already resolved reading direction. Keep only the host's
    // aliases here. In this app "next" means the next page, "nextTrack"
    // means the next clip, and "square" is a window action.
    Some(match name {
        "move" => Folder,
        "next" => Right,
        "chevron" => Down,
        "arrowLeft" => ArrowLeft,
        "arrowRight" => ArrowRight,
        "arrowUp" => ArrowUp,
        "star" => Favorite,
        "list" | "menu" => MenuBars,
        "sidebar" => SidebarRight,
        "x" => Close,
        "check" => Done,
        "refresh" => Reset,
        "squares" => Restore,
        "square" => Maximize,
        "export" => Download,
        "link" => Open,
        "edit" | "tag" => Pencil,
        "split" => Scissors,
        "trash" => Remove,
        "startHere" => TrimStart,
        "endHere" => TrimEnd,
        "film" => Play,
        "first" => FirstFrame,
        "last" => LastFrame,
        "prevFrame" => PreviousFrame,
        "nextFrame" => NextFrame,
        "prevCut" => PreviousCut,
        "nextCut" => NextCut,
        "prevTrack" | "left2" => Previous,
        "nextTrack" | "right2" => Next,
        "tracks" | "mixer" => Sine,
        "volume" => Speaker,
        "mute" => Muted,
        _ => return Glyph::for_action(name, false),
    })
}

fn apply_profile(t: &mut Theme, moonrise: bool, reduce_transparency: bool) {
    use forma_engine::mix;
    t.glass = !reduce_transparency;
    t.liquid = !reduce_transparency;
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
    if !moonrise {
        t.face = mix(t.paper, surface, 0.17);
    }
    if moonrise {
        t.well = mix(t.paper, surface, 0.105);
    }
    t.edge = mix(t.paper, t.ink, if moonrise { 0.12 } else { 0.24 });
    t.status.danger = t.status.record;
}

// One anchored silhouette in the editor and over footage. Only the fill
// and size change, without the legacy star's lift or secondary particles.
fn moonrise_favorite(ui: &mut Controls, p: &mut Canvas, r: forma_engine::Rect, on: bool) {
    use forma_engine::{Role, Spring, mix};
    ui.register(1, r, "Favourite", Role::Choice(on));
    let h = ui.hover_amount(1);
    let fill = ui.selection_amount(1, on);
    let press = ui.animate(
        1,
        21,
        u8::from(ui.pressed(1)) as f32,
        Spring::new(1450., 76.),
    );
    let color = mix(
        mix(ui.theme.secondary, ui.theme.ink, h),
        ui.theme.accent,
        fill,
    );
    let size = 16. + 2. * fill - 1.5 * press;
    if on {
        p.glyph(
            forma_engine::media::FAVORITE_STAR,
            r.cx(),
            r.cy(),
            size,
            color,
        );
    } else {
        // Match Favorite's five points and optical centre. Inset the stroke
        // so hover never fills the counter, even over opaque video.
        let unit = size / 18.;
        let mut outline = [(0., 0.); 11];
        for (i, point) in outline[..10].iter_mut().enumerate() {
            let (x, y) = (i as f32 * std::f32::consts::PI / 5.).sin_cos();
            let radius = unit * if i % 2 == 0 { 7.7 } else { 4.05 };
            *point = (r.cx() + x * radius, r.cy() + 0.6 * unit - y * radius);
        }
        outline[10] = outline[0];
        p.line(&outline, 1.6 * unit, color);
    }
}

fn inspector(
    ui: &mut Controls,
    p: &mut Canvas,
    r: forma_engine::Rect,
    props: &serde_json::Value,
) -> bool {
    use forma_engine::{ButtonStyle, FontStyle, Glyph, mix};
    let d = &props["model"];
    let t = &mut ui.theme;
    let moonrise = props["moonrise"] == true;
    let reduce_transparency = !t.glass;
    // Qt composites the transparent margins over the actual host surface.
    // A solid window tint here would leak through the rounded corners.
    let kind = props["kind"].as_str().unwrap_or_default();
    let index = d["index"].as_u64().unwrap_or_default() as usize;
    if moonrise && matches!(kind, "favorite" | "cardIcon") {
        let light = d["lightActions"] == true;
        t.ink = if light { 0x121113 } else { 0xfff8ef };
        t.secondary = if light { 0x474346 } else { 0xc9c5c0 };
        if d["icon"] == "trash" {
            t.secondary = if light { 0xab1832 } else { 0xff8793 };
            t.ink = t.secondary;
        }
    }
    match kind {
        "capsule" if moonrise => p.round(r, 10., t.well),
        "capsule" => {
            // The transport paints into its own transparent item. Let Qt
            // composite the face. The video frame never enters the renderer.
            p.host_surface(
                r,
                if r.w > 60. { r.h / 2. } else { 8. },
                t.face,
                *t,
                forma_engine::Layer::Button,
                forma_engine::HostMaterial {
                    mode: forma_engine::SurfaceMode::Translucent,
                    backdrop: None,
                    reduced_transparency: reduce_transparency,
                },
            );
        }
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
                Some("cover" | "") => None,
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
                Some("gamepad") => Some(Glyph::Gamepad),
                _ => return false,
            };
            ui.register(1, r, "", forma_engine::Role::Choice(d["selected"] == true));
            ui.navigation_face(p, 1, r, g, d["selected"] == true);
        }
        "brand" if moonrise => {
            // Preserve Zenith's Z with a continuous diagonal and sharp terminals.
            let (x, y) = (r.cx(), r.cy());
            p.line(
                &[
                    (x - 8., y - 8.),
                    (x + 8., y - 8.),
                    (x - 8., y + 8.),
                    (x + 8., y + 8.),
                ],
                3.2,
                t.accent,
            );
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
            let Some(glyph) = action_glyph(d["icon"].as_str().unwrap_or_default()) else {
                return false;
            };
            p.glyph(glyph, r.cx(), r.cy(), r.w.min(r.h), t.secondary);
        }
        "favorite" if moonrise => moonrise_favorite(ui, p, r, d["selected"] == true),
        "shellAction" if moonrise && d["icon"] == "star" => {
            moonrise_favorite(ui, p, r, d["selected"] == true)
        }
        "shellAction" | "transport" => {
            let name = d["icon"].as_str().unwrap_or_default();
            let glyph = if name == "minus" && d["window"] == true {
                Glyph::Minimize
            } else if let Some(glyph) = action_glyph(name) {
                glyph
            } else {
                return false;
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
            ui.checkbox(
                p,
                1,
                rect(r.cx() - 12., r.y, r.w, r.h),
                "",
                d["selected"] == true,
            );
        }
        "switch" if moonrise => {
            let on = d["selected"] == true;
            let theme = *t;
            ui.register(1, r, "", forma_engine::Role::Toggle(on));
            let amount = ui.selection_amount(1, on);
            let held = ui.animate(
                1,
                21,
                u8::from(ui.pressed(1)) as f32,
                forma_engine::Spring::new(1450., 70.),
            );
            // Fit the SDK's 24-point switch travel to the existing host target.
            let h = 30_f32.min(r.h).min((r.w - 24.).max(0.));
            if h > 0. {
                let x = r.right() - h - 24.;
                let y = r.cy() - h * 0.5;
                let neutral = mix(
                    theme.paper,
                    theme.ink,
                    if theme.dark() { 0.22 } else { 0.46 },
                );
                let wash = mix(neutral, theme.accent, (amount * 2.).min(1.));
                p.round(rect(x, y, h + 24., h), h * 0.5, neutral);
                if amount > 0. {
                    p.round(rect(x, y, h + 24. * amount, h), h * 0.5, wash);
                }
                let thumb = forma_engine::tokens::readable(0xfff6e8, wash, 3.);
                p.dot(
                    x + h * 0.5 + 24. * amount,
                    r.cy(),
                    (0.39 * h - held * 1.5).max(0.),
                    thumb,
                );
            }
        }
        "switch" => ui.toggle(p, 1, r, "", d["selected"] == true),
        "shellSlider" if moonrise => {
            // The marker always tracks the host value. Only a short fold of
            // color can lag behind, and only while a drag is in progress.
            let theme = *t;
            let value = d["value"].as_f64().unwrap_or_default().clamp(0., 1.) as f32;
            ui.register(
                1,
                r,
                "",
                forma_engine::Role::Slider {
                    min: 0.,
                    max: 1.,
                    value,
                },
            );
            let x = r.x + 5. + (r.w - 10.) * value;
            let y = r.cy();
            let held = ui.pressed(1);
            let trail = ui.animate(1, 23, value, forma_engine::Spring::new(790., 55.));
            let amount = ui.animate(
                1,
                24,
                u8::from(held) as f32,
                forma_engine::Spring::new(1040., 60.),
            );
            let fill = mix(theme.ink, theme.accent, amount);
            p.round(
                rect(r.x + 5., y - 1.5, r.w - 10., 3.),
                1.5,
                mix(theme.paper, theme.ink, 0.32),
            );
            p.round(rect(r.x + 5., y - 1.5, x - r.x - 5., 3.), 1.5, fill);
            let crest = (r.x + 5. + (r.w - 10.) * trail).clamp(x - 25., x + 25.);
            if held && (crest - x).abs() > 2. {
                p.round(
                    rect(crest.min(x), y - 2.5, (crest - x).abs(), 5.),
                    2.5,
                    fill,
                );
            }
            p.dot(x, y, 5., theme.ink);
            if amount > 0.01 {
                p.dot(x, y, 3. * amount, theme.paper);
            }
        }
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
            let Some(g) = action_glyph(d["icon"].as_str().unwrap_or_default()) else {
                return false;
            };
            if !moonrise {
                t.secondary = 0xe3e3ed;
                t.ink = if g == Glyph::Remove {
                    0xff8888
                } else {
                    0xffffff
                };
            }
            forma_engine::media::media_action(ui, p, 1, r, forma_engine::Item::new("", g), None);
        }
        "play" => {
            t.paper = if forma_engine::contrast(t.ink, 0) > forma_engine::contrast(t.ink, 0xffffff)
            {
                0
            } else {
                0xffffff
            };
            let playing = d["playing"] == true;
            if moonrise && playing {
                t.ink = t.accent;
                t.paper = forma_engine::tokens::readable(0x050506, t.ink, 4.5);
            }
            forma_engine::media::play_button(
                ui,
                p,
                1,
                r,
                playing,
                if moonrise { 14. } else { 13. },
            );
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
            if rows.is_empty() {
                return false;
            }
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
            // Labels can be translated, abbreviated or omitted. An unknown
            // icon leaves a readable label, or hands icon-only paint to Qt.
            let icon = action_glyph(d["icon"].as_str().unwrap_or_default());
            let text = d["text"].as_str().unwrap_or_default();
            if text.trim().is_empty() && icon.is_none() {
                return false;
            }
            let style = if text.is_empty() {
                ButtonStyle::Icon
            } else if d["danger"] == true {
                ButtonStyle::Destructive
            } else if d["primary"] == true {
                ButtonStyle::Primary
            } else {
                ButtonStyle::Secondary
            };
            ui.compact_button(p, 1, r, text, icon, style);
        }
        _ => return false,
    }
    true
}

/// Returns video, sidebar, timeline and transport in logical content coordinates.
#[unsafe(no_mangle)]
pub extern "C" fn forma_layout(width: f32, height: f32, tracks: u32, out: &mut [f32; 16]) -> bool {
    let Some(plan) =
        forma_engine::media::PlayerLayout::fit_tracks(rect(0., 0., width, height), tracks)
    else {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paint_layers_share_one_material_budget_but_keep_independent_state() {
        // SAFETY: take each newly allocated track exactly once.
        let (mut a, b) = unsafe {
            (
                Box::from_raw(forma_track_new()),
                Box::from_raw(forma_track_new()),
            )
        };
        assert!(Arc::ptr_eq(&a.fonts, &b.fonts));
        assert_eq!(a.fonts.material_cache_stats().byte_limit, 8 * 1024 * 1024);
        a.ui.hover = Some(3);
        assert!(b.ui.hover.is_none());
    }

    fn draw(track: &mut Track, body: Option<&CStr>, w: u32, h: u32, scale: f32) -> bool {
        render(track, body, w, h, scale, false)
    }

    fn render(
        track: &mut Track,
        body: Option<&CStr>,
        w: u32,
        h: u32,
        scale: f32,
        still: bool,
    ) -> bool {
        let mut moving = true;
        // SAFETY: the name, description and theme remain alive throughout the
        // synchronous call. The frame is borrowed only until the next render.
        let pixels = unsafe {
            forma_track_render(
                track,
                w,
                h,
                scale,
                0.016,
                c"Audio".as_ptr(),
                body.map_or(std::ptr::null(), CStr::as_ptr),
                0.3,
                false,
                still,
                false,
                false,
                0,
                0,
                &[
                    0x111111, 0xffffff, 0xaaaaaa, 0x555555, 0x888888, 0x9999ff, 0xff0000,
                ],
                &mut moving,
            )
        };
        if pixels.is_null() {
            assert!(
                !moving,
                "rejected requests must not keep the animation running"
            );
            return false;
        }
        // SAFETY: a successful frame contains w × h premultiplied RGBA pixels.
        let frame = unsafe { std::slice::from_raw_parts(pixels, w as usize * h as usize * 4) };
        assert!(frame.chunks_exact(4).any(|pixel| pixel[3] != 0));
        true
    }

    #[test]
    fn action_ids_select_distinct_transport_and_file_glyphs() {
        use forma_engine::Glyph::*;
        for (id, expected) in [
            ("restart", Restart),
            ("repeat", Repeat),
            ("first", FirstFrame),
            ("last", LastFrame),
            ("prevFrame", PreviousFrame),
            ("nextFrame", NextFrame),
            ("prevCut", PreviousCut),
            ("nextCut", NextCut),
            ("prevTrack", Previous),
            ("nextTrack", Next),
            ("back", Left),
            ("next", Right),
            ("forward", Right),
            ("return", ArrowLeft),
            ("first-frame", FirstFrame),
            ("last-frame", LastFrame),
            ("previous-cut", PreviousCut),
            ("next-cut", NextCut),
            ("previous-frame", PreviousFrame),
            ("next-frame", NextFrame),
            ("previous", Previous),
            ("square", Maximize),
            ("star", Favorite),
            ("sidebar", SidebarRight),
            ("save", Save),
            ("export", Download),
        ] {
            assert_eq!(action_glyph(id), Some(expected), "{id}");
        }
        assert_eq!(action_glyph(""), None);
        assert_eq!(action_glyph("unknown"), None);
    }

    #[test]
    fn button_labels_do_not_override_the_action() {
        fn render(body: &CStr) -> Vec<u8> {
            // SAFETY: this test owns the track and copies the frame before drop.
            let mut track = unsafe { Box::from_raw(forma_track_new()) };
            assert!(draw(&mut track, Some(body), 200, 36, 1.));
            track.pixels.data().to_vec()
        }
        for label in ["Save", "Speichern"] {
            let frame = |icon: &str| {
                let body = serde_json::json!({
                    "kind": "button",
                    "model": { "icon": icon, "text": label },
                });
                render(&std::ffi::CString::new(body.to_string()).unwrap())
            };
            let export = frame("export");
            assert!(export == frame("download"));
            assert!(export != frame("save"));
            assert!(frame("unknown") == frame(""));
        }
    }

    fn moonrise_frame(track: &mut Track, body: Option<&CStr>, still: bool, accent: u32) -> bool {
        moonrise_frame_with_hover(track, body, still, accent, 0)
    }

    fn moonrise_frame_with_hover(
        track: &mut Track,
        body: Option<&CStr>,
        still: bool,
        accent: u32,
        hover: u32,
    ) -> bool {
        let mut moving = false;
        // SAFETY: all arguments stay alive until the synchronous paint returns.
        let frame = unsafe {
            forma_track_render(
                track,
                if body.is_some() { 36 } else { 220 },
                36,
                1.,
                0.016,
                c"Audio".as_ptr(),
                body.map_or(std::ptr::null(), CStr::as_ptr),
                0.3,
                false,
                still,
                true,
                false,
                hover,
                0,
                &[
                    0x050506, 0xfff8ef, 0xc9c5c0, 0x555555, 0x181818, accent, 0xff0000,
                ],
                &mut moving,
            )
        };
        assert!(!frame.is_null());
        moving
    }

    #[test]
    fn moonrise_profile_reaches_direct_layers_and_gain() {
        // SAFETY: the test takes sole ownership of the new allocation.
        let mut track = unsafe { Box::from_raw(forma_track_new()) };
        for body in [
            Some(cr#"{"kind":"saved","model":{},"moonrise":true}"#),
            Some(cr#"{"kind":"feedback","model":{"cue":"undo"},"moonrise":true}"#),
            Some(cr#"{"kind":"trace","model":{"start":0,"stop":20,"film":10},"moonrise":true}"#),
            None,
        ] {
            moonrise_frame(&mut track, body, true, 0xff1744);
            let theme = track.ui.theme;
            assert!(!theme.glass && !theme.liquid);
            assert_eq!(theme.well, forma_engine::mix(theme.paper, theme.ink, 0.105));
            assert_eq!(theme.status.danger, theme.status.record);
        }
    }

    #[test]
    fn moonrise_favorite_stays_hollow_until_committed() {
        // SAFETY: the test exclusively owns the allocated model.
        let mut track = unsafe { Box::from_raw(forma_track_new()) };
        let off = cr#"{"kind":"favorite","model":{"selected":false},"moonrise":true}"#;
        let on = cr#"{"kind":"favorite","model":{"selected":true},"moonrise":true}"#;
        let center = (18 * 36 + 18) * 4 + 3;
        for hover in [0, 1] {
            moonrise_frame_with_hover(&mut track, Some(off), true, 0xff1744, hover);
            let pixels = track.pixels.data();
            assert!(pixels.chunks_exact(4).any(|px| px[3] > 128));
            assert_eq!(pixels[center], 0);
        }
        moonrise_frame_with_hover(&mut track, Some(on), true, 0xff1744, 1);
        assert_eq!(track.pixels.data()[center], 255);
    }

    #[test]
    fn moonrise_favorite_uses_one_accent_and_settles_without_replay() {
        let off = cr#"{"kind":"favorite","model":{"selected":false},"moonrise":true}"#;
        let on = cr#"{"kind":"favorite","model":{"selected":true},"moonrise":true}"#;
        let editor =
            cr#"{"kind":"shellAction","model":{"icon":"star","selected":true},"moonrise":true}"#;
        for accent in [0xff1744_u32, 0x70caff] {
            // SAFETY: the test takes sole ownership of the new allocation.
            let mut track = unsafe { Box::from_raw(forma_track_new()) };
            assert!(!moonrise_frame(&mut track, Some(on), false, accent));
            let resting = track.pixels.data().to_vec();
            let [_, r, g, b] = accent.to_be_bytes();
            assert!(resting.chunks_exact(4).any(|px| px == [r, g, b, 255]));
            assert!(!moonrise_frame(&mut track, Some(editor), false, accent));
            assert_eq!(resting, track.pixels.data());
            assert!(moonrise_frame(&mut track, Some(off), false, accent));
            assert!(!moonrise_frame(&mut track, Some(off), true, accent));
            assert_ne!(resting, track.pixels.data());
            assert!(!moonrise_frame(&mut track, Some(on), true, accent));
            assert_eq!(resting, track.pixels.data());
        }
    }

    #[test]
    fn moonrise_is_solid_and_model_driven() {
        // SAFETY: the test exclusively owns the allocated model.
        let mut track = unsafe { Box::from_raw(forma_track_new()) };
        let face = cr#"{"kind":"capsule","model":{},"moonrise":true}"#;
        let off = cr#"{"kind":"switch","model":{"selected":false},"moonrise":true}"#;
        let on = cr#"{"kind":"switch","model":{"selected":true},"moonrise":true}"#;
        for (w, h, scale) in [(56, 34, 1.), (70, 43, 1.25), (112, 68, 2.)] {
            assert!(render(&mut track, Some(face), w, h, scale, false));
            assert!(!track.ui.theme.glass && !track.ui.theme.liquid);
            assert_eq!(
                track.pixels.data()[((h / 2 * w + w / 2) * 4 + 3) as usize],
                255
            );
            assert!(render(&mut track, Some(off), w, h, scale, true));
            let before = track.pixels.data().to_vec();
            assert!(render(&mut track, Some(on), w, h, scale, true));
            assert!(before != track.pixels.data());
            assert!(render(&mut track, Some(off), w, h, scale, true));
            assert!(before == track.pixels.data());
        }
    }

    #[test]
    fn capsule_uses_host_alpha_without_a_backdrop_and_keeps_motion_independent() {
        // SAFETY: this test owns the track and reads each frame before the next render.
        let mut track = unsafe { Box::from_raw(forma_track_new()) };
        let clear = cr#"{"kind":"capsule","model":{},"reduceTransparency":false}"#;
        let opaque = cr#"{"kind":"capsule","model":{},"reduceTransparency":true}"#;
        for (w, h, scale) in [(160, 38, 1.), (200, 48, 1.25), (320, 76, 2.)] {
            for (body, still, solid) in [
                (clear, false, false),
                (opaque, false, true),
                (opaque, true, true),
                (clear, true, false),
            ] {
                assert!(render(&mut track, Some(body), w, h, scale, still));
                let pixels = track.pixels.data();
                let center = ((h / 2 * w + w / 2) * 4 + 3) as usize;
                assert_eq!(pixels[3], 0, "transparent corner");
                assert!(pixels[center] > 0);
                assert_eq!(pixels[center] == 255, solid);
                assert_eq!(track.ui.reduced, still);
            }
        }
        // The text well uses the nested control renderer rather than host_surface.
        let clear_field = cr#"{"kind":"field","model":{}}"#;
        assert!(draw(&mut track, Some(clear_field), 160, 38, 1.));
        assert!((1..255).contains(&track.pixels.data()[(19 * 160 + 80) * 4 + 3]));
        let field = cr#"{"kind":"field","model":{},"reduceTransparency":true}"#;
        assert!(draw(&mut track, Some(field), 160, 38, 1.));
        assert!(!track.ui.theme.glass && !track.ui.theme.liquid);
        assert_eq!(track.pixels.data()[(19 * 160 + 80) * 4 + 3], 255);
    }

    #[test]
    fn rejected_frames_do_not_replace_native_controls() {
        // SAFETY: we own the returned track until the matching drop.
        let track = unsafe { &mut *forma_track_new() };
        let play = Some(cr#"{"kind":"play","model":{"playing":false}}"#);
        assert!(draw(track, play, 40, 40, 1.));
        for invalid in [
            c"",
            c"{",
            c"null",
            c"{}",
            cr#"{"kind":"play","model":null}"#,
            cr#"{"kind":"capsule","model":{},"reduceTransparency":"yes"}"#,
            cr#"{"kind":"unknown","model":{}}"#,
            cr#"{"kind":"stamp","model":{"icon":"unknown"}}"#,
            cr#"{"kind":"nav","model":{"icon":"unknown"}}"#,
            cr#"{"kind":"cardIcon","model":{"icon":"unknown"}}"#,
            cr#"{"kind":"transport","model":{"icon":"unknown"}}"#,
            cr#"{"kind":"shellAction","model":{"icon":"unknown"}}"#,
            cr#"{"kind":"button","model":{"icon":"unknown"}}"#,
            cr#"{"kind":"button","model":{"text":""}}"#,
            cr#"{"kind":"list","model":{"rows":[]}}"#,
        ] {
            // Repeating a rejected description also exercises the parse cache.
            for _ in 0..2 {
                assert!(!draw(track, Some(invalid), 40, 40, 1.), "{invalid:?}");
            }
        }
        assert!(!draw(track, play, 0, 40, 1.));
        assert!(!draw(track, play, 40, 0, 1.));
        assert!(!draw(track, play, 40, 40, 0.));
        assert!(!draw(track, play, 40, 40, f32::NAN));
        assert!(draw(track, play, 40, 40, 1.));
        assert!(draw(track, None, 220, 40, 1.));
        assert!(draw(track, play, 40, 40, 1.));
        // SAFETY: no callers or outstanding frame reads remain.
        unsafe { forma_track_drop(track) };
    }
}
