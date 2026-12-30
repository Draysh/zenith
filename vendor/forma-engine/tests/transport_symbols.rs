use forma_engine::{rgb, Canvas, Fonts, Glyph, Glyph::*, Surface};

#[test]
fn transport_actions_are_distinct_at_toolbar_sizes() {
    let actions = [
        FirstFrame,
        PreviousCut,
        PreviousFrame,
        Previous,
        Restart,
        Repeat,
        Next,
        NextFrame,
        NextCut,
        LastFrame,
        Reset,
        Left,
        Right,
    ];
    let mut surface = Surface::new(40, 40).unwrap();
    let mut canvas = Canvas {
        pixels: &mut surface,
        fonts: &Fonts::default(),
        scale: 1.,
    };
    for (size, scale) in [(14., 1.), (18., 1.), (18., 1.25), (18., 2.)] {
        canvas.scale = scale;
        let mut silhouettes = std::collections::HashSet::new();
        for glyph in actions {
            canvas.pixels.fill(rgb(0));
            let center = 20. / scale;
            canvas.glyph(glyph, center, center, size, 0xffffff);
            let mask: Vec<_> = canvas
                .pixels
                .pixels()
                .iter()
                .map(|px| px.red() >= 128)
                .collect();
            assert!(mask.contains(&true), "empty {glyph:?}");
            assert!(
                silhouettes.insert(mask),
                "ambiguous {glyph:?} at {size}×{scale}"
            );
        }
    }
}

#[test]
fn mirrored_step_cut_and_boundary_marks_keep_their_gaps_in_motion() {
    for (left, right, parts) in [
        (PreviousFrame, NextFrame, 2),
        (PreviousCut, NextCut, 2),
        (FirstFrame, LastFrame, 3),
    ] {
        for step in 0..=Glyph::MOTION_STEPS {
            let [a, b, c, d, x, y] = left.vector_pose(step);
            assert_eq!(right.vector_pose(step), [a, b, c, d, -x, y]);
            if step == 5 {
                assert!(x < 0.);
            }
            for detail in [false, true] {
                let mask = |glyph: Glyph| {
                    if detail {
                        glyph.detail_frame(step).unwrap()
                    } else {
                        glyph.motion_frame(step)
                    }
                };
                for (l, r) in mask(left).into_iter().zip(mask(right)) {
                    // The compact grid has one extra column of padding on the right.
                    assert_eq!(l, r.reverse_bits() << usize::from(!detail));
                    if l != 0 {
                        assert_eq!(
                            (l & !(l << 1)).count_ones(),
                            parts,
                            "{left:?} at {step}, detail={detail}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn playback_uses_exact_resting_shapes_and_monotonic_optical_sizes() {
    for (phase, glyph) in [(-0.2, Play), (0., Play), (1., Pause), (1.2, Pause)] {
        assert_eq!(Glyph::playback_path(phase), glyph.vector_paths().unwrap().0);
    }
    for i in 1..48 {
        let path = Glyph::playback_path(i as f32 / 48.);
        assert_eq!(path.matches('Z').count(), 2);
        assert!(!path.contains("NaN") && !path.contains("inf"));
    }
    for (diameter, size) in [(26., 18.), (30., 18.), (40., 24.), (62., 34.)] {
        assert_eq!(Glyph::playback_size(diameter), size);
    }
    let mut previous = 0.;
    for i in 0..=384 {
        let d = i as f32 * 0.25;
        let size = Glyph::playback_size(d);
        assert!(size >= previous && size <= d);
        previous = size;
    }
}
