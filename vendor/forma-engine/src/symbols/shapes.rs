use super::Pen;
use crate::Glyph::{self, *};

pub(super) fn draw(g: Glyph, f: &mut Pen, p: &mut Pen) -> Option<f32> {
    let mut width = 1.65;
    match g {
        Play => f.play(0.),
        Pause => f.play(1.),
        Previous | Next => {
            let x = |v: f32| if g == Previous { 18. - v } else { v };
            f.polygon(&[(x(2.15), 1.8), (x(13.1), 9.), (x(2.15), 16.2)], 1.9);
            f.rect(x(14.675) - 1.375, 2.55, 2.75, 12.9, 1.24);
        }
        FirstFrame | LastFrame => {
            let x = |v: f32| if g == FirstFrame { 18. - v } else { v };
            f.polygon(&[(x(1.35), 2.), (x(10.3), 9.), (x(1.35), 16.)], 1.7);
            for bar in [11.95, 15.8] {
                f.rect(x(bar) - 1., 2.55, 2., 12.9, 0.95);
            }
        }
        PreviousFrame | NextFrame | PreviousCut | NextCut => {
            width = 2.1;
            let back = matches!(g, PreviousFrame | PreviousCut);
            let x = |v: f32| if back { 18. - v } else { v };
            let chevron = |a: f32| [(x(a), 3.8), (x(a + 5.2), 9.), (x(a), 14.2)];
            if matches!(g, PreviousFrame | NextFrame) {
                p.line(&[(x(3.9), 3.6), (x(3.9), 14.4)]);
                p.line(&chevron(8.65));
            } else {
                p.line(&chevron(2.8));
                p.line(&chevron(10.));
            }
        }
        Restart => {
            width = 1.8;
            p.line(&[(8.55, 1.1), (6.25, 3.4), (8.55, 5.7)]);
            p.0.move_to(6.5, 3.4);
            p.0.line_to(9., 3.4);
            p.0.cubic_to(12.6, 3.4, 15.5, 6.3, 15.5, 9.9);
            p.0.cubic_to(15.5, 13.5, 12.6, 16.4, 9., 16.4);
            p.0.cubic_to(5.4, 16.4, 2.5, 13.5, 2.5, 9.9);
            p.0.quad_to(2.5, 8.15, 3.3, 6.8);
            f.polygon(&[(7.35, 6.95), (12.25, 9.9), (7.35, 12.85)], 0.95);
        }
        Stop => f.rect(3., 3., 12., 12., 2.05),
        Repeat => {
            width = 1.85;
            for d in [1., -1.] {
                let x = |a: f32| 9. + a * d;
                p.0.move_to(x(-7.), x(0.35));
                p.0.line_to(x(-7.), x(-1.6));
                p.0.cubic_to(x(-7.), x(-3.48), x(-5.65), x(-4.8), x(-3.9), x(-4.8));
                p.0.line_to(x(4.2), x(-4.8));
                p.line(&[(x(1.9), x(-7.3)), (x(4.45), x(-4.8)), (x(1.9), x(-2.3))]);
            }
        }
        // Waves are intentionally distinct at the smallest menu sizes.
        Sine => {
            width = 1.95;
            p.0.move_to(1.3, 9.);
            p.0.cubic_to(3.9, -0.75, 6.45, -0.75, 9., 9.);
            p.0.cubic_to(11.55, 18.75, 14.1, 18.75, 16.7, 9.);
        }
        Triangle => {
            width = 1.95;
            p.line(&[(1.6, 14.), (9., 3.45), (16.4, 14.)]);
        }
        Square => {
            width = 1.95;
            p.line(&[
                (2., 13.5),
                (2., 4.5),
                (9., 4.5),
                (9., 13.5),
                (16., 13.5),
                (16., 4.5),
            ]);
        }
        Speaker | Muted => {
            f.polygon(
                &[
                    (1., 5.9),
                    (4.45, 5.9),
                    (9.15, 1.8),
                    (9.15, 16.2),
                    (4.45, 12.1),
                    (1., 12.1),
                ],
                1.35,
            );
            if g == Speaker {
                p.0.move_to(11.75, 6.55);
                p.0.quad_to(13.45, 9., 11.75, 11.45);
                p.0.move_to(14.55, 4.);
                p.0.cubic_to(17., 6.85, 17., 11.15, 14.55, 14.);
            } else {
                p.line(&[(12., 6.9), (16.25, 11.1)]);
                p.line(&[(16.25, 6.9), (12., 11.1)]);
            }
        }
        Solo => {
            width = 2.1;
            p.0.move_to(13.7, 4.95);
            p.0.cubic_to(12.4, 0.8, 4.15, 1.15, 4.15, 5.6);
            p.0.cubic_to(4.15, 10.2, 14., 7.5, 14., 12.4);
            p.0.cubic_to(14., 16.8, 5.3, 17.1, 3.8, 12.9);
        }
        Feather => {
            p.0.move_to(4.6, 8.35);
            p.0.line_to(10.2, 2.7);
            p.0.cubic_to(13.3, -0.36, 18.45, 4.45, 15.2, 7.8);
            p.0.line_to(12.85, 10.15);
            p.0.line_to(10.5, 10.15);
            p.line(&[(10.65, 12.35), (9.55, 13.45), (4.6, 13.45), (4.6, 8.35)]);
            p.line(&[(1.5, 16.45), (11.95, 6.)]);
        }
        Bolt => f.polygon(
            &[
                (10.5, 0.4),
                (2.2, 10.45),
                (8.2, 10.45),
                (7.35, 17.6),
                (15.8, 7.55),
                (9.8, 7.55),
            ],
            1.28,
        ),
        Bounce => {
            f.circle(9., 5.45, 4.15);
            p.0.move_to(2., 11.7);
            p.0.cubic_to(4.85, 16.7, 13.15, 16.7, 16., 11.7);
        }
        Fluid => {
            width = 2.;
            p.0.move_to(1.7, 14.);
            p.0.cubic_to(12.6, 14., 5.4, 4., 16.3, 4.);
        }
        Balanced => {
            width = 2.;
            p.0.move_to(1.6, 9.);
            p.0.cubic_to(4.55, -0.2, 7.05, 5.25, 9., 9.);
            p.0.cubic_to(10.95, 12.75, 13.45, 18.2, 16.4, 9.);
        }
        Precise => {
            width = 2.;
            p.line(&[(2.75, 15.25), (15.25, 2.75)])
        }
        Heart | HeartOutline => {
            let h = if g == Heart { f } else { p };
            h.0.move_to(9., 15.55);
            h.0.cubic_to(8.15, 15.15, 1.6, 10.55, 1.6, 6.55);
            h.0.cubic_to(1.6, 2.4, 6.6, 0.75, 9., 4.65);
            h.0.cubic_to(11.4, 0.75, 16.4, 2.4, 16.4, 6.55);
            h.0.cubic_to(16.4, 10.55, 9.85, 15.15, 9., 15.55);
            h.0.close();
        }
        Star | Diamond => {
            let (r, x) = if g == Star { (8.55, 1.4) } else { (7.7, 4.1) };
            for (i, (a, b)) in [(0., -1.), (1., 0.), (0., 1.), (-1., 0.)]
                .into_iter()
                .enumerate()
            {
                let (u, v) = (9. + a * r, 9. + b * r);
                if i == 0 {
                    f.0.move_to(u, v);
                }
                f.0.cubic_to(
                    9. + a * x,
                    9. + b * x,
                    9. - b * x,
                    9. + a * x,
                    9. - b * r,
                    9. + a * r,
                );
            }
            f.0.close();
        }
        Done => {
            width = 2.25;
            p.line(&[(2.4, 9.5), (6.85, 13.7), (15.6, 4.3)])
        }

        // Editing tools. The pencil has a recessed ferrule and a fine tip;
        // the scissors leave a clear gap at both finger holes.
        Pencil => {
            p.0.move_to(2., 16.);
            p.0.line_to(2.85, 11.95);
            p.0.line_to(12.4, 2.4);
            p.0.cubic_to(13.35, 1.45, 14.05, 1.35, 15.35, 2.65);
            p.0.cubic_to(16.65, 3.95, 16.55, 4.65, 15.6, 5.6);
            p.0.line_to(6.05, 15.15);
            p.0.close();
            p.line(&[(10.65, 4.15), (13.85, 7.35)]);
        }
        Scissors => {
            for d in [1., -1.] {
                p.circle(4.15, 9. - 4.85 * d, 2.3);
                p.line(&[(6., 9. - 3.4 * d), (16., 9. + 4.8 * d)]);
            }
        }
        Search => {
            width = 1.85;
            p.circle(7.7, 7.7, 5.7);
            p.line(&[(12., 12.), (16., 16.)])
        }
        Copy => {
            p.rect(6.1, 6.1, 9.95, 9.95, 2.6);
            p.0.move_to(2., 11.05);
            p.0.line_to(2., 4.6);
            p.0.quad_to(2., 2., 4.6, 2.);
            p.0.line_to(11.05, 2.);
        }
        Remove => {
            p.line(&[(2., 4.05), (16., 4.05)]);
            p.line(&[(7., 1.65), (11., 1.65)]);
            p.0.move_to(3.55, 4.2);
            p.0.line_to(4.15, 13.6);
            p.0.quad_to(4.3, 16., 6.6, 16.);
            p.0.line_to(11.4, 16.);
            p.0.quad_to(13.7, 16., 13.85, 13.6);
            p.0.line_to(14.45, 4.2);
            for x in [7.4, 10.6] {
                p.line(&[(x, 7.5), (x, 12.3)])
            }
        }
        Filter => {
            p.polygon(
                &[
                    (1.55, 2.95),
                    (16.45, 2.95),
                    (10.65, 9.7),
                    (10.65, 14.1),
                    (7.35, 15.6),
                    (7.35, 9.7),
                ],
                0.82,
            );
        }
        Undo | Redo => {
            width = 1.85;
            let x = |v: f32| if g == Undo { v } else { 18. - v };
            p.line(&[(x(6.05), 2.6), (x(2.15), 6.5), (x(6.05), 10.4)]);
            p.0.move_to(x(2.15), 6.5);
            p.0.line_to(x(11.5), 6.5);
            p.0.cubic_to(x(17.4), 6.5, x(17.4), 15., x(11.5), 15.);
            p.0.line_to(x(7.4), 15.);
        }
        Reset => {
            width = 1.85;
            p.line(&[(2., 2.55), (2., 6.9), (6.35, 6.9)]);
            p.0.move_to(2.4, 6.7);
            p.0.cubic_to(5.15, -0.9, 15.85, 1.3, 15.85, 9.);
            p.0.cubic_to(15.85, 16.9, 5.3, 18.8, 2.65, 11.7);
        }
        Save => {
            p.polygon(
                &[(2., 2.), (12.3, 2.), (16., 5.7), (16., 16.), (2., 16.)],
                1.6,
            );
            p.line(&[(5.5, 2.), (5.5, 6.6), (10.65, 6.6), (10.65, 2.)]);
            p.line(&[(5.5, 15.75), (5.5, 10.4), (12.5, 10.4), (12.5, 15.75)]);
        }
        Folder => {
            p.polygon(
                &[
                    (1.5, 3.),
                    (7.5, 3.),
                    (9.8, 5.2),
                    (16.5, 5.2),
                    (16.5, 15.),
                    (1.5, 15.),
                ],
                1.9,
            );
        }
        Download => {
            width = 1.85;
            p.line(&[(9., 1.8), (9., 10.9)]);
            p.line(&[(5.25, 7.45), (9., 11.2), (12.75, 7.45)]);
            p.0.move_to(2.25, 11.8);
            p.0.line_to(2.25, 13.65);
            p.0.quad_to(2.25, 15.75, 4.35, 15.75);
            p.0.line_to(13.65, 15.75);
            p.0.quad_to(15.75, 15.75, 15.75, 13.65);
            p.0.line_to(15.75, 11.8);
        }
        Grid | GridFilled => {
            let pen = if g == Grid { p } else { f };
            for x in [2., 10.7] {
                for y in [2., 10.7] {
                    pen.rect(x, y, 5.3, 5.3, 1.4)
                }
            }
        }
        Sidebar | SidebarRight => {
            p.rect(1.7, 2.65, 14.6, 12.7, 2.5);
            let x = if g == Sidebar { 6.5 } else { 11.5 };
            p.line(&[(x, 2.9), (x, 15.1)]);
        }
        Keyboard => {
            width = 1.45;
            p.rect(1.35, 3.25, 15.3, 11.5, 2.35);
            for y in [6.45, 9.15] {
                for x in [4.5, 7.5, 10.5, 13.5] {
                    f.circle(x, y, 0.87);
                }
            }
            p.line(&[(6., 11.85), (12., 11.85)]);
        }
        More => {
            for x in [3.25, 9., 14.75] {
                f.circle(x, 9., 1.46);
            }
        }
        MenuBars => {
            width = 1.9;
            for y in [4., 9., 14.] {
                p.line(&[(2.55, y), (15.45, y)])
            }
        }
        Left | Right | Up | Down => {
            width = 2.;
            let coords = |x, y| match g {
                Left => (x, y),
                Right => (18. - x, y),
                Up => (y, x),
                _ => (y, 18. - x),
            };
            p.line(&[coords(11.25, 4.), coords(6.25, 9.), coords(11.25, 14.)]);
        }
        Open => {
            width = 1.85;
            p.line(&[(3.35, 14.65), (14.65, 3.35)]);
            p.line(&[(5.9, 3.35), (14.65, 3.35), (14.65, 12.1)]);
        }
        Close => {
            width = 2.;
            p.line(&[(3.8, 3.8), (14.2, 14.2)]);
            p.line(&[(3.8, 14.2), (14.2, 3.8)]);
        }
        Plus | Minus => {
            width = 2.;
            p.line(&[(2.65, 9.), (15.35, 9.)]);
            if g == Plus {
                p.line(&[(9., 2.65), (9., 15.35)])
            }
        }
        Hash => {
            width = 1.85;
            for x in [6.9, 12.9] {
                p.line(&[(x, 2.2), (x - 1.8, 15.8)])
            }
            for y in [6., 12.] {
                p.line(&[(2., y), (16., y)])
            }
        }
        ArrowLeft | ArrowRight | ArrowUp => {
            width = 1.9;
            let xy = |x, y| match g {
                ArrowLeft => (x, y),
                ArrowRight => (18. - x, y),
                _ => (y, x),
            };
            p.line(&[xy(2., 9.), xy(16., 9.)]);
            p.line(&[xy(7.5, 3.5), xy(2., 9.), xy(7.5, 14.5)]);
        }
        Swatches => {
            p.0.move_to(16.2, 8.35);
            p.0.cubic_to(16.2, 0.1, 2.1, -0.65, 1.8, 8.65);
            p.0.cubic_to(1.57, 15.85, 10.45, 17.45, 11.1, 14.95);
            p.0.cubic_to(11.45, 13.55, 9.85, 12.4, 11.05, 11.55);
            p.0.cubic_to(12.1, 10.85, 16.2, 12.15, 16.2, 8.35);
            for (x, y) in [(5.05, 9.1), (6.75, 5.75), (10.45, 5.2), (13.1, 7.85)] {
                f.circle(x, y, 1.05);
            }
        }
        Clock => {
            p.circle(9., 9., 7.1);
            p.line(&[(9., 4.75), (9., 9.), (12.1, 10.85)]);
        }
        Book => {
            width = 1.5;
            for d in [1., -1.] {
                let x = |v: f32| 9. + d * v;
                p.0.move_to(9., 4.25);
                p.0.quad_to(x(2.6), 2.1, x(7.5), 3.25);
                p.0.line_to(x(7.5), 14.05);
                p.0.quad_to(x(2.6), 12.9, 9., 15.05);
            }
            p.line(&[(9., 4.25), (9., 15.05)]);
        }
        Brackets => {
            width = 1.9;
            p.line(&[(5.5, 4.7), (1.5, 9.), (5.5, 13.3)]);
            p.line(&[(12.5, 4.7), (16.5, 9.), (12.5, 13.3)]);
        }
        Sun => {
            f.circle(9., 9., 3.9);
            for i in 0..8 {
                let (x, y) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                p.line(&[(9. + 6.2 * x, 9. + 6.2 * y), (9. + 7.65 * x, 9. + 7.65 * y)]);
            }
        }
        Moon => {
            f.0.move_to(7.8, 1.45);
            f.0.cubic_to(-0.3, 2.75, -1., 13.8, 6.6, 16.2);
            f.0.cubic_to(11.5, 17.75, 16.25, 14.2, 16.55, 10.15);
            f.0.cubic_to(10.95, 13.05, 4.95, 7.05, 7.8, 1.45);
            f.0.close();
            f.polygon(
                &[
                    (12.45, 1.8),
                    (13.35, 4.05),
                    (15.6, 4.95),
                    (13.35, 5.85),
                    (12.45, 8.1),
                    (11.55, 5.85),
                    (9.3, 4.95),
                    (11.55, 4.05),
                ],
                0.52,
            );
        }
        Sunrise | Sunset => {
            p.line(&[(1.45, 15.25), (16.55, 15.25)]);
            f.0.move_to(3.6, 12.3);
            f.0.cubic_to(3.6, 5.1, 14.4, 5.1, 14.4, 12.3);
            f.0.close();
            let y = |v: f32| if g == Sunrise { v } else { 7.3 - v };
            p.line(&[(6.85, y(3.8)), (9., y(1.65)), (11.15, y(3.8))]);
            p.line(&[(9., y(1.65)), (9., y(5.25))]);
        }
        Hills => {
            f.circle(12.85, 4.75, 2.05);
            f.polygon(
                &[
                    (0.65, 14.65),
                    (6.15, 4.5),
                    (10.5, 11.55),
                    (13.05, 8.2),
                    (17.65, 14.65),
                ],
                1.2,
            );
        }
        Favorite => {
            let mut pts = [(0., 0.); 10];
            for (i, pt) in pts.iter_mut().enumerate() {
                let (x, y) = (i as f32 * std::f32::consts::PI / 5.).sin_cos();
                let radius = if i % 2 == 0 { 9.05 } else { 4.75 };
                *pt = (9. + x * radius, 9.6 - y * radius);
            }
            f.polygon(&pts, 1.18);
        }
        Settings => {
            width = 1.55;
            let mut pts = [(0., 0.); 32];
            for (i, pt) in pts.iter_mut().enumerate() {
                let angle = std::f32::consts::FRAC_PI_4 * (i / 4) as f32
                    + [-0.14, 0.14, 0.235, 0.55][i % 4];
                let (x, y) = angle.sin_cos();
                let r = if i % 4 < 2 { 7.65 } else { 6.05 };
                *pt = (9. + x * r, 9. + y * r);
            }
            p.polygon(&pts, 0.48);
            p.circle(9., 9., 2.55);
        }
        Gamepad => {
            width = 1.5;
            p.0.move_to(6.6, 12.6);
            p.0.cubic_to(3.2, 16.4, 0.4, 15.8, 1.5, 10.7);
            p.0.line_to(2.2, 7.);
            p.0.quad_to(3., 3., 5.9, 3.55);
            p.0.quad_to(9., 4.15, 12.1, 3.55);
            p.0.quad_to(15., 3., 15.8, 7.);
            p.0.line_to(16.5, 10.7);
            p.0.cubic_to(17.6, 15.8, 14.8, 16.4, 11.4, 12.6);
            p.0.close();
            p.line(&[(4.25, 8.15), (7.7, 8.15)]);
            p.line(&[(5.975, 6.45), (5.975, 9.85)]);
            f.circle(11., 9.1, 1.);
            f.circle(13.3, 7., 1.);
        }
        Camera => {
            p.polygon(
                &[
                    (1.5, 5.35),
                    (5.1, 5.35),
                    (6.65, 2.75),
                    (11.35, 2.75),
                    (12.9, 5.35),
                    (16.5, 5.35),
                    (16.5, 15.25),
                    (1.5, 15.25),
                ],
                1.3,
            );
            p.circle(9., 9.9, 2.95);
        }
        Cinema => {
            width = 1.9;
            for d in [1., -1.] {
                for e in [1., -1.] {
                    p.line(&[
                        (9. + d * 3.1, 9. + e * 5.65),
                        (9. + d * 7., 9. + e * 5.65),
                        (9. + d * 7., 9. + e * 2.15),
                    ]);
                }
            }
        }
        TrimStart | TrimEnd => {
            width = 1.95;
            let x = |v: f32| if g == TrimStart { v } else { 18. - v };
            p.line(&[(x(6.45), 2.), (x(2.5), 2.), (x(2.5), 16.), (x(6.45), 16.)]);
            p.line(&[(x(6.5), 9.), (x(15.75), 9.)]);
            p.line(&[(x(12.35), 5.65), (x(15.75), 9.), (x(12.35), 12.35)]);
        }
        Question => {
            width = 1.55;
            p.circle(9., 9., 7.3);
            p.0.move_to(6.85, 6.7);
            p.0.cubic_to(7.1, 4.5, 11.2, 4.45, 11.2, 6.85);
            p.0.cubic_to(11.2, 8.45, 9., 8.55, 9., 10.1);
            f.circle(9., 12.8, 1.);
        }
        Warning => {
            width = 1.55;
            p.polygon(&[(0.45, 15.5), (9., 0.65), (17.55, 15.5)], 2.5);
            p.line(&[(9., 6.4), (9., 9.6)]);
            f.circle(9., 12.45, 1.);
        }
        Notice => {
            width = 1.55;
            p.polygon(
                &[
                    (1.75, 2.5),
                    (16.25, 2.5),
                    (16.25, 13.05),
                    (8.45, 13.05),
                    (4.15, 16.25),
                    (4.15, 13.05),
                    (1.75, 13.05),
                ],
                1.6,
            );
            p.line(&[(5.4, 6.4), (12.6, 6.4)]);
            p.line(&[(5.4, 9.3), (9.5, 9.3)]);
        }
        Sort => {
            width = 1.9;
            for (y, r) in [(4., 16.), (9., 12.), (14., 8.)] {
                p.line(&[(2., y), (r, y)]);
            }
        }
        Minimize => {
            width = 1.85;
            p.line(&[(3., 9.), (15., 9.)])
        }
        Maximize => p.rect(2.5, 2.5, 13., 13., 2.35),
        Restore => {
            p.rect(2., 5.8, 10.2, 10.2, 2.);
            p.0.move_to(5.8, 2.);
            p.0.line_to(13.8, 2.);
            p.0.quad_to(16., 2., 16., 4.2);
            p.0.line_to(16., 12.2);
        }
        Cat | Vial | Cabin | Fireflies | City | CityLights | Cloud | Rain | Ghost | GhostSleep
        | Pine | Balloon | Custom(_) => return None,
    }
    Some(width)
}
