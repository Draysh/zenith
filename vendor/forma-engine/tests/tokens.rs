use forma_engine::{contrast, tokens::*, Theme};

fn check(t: Theme, palette: Palette) {
    for (ink, backdrop) in [
        (palette.background_ink, t.paper),
        (palette.surface_ink, t.face),
        (palette.well_ink, t.well),
        (palette.primary_ink, t.accent),
        (palette.secondary, t.paper),
        (palette.accent_text, t.paper),
    ] {
        assert!(
            contrast(ink, backdrop) >= TEXT_CONTRAST,
            "{ink:06x} on {backdrop:06x}"
        );
    }
    for ink in [palette.boundary, palette.focus] {
        assert!(contrast(ink, t.paper) >= CONTROL_CONTRAST);
    }
}

#[test]
fn accents_work_on_both_themes_even_when_the_system_choice_is_opposite() {
    for (_, dark, light) in ACCENTS {
        for selected in [false, true] {
            for accent in [dark, light] {
                let t = Theme::new(selected, accent);
                let palette = Palette::from(t);
                check(t, palette);
                assert_eq!(palette.background_ink, t.ink);
                assert_eq!(
                    palette.focus == accent,
                    contrast(accent, t.paper) >= CONTROL_CONTRAST
                );
            }
        }
    }
}

#[test]
fn custom_surfaces_resolve_independently_and_retain_accessible_overrides() {
    for gray in 0..=255 {
        let neutral = gray * 0x010101;
        let theme = Theme {
            paper: neutral,
            face: 0xffffff - neutral,
            well: 0x7d5640,
            accent: neutral,
            secondary: neutral,
            ..Theme::default()
        };
        check(theme, Palette::with_accent_ink(theme, neutral));
    }
    let theme = Theme {
        paper: 0x82e0cb,
        face: 0x070b1f,
        well: 0xffdf8b,
        ..Theme::default()
    };
    let palette = Palette::with_accent_ink(theme, 0x280931);
    check(theme, palette);
    assert_eq!(palette.primary_ink, 0x280931);
    assert_eq!(palette.surface_ink, theme.ink);
    assert_eq!(palette.background_ink, 0);
    assert_eq!(palette.well_ink, 0);
}
