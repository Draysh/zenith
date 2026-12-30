use forma_engine::{
    rect, Action, Canvas, Continuous, ControlState, Controls, Fonts, GainRow, Role, Surface,
};

#[test]
fn continuous_mapping_is_local_to_this_frame_and_control() {
    let mut ui = Controls::default();
    let mut image = Surface::new(220, 80).unwrap();
    let mut p = Canvas {
        pixels: &mut image,
        scale: 1.,
        fonts: &Fonts::default(),
    };
    let area = rect(10., 10., 180., 22.);
    let range = Continuous {
        min: -1.,
        max: 1.,
        value: 0.375,
        key_step: 0.125,
    };
    ui.begin(0.);
    ui.compact_slider(&mut p, 1, area, "Pan", range);
    assert_eq!(ui.step(1, 1), Some(Action::Set(1, 0.5)));
    assert_eq!(ui.step(1, -100000), Some(Action::Set(1, -1.)));
    assert_eq!(ui.pointer(1, 10., 22.), Some(Action::Set(1, -1.)));
    assert_eq!(ui.pointer(0, 122.5, 22.), Some(Action::Set(1, 0.25)));
    assert_eq!(ui.pointer(2, 190., 22.), Some(Action::Set(1, 1.)));
    ui.begin(0.);
    ui.with_state(ControlState::Disabled, |ui| {
        ui.compact_slider(&mut p, 1, area, "Pan", range)
    });
    assert_eq!(ui.step(1, 1), None);
    assert_eq!(ui.pointer(1, 10., 22.), None);
    ui.begin(0.);
    ui.register(
        1,
        area,
        "Volume",
        Role::Slider {
            min: 0.,
            max: 100.,
            value: 41.,
        },
    );
    assert_eq!(ui.step(1, 1), Some(Action::Set(1, 42.)));
    assert_eq!(ui.slider_step(1), None);
    ui.compact_slider(
        &mut p,
        2,
        area,
        "Invalid",
        Continuous {
            key_step: 0.,
            ..range
        },
    );
    assert!(ui.hit(2).is_none());
}

#[test]
fn full_name_and_value_survive_short_labels_and_reduced_motion() {
    let mut ui = Controls::default();
    ui.reduced = true;
    let mut image = Surface::new(336, 80).unwrap();
    let mut p = Canvas {
        pixels: &mut image,
        scale: 2.,
        fonts: &Fonts::default(),
    };
    let name = "Main e\u{301}dit · left microphone";
    for muted in [false, true] {
        ui.begin(0.1);
        ui.gain_row(
            &mut p,
            [1, 2],
            rect(0., 0., 168., 40.),
            GainRow {
                name,
                gain: 73.456,
                muted,
            },
        );
        ui.finish(&mut p);
        assert!(ui.hit(1).unwrap().label.ends_with(name));
        assert_eq!(
            ui.hit(2).unwrap().role,
            Role::Slider {
                min: 0.,
                max: 200.,
                value: 73.456
            }
        );
        assert!(!ui.moving);
    }
}

#[test]
fn compact_actions_and_choices_keep_semantic_labels_and_finish_animating() {
    use forma_engine::{ButtonStyle, Glyph, Item, SettingRow};
    let mut ui = Controls::default();
    let mut image = Surface::new(340, 280).unwrap();
    let fonts = Fonts::default();
    let mut p = Canvas {
        pixels: &mut image,
        scale: 1.,
        fonts: &fonts,
    };
    let row = SettingRow {
        label: "Custom size",
        detail: "Normal",
        value: "0 MB",
        error: Some("Enter 1 to 4000 MB."),
    };
    for frame in 0..100 {
        ui.begin(1. / 60.);
        ui.compact_button(
            &mut p,
            1,
            rect(5., 5., 32., 32.),
            "Reset settings",
            Some(Glyph::Reset),
            ButtonStyle::Icon,
        );
        ui.compact_button(
            &mut p,
            2,
            rect(50., 5., 110., 32.),
            "Cancel",
            None,
            ButtonStyle::Destructive,
        );
        ui.compact_dropdown(&mut p, 3, rect(5., 44., 240., 34.), row, frame >= 1);
        ui.compact_choices(&mut p, 4, rect(5., 82., 270., 66.), &[row], 0);
        ui.compact_menu(
            &mut p,
            5,
            rect(5., 155., 240., 95.),
            &[
                (Item::new("Remove", Glyph::Remove), "Del", true),
                (Item::new("Copy", Glyph::Copy), "", false),
            ],
        );
        ui.finish(&mut p);
        if frame == 0 {
            ui.pointer(1, 14., 19.);
        }
        if frame == 2 {
            assert_eq!(ui.pointer(2, 14., 19.), Some(Action::Activate(1)));
        }
    }
    assert_eq!(ui.hit(1).unwrap().label, "Reset settings");
    assert_eq!(ui.hit(2).unwrap().state, ControlState::Destructive);
    assert_eq!(ui.description(3).unwrap(), "0 MB Enter 1 to 4000 MB.");
    assert_eq!(ui.hit(3).unwrap().role, Role::Dropdown(true));
    assert!(ui.description(4).unwrap().contains("Enter 1"));
    assert_eq!(ui.hit(5).unwrap().state, ControlState::Destructive);
    assert!(!ui.moving);
}

#[test]
fn absolute_and_relative_adjustments_preserve_precision_and_limits() {
    let mut ui = Controls::default();
    let mut image = Surface::new(220, 80).unwrap();
    let mut p = Canvas {
        pixels: &mut image,
        scale: 1.,
        fonts: &Fonts::default(),
    };
    let area = rect(10., 10., 180., 22.);
    ui.begin(0.);
    ui.compact_slider(
        &mut p,
        10,
        area,
        "Gain",
        Continuous {
            min: -12.,
            max: 12.,
            value: -0.75,
            key_step: 0.5,
        },
    );
    ui.set_page_steps(10, 6);
    assert_eq!(
        ui.step(10, ui.page_steps(10).into()),
        Some(Action::Set(10, 2.25))
    );
    assert_eq!(ui.range_value(10, -0.125), Some(Action::Set(10, -0.125)));
    assert_eq!(ui.range_value(10, 1e55), Some(Action::Set(10, 12.)));
    assert_eq!(ui.range_value(10, f64::NAN), None);
    assert_eq!(ui.range_value(10, f64::NEG_INFINITY), None);
    ui.begin(0.);
    assert_eq!(ui.page_steps(10), 10);
    assert_eq!(ui.range_value(10, 1.), None);
    ui.precise_slider(&mut p, 10, area, "Level", (0., 100.), 40.);
    assert_eq!(ui.range_value(10, 41.6), Some(Action::Set(10, 42.)));
    ui.hits[0].state = ControlState::ReadOnly;
    assert_eq!(ui.range_value(10, 42.), None);
    assert_eq!(ui.step(10, 1), None);
}

#[test]
fn recycled_command_slots_cannot_inherit_a_press() {
    use forma_engine::{Command, CommandMenu, Glyph};
    let mut ui = Controls::default();
    let mut image = Surface::new(500, 370).unwrap();
    let mut p = Canvas {
        pixels: &mut image,
        scale: 1.,
        fonts: &Fonts::default(),
    };
    let mut menu = CommandMenu::new(
        (1..=64)
            .map(|id| Command::new(id, format!("Track {id}"), Glyph::Play, ""))
            .collect(),
    );
    let mut draw = |ui: &mut Controls, menu: &mut CommandMenu| {
        ui.begin(0.);
        ui.command_menu(&mut p, 100, rect(0., 0., 500., 370.), menu);
        ui.finish(&mut p);
    };
    draw(&mut ui, &mut menu);
    let first = ui.command_option(104).unwrap();
    assert_eq!((first.key, first.position, first.total), (1, 1, 64));
    let r = ui.hit(104).unwrap().rect;
    ui.pointer(1, r.cx(), r.cy());
    ui.key(105, true);
    menu.scroll(49);
    draw(&mut ui, &mut menu);
    assert!(!ui.pressed(105));
    assert_eq!(ui.key(105, false), None);
    assert_eq!(ui.pointer(2, r.cx(), r.cy()), None);
    let active = ui
        .hits
        .iter()
        .find(|h| h.role == Role::Choice(true))
        .unwrap();
    let info = ui.command_option(active.id).unwrap();
    assert_eq!((info.key, info.position, info.total), (50, 50, 64));
    ui.key(104, true);
    ui.cancel_key(104);
    assert_eq!(ui.key(104, false), None);
    menu.query.replace("not found");
    draw(&mut ui, &mut menu);
    assert!(ui.command_option(104).is_none());
}

#[test]
fn short_detents_track_the_drag_and_compact_release_is_one_shot() {
    let mut ui = Controls::default();
    let mut image = Surface::new(220, 48).unwrap();
    let mut p = Canvas {
        pixels: &mut image,
        fonts: &Fonts::default(),
        scale: 1.,
    };
    let area = rect(10., 4., 200., 40.);
    let draw = |ui: &mut Controls, p: &mut Canvas, value: f32, compact: bool, dt| {
        ui.begin(dt);
        p.pixels.fill(forma_engine::rgb(ui.theme.paper));
        if compact {
            ui.compact_slider(
                p,
                2,
                area,
                "Gain",
                Continuous {
                    min: 0.,
                    max: 10.,
                    value,
                    key_step: 0.1,
                },
            );
        } else {
            ui.precise_slider(p, 1, area, "Time", (0., 10.), value);
        }
        ui.finish(p);
    };
    ui.reduced = true;
    draw(&mut ui, &mut p, 0., false, 1.);
    ui.pointer(1, 23., 24.);
    assert_eq!(ui.pointer(0, 197., 24.), Some(Action::Set(1, 10.)));
    ui.reduced = false;
    ui.theme.design.playful = false;
    draw(&mut ui, &mut p, 10., false, 0.);
    // The thumb, rather than a tick, occupies the rightmost detent on
    // the very first drag frame, even when no presentation time has elapsed.
    let center = 4 * (24 * 220 + 197);
    let ink = ui.theme.ink.to_be_bytes();
    assert_eq!(&p.pixels.data()[center..center + 3], &ink[1..]);
    ui.pointer(2, 197., 24.);
    ui = Controls::default();
    draw(&mut ui, &mut p, 5., true, 1.);
    ui.pointer(1, 110., 24.);
    draw(&mut ui, &mut p, 5., true, 1.);
    ui.pointer(2, 110., 24.);
    draw(&mut ui, &mut p, 5., true, 0.09);
    assert!(ui.moving);
    draw(&mut ui, &mut p, 5., true, 1.);
    assert!(!ui.moving);
}
