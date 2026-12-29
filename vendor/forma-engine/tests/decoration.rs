use forma_engine::{rect, rgb, Canvas, Controls, Fonts, Glyph, Role, Surface};

fn frame(ui: &mut Controls, fonts: &Fonts, illustrated: bool, on: bool, dt: f32) -> Surface {
    let mut image = Surface::new(280, 120).unwrap();
    image.fill(rgb(ui.theme.paper));
    let mut p = Canvas {
        pixels: &mut image,
        fonts,
        scale: 1.,
    };
    ui.begin(dt);
    let switch = rect(10., 10., 260., 44.);
    let rail = rect(10., 65., 260., 44.);
    let value = if on { 68. } else { 23. };
    if illustrated {
        ui.toggle_with_icon(&mut p, 1, switch, "Audio", on, Some(Glyph::Cat));
        ui.comet_slider(&mut p, 2, rail, "Volume", (0., 100.), value);
    } else {
        ui.toggle(&mut p, 1, switch, "Audio", on);
        ui.linked_slider(&mut p, 2, rail, "Volume", (0., 100.), value);
    }
    ui.finish(&mut p);
    image
}

#[test]
fn artwork_is_local_and_transient_effects_leave_no_trace() {
    let mut ui = Controls::default();
    let fonts = Fonts::default();
    let plain = frame(&mut ui, &fonts, false, true, 0.);
    assert!(!ui.moving);
    let special = frame(&mut ui, &fonts, true, true, 0.);
    let split = 60 * 280 * 4;
    assert!(plain.data()[..split] != special.data()[..split]);
    assert!(plain.data()[split..] != special.data()[split..]);
    for (art, expected) in [(true, special), (false, plain)] {
        assert!(frame(&mut ui, &fonts, art, true, 0.).data() == expected.data());
        frame(&mut ui, &fonts, art, false, 1.0);
        let moving = frame(&mut ui, &fonts, art, true, 0.06);
        assert!(ui.moving && moving.data() != expected.data());
        assert_eq!(ui.hit(1).unwrap().role, Role::Toggle(true));
        assert!(matches!(
            ui.hit(2).unwrap().role,
            Role::Slider { value: 68., .. }
        ));
        let settled = frame(&mut ui, &fonts, art, true, 1.0);
        assert!(!ui.moving && settled.data() == expected.data());
        frame(&mut ui, &fonts, art, false, 0.05);
        ui.reduced = true;
        let reduced = frame(&mut ui, &fonts, art, true, 0.01);
        assert!(!ui.moving && reduced.data() == expected.data());
        ui.reduced = false;
    }
}

#[test]
fn text_edits_respect_character_boundaries_selection_and_limit() {
    use forma_engine::TextField;
    let mut f = TextField::new("été", 5);
    f.jump(-1, true);
    assert_eq!(f.selected(), "é");
    f.replace("ude!");
    assert_eq!(f.value(), "étude");
    f.select(1, 4);
    f.delete(false);
    assert_eq!(f.value(), "ée");
    f.delete(true);
    f.replace("A\nB");
    assert_eq!(f.value(), "ABe");
}

#[test]
fn mirrored_art_keeps_uniform_cells_at_fractional_scales() {
    use forma_engine::Kitten;
    let fonts = Fonts::default();
    for scale in [1_f32, 1.25, 1.5, 1.75, 2., 2.5] {
        let mut ui = Controls::default();
        let mut surface = Surface::new(520, 510).unwrap();
        let bounds = rect(31.3, 25.7, 124., 136.);
        let mut p = Canvas {
            pixels: &mut surface,
            scale,
            fonts: &fonts,
        };
        ui.begin(0.);
        Kitten::default().draw(&mut ui, &mut p, 1, bounds, "Pet");
        let u = (124. * scale / 38.).round() as usize;
        let left = (bounds.cx() * scale - 3.5 * u as f32).round() as usize;
        let floor = (bounds.bottom() * scale).round() as usize - 3 * u;
        // The entire face, including the ears and pupils, must mirror exactly.
        for y in floor - 25 * u..floor - 9 * u {
            let row = &p.pixels.pixels()[y * 520..(y + 1) * 520];
            for i in 0..10 * u {
                assert_eq!(
                    row[left - 1 - i],
                    row[left + u + i],
                    "scale={scale}, row={y}, offset={i}"
                );
            }
        }
        let eye = p.pixels.pixels()[(floor - 16 * u) * 520 + left + 4 * u];
        assert_eq!(eye.red(), (ui.theme.paper >> 16) as u8);
        // A mask with isolated marks must always create nine equal squares.
        let mask = Glyph::Custom([0x111, 0, 0, 0, 0x111, 0, 0, 0, 0x111]);
        p.pixels.fill(rgb(ui.theme.paper));
        p.glyph(mask, 66.4, 62.15, 18., ui.theme.ink);
        let full = p
            .pixels
            .pixels()
            .iter()
            .filter(|px| px.red() == (ui.theme.ink >> 16) as u8)
            .count();
        assert_eq!(full, 9 * ((scale * 2.).round() as usize).pow(2));
    }
}

#[test]
fn unchecked_box_keeps_empty_center_and_clear_space_on_hover() {
    let mut ui = Controls::default();
    let fonts = Fonts::default();
    let mut surface = Surface::new(220, 56).unwrap();
    let mut p = Canvas {
        pixels: &mut surface,
        scale: 1.,
        fonts: &fonts,
    };
    for phase in [0, 1, 2] {
        ui.pointer(phase, 20., 28.);
        ui.begin(0.18);
        p.pixels.fill(rgb(ui.theme.paper));
        ui.checkbox(&mut p, 1, rect(8., 6., 200., 44.), "Option", false);
        for y in 7..15 {
            for x in 7..33 {
                assert_eq!(
                    p.pixels.pixels()[y * 220 + x].red(),
                    (ui.theme.paper >> 16) as u8
                );
            }
        }
        for y in 23..33 {
            for x in 15..25 {
                assert_eq!(
                    p.pixels.pixels()[y * 220 + x],
                    p.pixels.pixels()[28 * 220 + 20]
                );
            }
        }
    }
}

#[test]
fn pixel_icons_move_as_whole_grids_at_fractional_scales() {
    let fonts = Fonts::default();
    let mut surface = Surface::new(120, 120).unwrap();
    let mut p = Canvas {
        pixels: &mut surface,
        scale: 1.,
        fonts: &fonts,
    };
    for &icon in Glyph::FAMILIES.iter().flat_map(|(_, marks)| *marks) {
        // Also verify the compact fallback independently for optical drawings.
        let icon = if icon.detail_frame(0).is_some() {
            Glyph::Custom(icon.rows())
        } else {
            icon
        };
        // Capture a one-pixel-per-cell baseline and compare every scaled cell.
        p.scale = 1.;
        p.pixels.fill(rgb(0));
        let side = icon.grid().len();
        let mid = side as f32 * 0.5;
        p.pixel_frame(icon, mid, mid, side as f32, 0xffffff, 0);
        let reference = p.pixels.clone();
        for scale in [1_f32, 1.25, 1.5, 1.75, 2., 2.5] {
            p.scale = scale;
            let unit = (18. * scale / side as f32).round() as usize;
            for (cx, cy) in [(23.7, 24.3), (24., 21.1), (23.9, 25.8)] {
                p.pixels.fill(rgb(0));
                p.pixel_frame(icon, cx, cy, 18., 0xffffff, 0);
                let x = (cx * scale - mid * unit as f32).round() as usize;
                let y = (cy * scale - mid * unit as f32).round() as usize;
                for j in 0..side * unit {
                    for i in 0..side * unit {
                        assert_eq!(
                            p.pixels.pixels()[(y + j) * 120 + x + i],
                            reference.pixels()[j / unit * 120 + i / unit],
                            "{icon:?} at {scale}×"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn month_pages_cover_leap_years_and_monday_first_offsets() {
    use forma_engine::YearMonth;
    let june = YearMonth::new(2026, 6).unwrap();
    assert_eq!(june.first_weekday(), 0);
    assert_eq!(june.offset(7).label(), "January 2027");
    assert_eq!(june.offset(7).first_weekday(), 4);
    assert_eq!(YearMonth::new(2000, 2).unwrap().days(), 29);
    assert_eq!(YearMonth::new(1900, 2).unwrap().days(), 28);
    assert_eq!(YearMonth::new(2024, 2).unwrap().days(), 29);
    assert!(YearMonth::new(2024, 13).is_none());
}

#[test]
fn transport_face_can_compress_without_resizing_the_ink() {
    use forma_engine::media::{Sequence, Transport};
    let fonts = Fonts::default();
    let seq = Sequence::new(240);
    for scale in [1_f32, 1.25, 1.5, 1.75, 2.] {
        let mut pixels = Surface::new(900, 144).unwrap();
        let mut p = Canvas {
            pixels: &mut pixels,
            scale,
            fonts: &fonts,
        };
        let mut transport = Transport::default();
        for playing in [false, true] {
            transport.playing = playing;
            let mut ui = Controls::default();
            let mut draw = |ui: &mut Controls| {
                ui.begin(1. / 60.);
                transport.controls(ui, &mut p, 10, rect(0., 0., 450., 72.), &seq, 24);
                ui.finish(&mut p);
                let b = ui.hit(10).unwrap().rect;
                let x = (b.cx() * scale).round() as usize;
                let y = (b.cy() * scale).round() as usize;
                // The center square covers the mark, excluding the moving edge of the disc.
                let radius = (scale * 9.).floor() as usize;
                let mut ink = Vec::new();
                for row in y - radius..y + radius {
                    let offset = row * 900 + x;
                    ink.extend_from_slice(&p.pixels.pixels()[offset - radius..offset + radius]);
                }
                ink
            };
            let rest = draw(&mut ui);
            let b = ui.hit(10).unwrap().rect;
            for phase in [1, 2] {
                ui.pointer(phase, b.cx(), b.cy());
                assert_eq!(ui.pressed(10), phase == 1);
                for frame in 0..12 {
                    assert!(
                        rest == draw(&mut ui),
                        "ink changed at {scale}×, phase {phase}, frame {frame}"
                    );
                }
            }
        }
    }
}

#[test]
fn icon_gestures_are_one_shot_and_respect_input_preferences() {
    use forma_engine::ControlState;
    let fonts = Fonts::default();
    let mut ui = Controls::default();
    let mut enabled = true;
    let draw = |ui: &mut Controls, dt, enabled| {
        let mut pixels = Surface::new(52, 52).unwrap();
        let mut p = Canvas {
            pixels: &mut pixels,
            fonts: &fonts,
            scale: 1.,
        };
        ui.begin(dt);
        ui.with_state(
            if enabled {
                ControlState::Ready
            } else {
                ControlState::Disabled
            },
            |ui| {
                ui.register(7, rect(5., 5., 42., 42.), "Cut", Role::Button);
                ui.animated_glyph(&mut p, 7, Glyph::Scissors, 26., 26., 18., 0xffffff);
            },
        );
        // Compare only the glyph, before the keyboard focus ring is drawn.
        let icon = p.pixels.clone();
        ui.finish(&mut p);
        icon
    };
    let rest = draw(&mut ui, 0., enabled);
    assert!(!ui.moving);
    ui.pointer(0, 20., 20.);
    draw(&mut ui, 0., enabled);
    ui.pointer(0, 0., 0.);
    draw(&mut ui, 0.05, enabled);
    assert!(!ui.moving);
    ui.pointer(0, 20., 20.);
    draw(&mut ui, 0., enabled);
    assert_eq!(draw(&mut ui, 0.05, enabled).data(), rest.data());
    assert_ne!(draw(&mut ui, 0.17, enabled).data(), rest.data());
    assert_eq!(draw(&mut ui, 1., enabled).data(), rest.data());
    draw(&mut ui, 0.2, enabled);
    assert!(!ui.moving);
    // Down and up can arrive between two paints.
    ui.pointer(1, 20., 20.);
    ui.pointer(2, 20., 20.);
    draw(&mut ui, 0., enabled);
    assert_ne!(draw(&mut ui, 0.14, enabled).data(), rest.data());
    ui.reduced = true;
    assert_eq!(draw(&mut ui, 0., enabled).data(), rest.data());
    assert!(!ui.moving);
    ui.reduced = false;
    ui.focus = Some(7);
    draw(&mut ui, 0., enabled);
    assert_ne!(draw(&mut ui, 0.14, enabled).data(), rest.data());
    ui.theme.design.playful = false;
    draw(&mut ui, 0., enabled);
    ui.key(7, true);
    ui.key(7, false);
    draw(&mut ui, 0., enabled);
    assert!(!ui.moving);
    ui.theme.design.playful = true;
    enabled = false;
    ui.focus = None;
    draw(&mut ui, 0., enabled);
    ui.focus = Some(7);
    draw(&mut ui, 0., enabled);
    assert!(!ui.moving);
}

#[test]
fn detailed_controls_preserve_every_cell_and_mirror_at_fractional_scales() {
    use Glyph::*;
    let fonts = Fonts::default();
    let mut surface = Surface::new(72, 72).unwrap();
    let mut p = Canvas {
        pixels: &mut surface,
        fonts: &fonts,
        scale: 1.,
    };
    let icons: Vec<_> = Glyph::FAMILIES
        .iter()
        .flat_map(|(_, icons)| *icons)
        .copied()
        .filter(|g| g.detail_frame(0).is_some())
        .collect();
    for (name, group) in Glyph::FAMILIES {
        if matches!(
            *name,
            "Sound"
                | "Tools"
                | "Files"
                | "Layout"
                | "Navigation"
                | "Actions"
                | "Editing"
                | "Workspace"
        ) {
            assert!(group.iter().all(|icon| icons.contains(icon)), "{name}");
        }
    }
    let mut masters = std::collections::BTreeSet::new();
    for icon in icons {
        let rest = icon.detail_frame(0).unwrap();
        assert!(masters.insert(rest), "duplicate {icon:?}");
        assert_eq!(Some(rest), icon.detail_frame(Glyph::MOTION_STEPS));
        assert!((1..Glyph::MOTION_STEPS).any(|s| icon.detail_frame(s) != Some(rest)));
        p.scale = 1.;
        p.pixels.fill(rgb(0));
        p.pixel_frame(icon, 16., 16., 12., 0xffffff, 0);
        let compact = p.pixels.clone();
        p.pixels.fill(rgb(0));
        p.glyph(Custom(icon.rows()), 16., 16., 12., 0xffffff);
        assert_eq!(compact.data(), p.pixels.data());
        for step in 0..=Glyph::MOTION_STEPS {
            let frame = icon.detail_frame(step).unwrap();
            if matches!(icon, Speaker | Muted | Scissors | Settings) {
                assert!(frame.iter().eq(frame.iter().rev()), "{icon:?} at {step}");
            }
            if icon == Settings {
                assert_eq!(frame, frame.map(u16::reverse_bits));
            }
            if let Some(other) = match icon {
                Undo => Some(Redo),
                Left => Some(Right),
                TrimStart => Some(TrimEnd),
                ArrowLeft => Some(ArrowRight),
                Sidebar => Some(SidebarRight),
                _ => None,
            } {
                assert_eq!(Some(frame.map(u16::reverse_bits)), other.detail_frame(step));
            }
            if matches!(icon, Cinema | Plus | Minus | Close | Maximize | Hash) {
                assert!(frame.iter().eq(frame.iter().rev()), "{icon:?} at {step}");
                assert_eq!(frame, frame.map(u16::reverse_bits), "{icon:?} at {step}");
            }
            if icon == Cinema {
                for part in [&frame[..8], &frame[8..]] {
                    assert_eq!(part.iter().map(|r| r.count_ones()).sum::<u32>(), 36);
                }
            }
            if icon == Muted {
                let on = Speaker.detail_frame(step).unwrap();
                for (a, b) in on.into_iter().zip(frame) {
                    assert_eq!(a >> 7, b >> 7);
                    assert_eq!((a | b) & 0x80, 0);
                }
            }
            for (scale, edge) in [
                (1., 16),
                (1.25, 20),
                (1.5, 24),
                (1.75, 28),
                (2., 32),
                (2.5, 40),
            ] {
                p.scale = scale;
                p.pixels.fill(rgb(0));
                p.pixel_frame(icon, 35.8 / scale, 36.2 / scale, 18., 0xffffff, step);
                let read = |x: usize, y: usize| p.pixels.pixels()[72 * y + x].red() != 0;
                let start = 36 - edge / 2;
                for (row, bits) in frame.into_iter().enumerate() {
                    for col in 0..16 {
                        let center = |i: usize| start + (2 * i + 1) * edge / 32;
                        assert_eq!(
                            read(center(col), center(row)),
                            bits & (0x8000 >> col) != 0,
                            "{icon:?} at {step} and {scale}x"
                        );
                    }
                }
                if matches!(icon, Speaker | Muted | Scissors | Settings) {
                    for y in start..36 {
                        for x in start..start + edge {
                            assert_eq!(read(x, y), read(x, 71 - y));
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn toolbar_icons_stay_inside_small_slots_and_match_at_common_sizes() {
    let fonts = Fonts::default();
    let mut surface = Surface::new(48, 48).unwrap();
    let mut p = Canvas {
        pixels: &mut surface,
        scale: 1.,
        fonts: &fonts,
    };
    for &icon in Glyph::FAMILIES
        .iter()
        .flat_map(|(_, icons)| *icons)
        .filter(|g| g.detail_frame(0).is_some())
    {
        for step in 0..Glyph::MOTION_STEPS {
            p.scale = 1.;
            p.pixels.fill(rgb(0));
            p.pixel_frame(icon, 24., 24., 14., 0xffffff, step);
            assert!(
                p.pixels
                    .pixels()
                    .iter()
                    .enumerate()
                    .all(|(i, &pixel)| pixel.red() == 0
                        || ((17..31).contains(&(i % 48)) && (17..31).contains(&(i / 48)))),
                "{icon:?} at {step}"
            );
        }
        for scale in [1., 1.25, 1.5, 1.75, 2.] {
            p.scale = scale;
            p.pixels.fill(rgb(0));
            p.pixel_frame(icon, 24. / scale, 24. / scale, 16., 0xffffff, 0);
            let small = p.pixels.clone();
            p.pixels.fill(rgb(0));
            p.pixel_frame(icon, 24. / scale, 24. / scale, 18., 0xffffff, 0);
            assert_eq!(small.data(), p.pixels.data(), "{icon:?} at {scale}x");
        }
    }
}

#[test]
fn transport_marks_keep_silhouette_and_center_at_fractional_scales() {
    use Glyph::*;
    let fonts = Fonts::default();
    let mut surface = Surface::new(96, 96).unwrap();
    let mut p = Canvas {
        pixels: &mut surface,
        scale: 1.,
        fonts: &fonts,
    };
    for scale in [1., 1.25, 1.5, 1.75, 2., 2.5] {
        p.scale = scale;
        let center = 48. / scale;
        for size in [14., 16., 18., 24.] {
            for g in [Play, Pause, Stop, Previous, Next, Repeat] {
                p.pixels.fill(rgb(0));
                p.glyph(g, center, center, size, 0xffffff);
                let mut area = 0.;
                let mut moment = (0., 0.);
                for (i, pixel) in p.pixels.pixels().iter().enumerate() {
                    let weight = pixel.red() as f32 / 255.;
                    if weight == 0. {
                        continue;
                    }
                    let x = (i % 96) as f32 - 47.5;
                    let y = (i / 96) as f32 - 47.5;
                    assert!(
                        x.abs().max(y.abs()) <= size * scale * 0.5 + 0.5,
                        "{g:?} overflows"
                    );
                    area += weight;
                    moment.0 += x * weight;
                    moment.1 += y * weight;
                }
                let coverage = area / (size * scale).powi(2);
                assert!(
                    (0.18..0.51).contains(&coverage),
                    "{g:?} at {size} x {scale}: {coverage}"
                );
                assert!(moment.1.abs() / area < 0.3, "{g:?} vertical drift");
                assert!(
                    moment.0.abs() / area < size * scale * 0.1,
                    "{g:?} horizontal drift"
                );
                if g == Play {
                    let rows: Vec<usize> = p
                        .pixels
                        .pixels()
                        .chunks_exact(96)
                        .map(|row| row.iter().filter(|v| v.red() > 127).count())
                        .collect();
                    assert!(rows[47] >= rows[45] && rows[45] >= rows[43] && rows[47] > rows[43]);
                }
            }
        }
    }
}

#[test]
fn utility_symbols_and_pixel_illustrations_share_a_motion_clock() {
    use Glyph::*;
    let fonts = Fonts::default();
    let mut surface = Surface::new(64, 64).unwrap();
    let mut p = Canvas {
        pixels: &mut surface,
        scale: 1.,
        fonts: &fonts,
    };
    let mut unique = std::collections::HashSet::new();
    for &g in Glyph::FAMILIES.iter().flat_map(|(_, icons)| *icons) {
        if matches!(
            g,
            Cat | Vial
                | Cabin
                | Fireflies
                | City
                | CityLights
                | Cloud
                | Rain
                | Ghost
                | GhostSleep
                | Pine
                | Balloon
        ) {
            assert!(g.vector_paths().is_none());
            for step in 0..Glyph::MOTION_STEPS {
                p.pixels.fill(rgb(0));
                p.pixel_frame(g, 32., 32., 24., 0xffffff, step);
                let pixel = p.pixels.clone();
                p.pixels.fill(rgb(0));
                p.glyph_frame(g, 32., 32., 24., 0xffffff, step);
                assert_eq!(p.pixels.data(), pixel.data(), "{g:?} at {step}");
            }
            continue;
        }
        let (fill, stroke, width) = g.vector_paths().expect("utility symbol");
        assert!(!fill.is_empty() || !stroke.is_empty());
        assert!(stroke.is_empty() || (width.is_finite() && width > 0.));
        assert!(unique.insert((fill, stroke)), "duplicate paths for {g:?}");
        let rest = [1., 0., 0., 1., 0., 0.];
        assert_eq!(g.vector_pose(0), rest);
        assert_ne!(g.vector_pose(5), rest);
        assert_eq!(g.vector_pose(Glyph::MOTION_STEPS - 1), rest);
        for scale in [1., 1.25, 1.5, 2.] {
            p.scale = scale;
            let center = 32. / scale;
            for size in [14., 18., 24.] {
                p.pixels.fill(rgb(0));
                p.glyph(g, center, center, size, 0xffffff);
                let limit = size * scale * 0.5 + 0.5;
                let mut visible = false;
                for (i, pixel) in p.pixels.pixels().iter().enumerate() {
                    if pixel.red() == 0 {
                        continue;
                    }
                    visible = true;
                    let x = (i % 64) as f32 - 31.5;
                    let y = (i / 64) as f32 - 31.5;
                    assert!(
                        x.abs().max(y.abs()) <= limit,
                        "{g:?} overflows {size} at {scale}x"
                    );
                }
                assert!(visible, "{g:?} vanished at {size} and {scale}x");
            }
        }
        p.scale = 1.;
    }
}
