use forma_engine::{
    media::{Sequence, Transport},
    rect, rgb, ButtonStyle, Canvas, Continuous, Controls, Fonts, Surface, Toast,
};

#[test]
fn transport_arrives_in_pairs_without_moving_targets() {
    let mut ui = Controls::default();
    let mut image = Surface::new(440, 60).unwrap();
    let mut p = Canvas {
        pixels: &mut image,
        scale: 1.,
        fonts: &Fonts::default(),
    };
    let seq = Sequence::new(300);
    let player = Transport::default();
    let mut render = |ui: &mut Controls, dt| {
        p.pixels.fill(rgb(ui.theme.paper));
        ui.begin(dt);
        player.controls(ui, &mut p, 10, rect(10., 8., 420., 44.), &seq, 30);
        ui.finish(&mut p);
        let mut tiles = vec![];
        for id in 10..14 {
            let b = ui.hit(id).unwrap().rect;
            let mut tile = Vec::new();
            for y in b.y as usize..b.bottom() as usize {
                let x = b.x as usize;
                let start = 4 * (y * 440 + x);
                tile.extend_from_slice(&p.pixels.data()[start..start + 4 * b.w as usize]);
            }
            tiles.push(((b.x, b.y), tile));
        }
        tiles
    };
    let rest = render(&mut ui, 0.);
    Transport::arrive(&mut ui, 10);
    let first = render(&mut ui, 0.040);
    assert_ne!(first[0].1, rest[0].1);
    assert_eq!(first[1..], rest[1..]);
    let second = render(&mut ui, 0.070);
    for id in 1..=2 {
        assert_ne!(second[id].1, rest[id].1);
        assert_eq!(second[id].0, rest[id].0);
    }
    assert_eq!(second[3], rest[3]);
    assert_eq!(render(&mut ui, 0.5), rest);
    assert!(!ui.moving);
    ui.reduced = true;
    Transport::arrive(&mut ui, 10);
    assert_eq!(render(&mut ui, 0.045), rest);
    assert!(!ui.moving);
}

#[test]
fn only_actual_changes_run_and_suppression_cancels_the_tail() {
    let mut ui = Controls::default();
    ui.theme.glass = true;
    ui.theme.liquid = true;
    let mut image = Surface::new(225, 72).unwrap();
    let mut p = Canvas {
        pixels: &mut image,
        scale: 1.,
        fonts: &Fonts::default(),
    };
    let mut render = |ui: &mut Controls, on, dt| {
        p.pixels.fill(rgb(ui.theme.paper));
        ui.begin(dt);
        ui.compact_button(
            &mut p,
            1,
            rect(8., 6., 110., 36.),
            "Export",
            None,
            ButtonStyle::Primary,
        );
        ui.clip_favorite(&mut p, 2, rect(134., 6., 36., 36.), on);
        ui.compact_slider(
            &mut p,
            3,
            rect(8., 46., 190., 20.),
            "Gain",
            Continuous {
                min: 0.,
                max: 1.,
                value: if on { 0.625 } else { 0.5 },
                key_step: 0.01,
            },
        );
        ui.finish(&mut p);
        p.pixels.data().to_vec()
    };
    let rest = render(&mut ui, true, 0.016);
    assert!(!ui.moving);
    ui.key(1, true);
    ui.key(1, false);
    render(&mut ui, false, 0.01);
    let peak = render(&mut ui, true, 0.10);
    assert!(ui.moving);
    for range in [6..42, 46..66] {
        let span = range.start * 900..range.end * 900;
        assert_ne!(peak[span.clone()], rest[span]);
    }
    ui.reduced = true;
    assert_eq!(render(&mut ui, true, 0.01), rest);
    assert!(!ui.moving);
    ui.reduced = false;
    assert_eq!(render(&mut ui, true, 0.01), rest);
    assert!(!ui.moving);
}

#[test]
fn export_visit_ends_and_never_appears_for_unrelated_messages() {
    let mut ui = Controls::default();
    let mut toast = Toast::default();
    let mut image = Surface::new(310, 100).unwrap();
    let mut p = Canvas {
        pixels: &mut image,
        scale: 1.,
        fonts: &Fonts::default(),
    };
    let mut render = |ui: &mut Controls, toast: &mut Toast, dt| {
        p.pixels.fill(rgb(ui.theme.paper));
        ui.begin(dt);
        toast.paint(ui, &mut p, rect(0., 0., 310., 100.), dt);
        ui.finish(&mut p);
        p.pixels.data()[..310 * 4 * 38].to_vec()
    };
    let empty = render(&mut ui, &mut toast, 0.);
    toast.saved("Export saved");
    assert_ne!(render(&mut ui, &mut toast, 0.68), empty);
    assert_eq!(render(&mut ui, &mut toast, 1.), empty);
    toast.saved("Export saved");
    toast.show("Another notice", None);
    assert_eq!(render(&mut ui, &mut toast, 0.68), empty);
    ui.theme.design.playful = false;
    toast.saved("Export saved");
    assert_eq!(render(&mut ui, &mut toast, 0.68), empty);
}

#[test]
fn playback_folds_from_its_current_shape_even_during_an_interruption() {
    use forma_engine::{
        media::{media_action, play_button},
        Glyph, Item,
    };
    let fonts = Fonts::default();
    for compact in [false, true] {
        let mut ui = Controls::default();
        let bounds = rect(0., 0., 40., 40.);
        let mut surface = Surface::new(240, 240).unwrap();
        let mut render = |ui: &mut Controls, playing, dt| {
            let mut p = Canvas {
                pixels: &mut surface,
                fonts: &fonts,
                scale: 6.,
            };
            p.pixels.fill(rgb(ui.theme.paper));
            ui.begin(dt);
            let name = if playing { "Pause" } else { "Play" };
            if compact {
                let glyph = if playing { Glyph::Pause } else { Glyph::Play };
                media_action(ui, &mut p, 1, bounds, Item::new(name, glyph), None);
            } else {
                play_button(ui, &mut p, 1, bounds, playing, 15.);
            }
            ui.finish(&mut p);
            let hit = ui.hit(1).unwrap();
            assert_eq!(hit.label, name);
            assert_eq!(hit.rect, bounds);
            p.pixels.data().to_vec()
        };
        let play = render(&mut ui, false, 0.);
        let first = render(&mut ui, true, 0.0001);
        let half = render(&mut ui, true, 0.073);
        assert!(ui.moving && half != play);
        // Joining a triangle from two halves must not punch a notch into
        // the first frame. Allow minor raster variation along its contour.
        let delta = |other: &[u8]| {
            play.iter()
                .zip(other)
                .map(|(a, b)| a.abs_diff(*b) as u64)
                .sum::<u64>()
        };
        assert!(delta(&first) * 20 < delta(&half));
        let reversed = render(&mut ui, false, 0.);
        assert!(reversed == half && ui.moving);
        assert!(render(&mut ui, false, 1.) == play && !ui.moving);
        let pause = render(&mut ui, true, 1.);
        assert!(pause != half && !ui.moving);
        render(&mut ui, false, 0.040);
        ui.reduced = true;
        assert!(render(&mut ui, true, 0.) == pause && !ui.moving);
        ui.reduced = false;
        assert!(render(&mut ui, true, 0.016) == pause && !ui.moving);
    }
}

#[test]
fn clip_grid_hands_emphasis_over_without_delaying_selection() {
    use forma_engine::{
        media::{ClipGrid, ClipTile},
        Role,
    };
    let mut ui = Controls::default();
    let mut grid = ClipGrid::default();
    let mut surface = Surface::new(240, 96).unwrap();
    let fonts = Fonts::default();
    let ids = [42, 7];
    let mut render = |ui: &mut Controls, index, dt| {
        grid.select(&ids, index, false, false);
        let mut p = Canvas {
            pixels: &mut surface,
            scale: 1.,
            fonts: &fonts,
        };
        p.pixels.fill(rgb(ui.theme.paper));
        ui.begin(dt);
        for (i, id) in ids.into_iter().enumerate() {
            let card = rect(6. + i as f32 * 120., 6., 108., 82.);
            grid.tile(
                ui,
                &mut p,
                100,
                card,
                ClipTile {
                    id,
                    name: "Clip",
                    starred: false,
                },
                |p, b, r| p.round(b, r, 0x555566),
            );
            let hit = ui.hit(100 + id).unwrap();
            assert_eq!(hit.rect, card);
            assert_eq!(hit.role, Role::Choice(index == i));
        }
        ui.finish(&mut p);
        p.pixels.data().to_vec()
    };
    let left = render(&mut ui, 0, 0.);
    assert!(!ui.moving);
    assert!(render(&mut ui, 1, 0.) == left && ui.moving);
    let mid = render(&mut ui, 1, 0.060);
    assert!(mid != left && ui.moving);
    let right = render(&mut ui, 1, 1.);
    assert!(right != left && right != mid && !ui.moving);
    ui.reduced = true;
    assert!(render(&mut ui, 0, 0.) == left && !ui.moving);
}
