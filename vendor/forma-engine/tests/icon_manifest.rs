use forma_engine::{Glyph, Glyph::*};
use std::collections::BTreeSet;

#[test]
fn asset_ids_are_unique_and_independent_of_direction() {
    let mut ids = BTreeSet::new();
    for &(_, icons) in Glyph::FAMILIES {
        for &icon in icons {
            let id = icon.id().unwrap();
            assert!(ids.insert(id), "duplicate ID {id}");
            assert!(id.split('-').all(|word| !word.is_empty()
                && word
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())));
            assert_eq!(Glyph::from_id(id), Some(icon));
            for rtl in [false, true] {
                assert_eq!(Glyph::for_action(id, rtl), Some(icon));
            }
        }
    }
    assert_eq!(ids.len(), 96);
    for (id, icon) in [
        ("save", Save),
        ("previous", Previous),
        ("previous-frame", PreviousFrame),
        ("previous-cut", PreviousCut),
        ("first-frame", FirstFrame),
        ("restart", Restart),
        ("repeat", Repeat),
        ("next", Next),
        ("next-frame", NextFrame),
        ("next-cut", NextCut),
        ("last-frame", LastFrame),
    ] {
        assert_eq!(icon.id(), Some(id));
    }
}

#[test]
fn only_reading_order_actions_switch_sides() {
    for (action, ltr, rtl) in [
        ("back", Left, Right),
        ("forward", Right, Left),
        ("return", ArrowLeft, ArrowRight),
    ] {
        assert_eq!(Glyph::from_id(action), None);
        assert_eq!(Glyph::for_action(action, false), Some(ltr));
        assert_eq!(Glyph::for_action(action, true), Some(rtl));
    }
    for unknown in ["", "Save", "Speichern", "invented-id"] {
        let icon = Glyph::for_action(unknown, true);
        assert_eq!(icon, None);
        assert_eq!(icon.unwrap_or(Glyph::MISSING), Question);
    }
    assert_eq!(Custom([0; 9]).id(), None);
    assert_eq!(Custom([0; 9]).rust_name(), None);
}

#[test]
fn resting_ink_includes_strokes_and_preserves_pixel_grid_coordinates() {
    for &(_, icons) in Glyph::FAMILIES {
        for &icon in icons {
            let [x, y, w, h] = icon.ink_bounds().unwrap();
            let [left, top, width, height] = icon.view_box();
            assert!(w > 0. && h > 0., "{icon:?} has no ink");
            assert!(
                x >= left && y >= top && x + w <= width && y + h <= height,
                "{icon:?} extends outside its view box: {:?}",
                icon.ink_bounds()
            );
            let side = if icon.vector_paths().is_some() {
                18.
            } else if icon.detail_frame(0).is_some() {
                16.
            } else {
                9.
            };
            assert_eq!(icon.view_box(), [0., 0., side, side]);
            assert_eq!(icon.baseline(), side - if side == 9. { 1. } else { 2. });
        }
    }

    // One horizontal centerline. Both round caps must count toward its width.
    let [x, y, w, h] = Minimize.ink_bounds().unwrap();
    let stroke = Minimize.vector_paths().unwrap().2;
    assert!((x - (3. - stroke / 2.)).abs() < 0.001);
    assert!((y - (9. - stroke / 2.)).abs() < 0.001);
    assert!((w - (12. + stroke)).abs() < 0.001);
    assert!((h - stroke).abs() < 0.001);
    assert_eq!(Pine.ink_bounds(), Some([2., 1., 12., 14.]));
    assert_eq!(Custom([0; 9]).ink_bounds(), None);
    let mut dots = [0; 9];
    dots[2] = 1 << 8;
    dots[4] = 1;
    assert_eq!(Custom(dots).ink_bounds(), Some([0., 2., 9., 3.]));
}
