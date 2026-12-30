//! Small optical masters for the application chrome. The live area is
//! normally 14 × 14, with a pixel on each side for travel. Coordinates
//! are in whole cells, including the stepped diagonals and clipped corners.
use super::mask;
use crate::Glyph::{self, *};

#[derive(Default)]
struct Tile([u16; 16]);

impl Tile {
    fn bar(&mut self, x: usize, y: usize, w: usize, h: usize) {
        let span = (u16::MAX >> (16 - w)) << (16 - x - w);
        for row in &mut self.0[y..y + h] {
            *row |= span;
        }
    }

    // One-cell chamfer on larger panels. A two-cell stroke leaves a
    // readable counter even on a six-cell tile.
    fn rim(&mut self, x: usize, y: usize, w: usize, h: usize) {
        self.bar(x + 1, y, w - 2, 2);
        self.bar(x + 1, y + h - 2, w - 2, 2);
        self.bar(x, y + 1, 2, h - 2);
        self.bar(x + w - 2, y + 1, 2, h - 2);
    }

    fn mirror(&mut self) {
        self.0 = self.0.map(u16::reverse_bits);
    }
    fn turn(&mut self) {
        let original = self.0;
        for (y, r) in self.0.iter_mut().enumerate() {
            *r = 0;
            for (x, bits) in original.iter().enumerate() {
                *r |= ((bits >> (15 - y)) & 1) << x;
            }
        }
    }
}

const LENS: [u16; 16] = mask([
    b"................",
    b"....#####.......",
    b"...#######......",
    b"..###...###.....",
    b".###.....###....",
    b".##.......##....",
    b".##.......##....",
    b".##.......##....",
    b".###.....###....",
    b"..###...###.....",
    b"...#########....",
    b"....#####.###...",
    b"...........###..",
    b"............###.",
    b".............##.",
    b"................",
]);
const STAR: [u16; 16] = mask([
    b"................",
    b".......##.......",
    b".......##.......",
    b"......####......",
    b"......####......",
    b"..############..",
    b".##############.",
    b"..############..",
    b"...##########...",
    b"....########....",
    b"....########....",
    b"...##########...",
    b"...###....###...",
    b"...##......##...",
    b"...#........#...",
    b"................",
]);
const PAD: [u16; 16] = mask([
    b"................",
    b"................",
    b"................",
    b"...###....###...",
    b"..############..",
    b".##########..##.",
    b".###.######..##.",
    b".##...##..#####.",
    b".###.###..#####.",
    b"################",
    b"######....######",
    b"####........####",
    b".##..........##.",
    b"................",
    b"................",
    b"................",
]);
const FOLDER: [u16; 16] = mask([
    b"................",
    b"................",
    b"..#####.........",
    b".#######........",
    b".##...########..",
    b".##....########.",
    b".##..........##.",
    b".##..........##.",
    b".##..........##.",
    b".##..........##.",
    b".##..........##.",
    b".##..........##.",
    b".##############.",
    b"..############..",
    b"................",
    b"................",
]);
// Two equal diagonal cuts separate the ferrule and sharpened tip.
const PENCIL: [u16; 16] = mask([
    b"................",
    b"...........##...",
    b"..........####..",
    b"..........#####.",
    b"........#..####.",
    b".......###..##..",
    b"......#####.....",
    b".....#######....",
    b"....#######.....",
    b"...#######......",
    b"...######.......",
    b".#..####........",
    b".##..##.........",
    b".###............",
    b".####...........",
    b"................",
]);
const CHECK: [u16; 16] = mask([
    b"................",
    b"................",
    b"................",
    b".............#..",
    b"............###.",
    b"...........###..",
    b"..........###...",
    b"..#......###....",
    b".###....###.....",
    b"..###..###......",
    b"...######.......",
    b"....####........",
    b".....##.........",
    b"................",
    b"................",
    b"................",
]);
const DIAL: [u16; 16] = mask([
    b"................",
    b".....######.....",
    b"...##########...",
    b"..###......###..",
    b"..##........##..",
    b".##..........##.",
    b".##..........##.",
    b".##..........##.",
    b".##..........##.",
    b".##..........##.",
    b".##..........##.",
    b"..##........##..",
    b"..###......###..",
    b"...##########...",
    b".....######.....",
    b"................",
]);

pub(super) fn draw(g: Glyph, step: usize) -> Option<[u16; 16]> {
    let mut tile = Tile::default();
    let t = if step >= Glyph::MOTION_STEPS { 0 } else { step };
    let hop = usize::from(matches!(t, 2..=5 | 9));
    let beat = matches!(t, 3..=6);
    let sweep = match t {
        1..=2 => 0,
        4..=7 => 2,
        _ => 1,
    };
    match g {
        Left | Right | Up | Down | ArrowLeft | ArrowRight | ArrowUp => {
            let long = matches!(g, ArrowLeft | ArrowRight | ArrowUp);
            let x = if long { 6 } else { 4 } + sweep;
            // Build all directions from the same right-facing master.
            for i in 0..6 {
                let w = if i == 0 { 2 } else { 3 };
                tile.bar(x + i, 2 + i, w, 1);
                tile.bar(x + i, 13 - i, w, 1);
            }
            if long {
                tile.bar(sweep, 7, 14, 2);
            }
            if matches!(g, Left | Up | ArrowLeft | ArrowUp) {
                tile.mirror();
            }
            if matches!(g, Up | Down | ArrowUp) {
                tile.turn();
            }
        }
        Open => {
            tile.bar(5 + sweep, 3 - sweep, 8, 2);
            tile.bar(11 + sweep, 3 - sweep, 2, 8);
            for i in 0..10 {
                tile.bar(1 + i + sweep, 12 - i - sweep, 3, 1);
            }
        }
        Close => {
            let a = 2 + hop;
            for i in a..16 - a {
                let x = (i - 1).max(a);
                let w = if i == a || i == 15 - a { 2 } else { 3 };
                tile.bar(x, i, w, 1);
                tile.bar(16 - x - w, i, w, 1);
            }
        }
        Plus | Minus => {
            tile.bar(2 - hop, 7, 12 + 2 * hop, 2);
            if g == Plus {
                tile.bar(7, 2 - hop, 2, 12 + 2 * hop);
            }
        }
        Hash => {
            for i in [4, 10] {
                tile.bar(1, i, 14, 2);
                tile.bar(i, 1 - hop, 2, 14 + 2 * hop);
            }
        }
        TrimStart | TrimEnd => {
            tile.bar(1, 1, 2, 14);
            tile.bar(2, 1, 4, 2);
            tile.bar(2, 13, 4, 2);
            tile.bar(6 - hop, 5, 2, 6);
            tile.bar(8 - hop, 7, 7, 2);
            if g == TrimEnd {
                tile.mirror();
            }
        }
        Cinema => {
            for x in [1 - hop, 9 + hop] {
                for y in [2 - hop, 12 + hop] {
                    tile.bar(x, y, 6, 2);
                }
            }
            for x in [1 - hop, 13 + hop] {
                for y in [2 - hop, 9 + hop] {
                    tile.bar(x, y, 2, 5);
                }
            }
        }
        Sort => {
            for i in 0..3 {
                let k = usize::from((2 + i * 2..=4 + i * 2).contains(&t));
                tile.bar(1 + k, 3 + i * 4, 14 - 4 * i, 2);
            }
        }
        Minimize => tile.bar(2, 12 + hop, 12, 2),
        Maximize => tile.rim(2 - hop, 2 - hop, 12 + 2 * hop, 12 + 2 * hop),
        Restore => {
            tile.rim(4 + hop, 1 - hop, 11, 11);
            tile.0[3..].fill(0);
            tile.bar(13 + hop, 3, 2, 8);
            tile.rim(1 - hop, 4 + hop, 11, 11);
        }
        PreviousFrame | NextFrame | PreviousCut | NextCut => {
            let step = matches!(g, PreviousFrame | NextFrame);
            if step {
                tile.bar(2, 2, 2, 12);
            }
            for i in 0..6 {
                let w = if i == 0 { 2 } else { 3 };
                for y in [2 + i, 13 - i] {
                    if !step {
                        tile.bar(sweep + i, y, w, 1);
                    }
                    tile.bar((if step { 5 } else { 6 }) + sweep + i, y, w, 1);
                }
            }
            if matches!(g, PreviousFrame | PreviousCut) {
                tile.mirror();
            }
        }
        FirstFrame | LastFrame => {
            tile.bar(9, 2, 2, 12);
            tile.bar(13, 2, 2, 12);
            for i in 0..6 {
                tile.bar(sweep, i + 2, i + 1, 1);
                tile.bar(sweep, 13 - i, i + 1, 1);
            }
            if g == FirstFrame {
                tile.mirror();
            }
        }
        Restart => {
            tile.0 = mask([
                b".......##.......",
                b"......##........",
                b".....#######....",
                b".....#########..",
                b"......##...###..",
                b".......##...###.",
                b".##..........##.",
                b".##..........##.",
                b".##..........##.",
                b".##..........##.",
                b".##..........##.",
                b"..##........##..",
                b"..###......###..",
                b"...##########...",
                b".....######.....",
                b"................",
            ]);
            for (i, w) in [2, 4, 5, 4, 2].into_iter().enumerate() {
                tile.bar(6 + hop, 7 + i, w, 1);
            }
        }
        MenuBars | More => {
            for i in 0..3 {
                let dy = usize::from((2 + i * 2..=4 + i * 2).contains(&t));
                if g == More {
                    tile.bar(2 + i * 5, 7 - dy * 2, 2, 2);
                } else {
                    tile.bar(1 + dy * 2, 2 + i * 5, 14 - dy * 2, 2);
                }
            }
        }
        Grid | GridFilled => {
            for (i, (x, y)) in [(1, 1), (9, 1), (9, 9), (1, 9)].into_iter().enumerate() {
                let up = usize::from((2 + i * 2..=4 + i * 2).contains(&t));
                if g == Grid {
                    tile.rim(x, y - up, 6, 6);
                } else {
                    tile.bar(x + 1, y - up, 4, 6);
                    tile.bar(x, y + 1 - up, 6, 4);
                }
            }
        }
        Sidebar | SidebarRight => {
            tile.rim(0, 2, 16, 12);
            tile.bar(5 + hop * 2, 3, 2, 10);
            if g == SidebarRight {
                tile.mirror();
            }
        }
        Keyboard => {
            tile.rim(0, 2, 16, 12);
            for i in 0..3 {
                let down = usize::from((2 + i * 2..=3 + i * 2).contains(&t));
                tile.bar(3 + 4 * i, 5 + down, 2, 2);
            }
            tile.bar(4, 9 - usize::from(matches!(t, 9..=10)), 8, 2);
        }
        Copy => {
            // Peel apart, then let the top sheet settle a beat later.
            let back = usize::from(matches!(t, 2..=7));
            let front = usize::from(matches!(t, 4..=9));
            tile.rim(5 + back, 1 - back, 10, 10);
            for r in &mut tile.0[4 + front..] {
                *r &= 0xffff >> (12 - front);
            }
            tile.rim(1 - front, 5 + front, 10, 10);
        }
        Remove => {
            tile.bar(5, 1 - hop, 6, 2);
            tile.bar(1, 3 - hop, 14, 2);
            tile.bar(3, 5, 2, 9);
            tile.bar(11, 5, 2, 9);
            tile.bar(4, 13, 8, 2);
            for x in [6, 9] {
                tile.bar(x, 7, 1, 4);
            }
        }
        Filter => {
            let press = usize::from(matches!(t, 6..=8));
            let release = usize::from(matches!(t, 10..=12));
            tile.bar(1, 2 + press, 14, 2);
            for i in 0..6 {
                tile.bar(1 + i, 4 + i + press, 3, 1);
                tile.bar(12 - i, 4 + i + press, 3, 1);
            }
            tile.bar(7, 10, 2, 4 + press - release);
            // Catch a grain in the funnel and drop it out of the stem.
            match t {
                1..=5 => tile.bar(7, t, 2, 2),
                10..=12 => tile.bar(7, 14 + (t - 10) / 2, 2, 1),
                _ => {}
            }
        }
        Search => {
            tile.0 = LENS;
            match t {
                2..=5 => tile.bar(4, 5, 2, 3),
                1 | 6 | 8 | 13 => tile.bar(5, 6, 3, 1),
                9..=12 => tile.bar(7, 5, 2, 3),
                _ => {}
            }
        }
        Favorite => {
            tile.0 = STAR;
            if matches!(t, 1 | 7..=8) {
                tile.0.rotate_right(1);
            } else if hop > 0 {
                tile.0.rotate_left(1);
            }
            // A glint at the apex, followed by its smaller reflection.
            if (2..=6).contains(&t) {
                tile.bar(13, 1, 1, 1);
                if matches!(t, 3..=4) {
                    tile.bar(12, 1, 3, 1);
                    tile.bar(13, 0, 1, 3);
                }
            }
            if matches!(t, 6..=9) {
                tile.bar(2, 2, 1, 1);
            }
        }
        Gamepad => {
            tile.0 = PAD;
            // A quick two-button combo with a tiny kick on each press.
            if matches!(t, 2..=4 | 7..=9) {
                let (x, y) = if t < 5 { (8, 7) } else { (11, 5) };
                tile.bar(x, y, 2, 2);
                if matches!(t, 2..=3 | 7..=8) {
                    tile.0.rotate_right(1);
                }
            }
        }
        Pencil => {
            tile.0 = PENCIL;
            if matches!(t, 1..=2 | 7..=11) {
                tile.0.rotate_left(1);
            }
            if matches!(t, 1..=3) {
                tile.0 = tile.0.map(|row| row << 1);
            } else if matches!(t, 5..=8) {
                tile.0 = tile.0.map(|row| row >> 1);
            }
            // Touch down, then let the ink follow through as the nib lifts.
            if (4..=13).contains(&t) {
                let start = 1 + t.saturating_sub(8) * 2;
                let end = (t * 2 - 4).min(12);
                tile.bar(start, 15, end - start, 1);
            }
        }
        Done => {
            tile.0 = CHECK;
            if hop > 0 {
                tile.0.rotate_left(1);
            }
        }
        Clock => {
            // Eight detents around a fixed hub. Ease out on the last tick.
            let tick = match t {
                2..=6 => t - 1,
                7..=8 => 6,
                9..=10 => 7,
                _ => 0,
            };
            if tick % 2 == 0 {
                tile.bar(8, 7, 4, 2);
            } else {
                tile.bar(8, 8, 2, 2);
                tile.bar(9, 9, 2, 2);
            }
            for _ in 0..tick / 2 {
                tile.turn();
            }
            tile.bar(7, 4, 2, 5);
            for (row, rim) in tile.0.iter_mut().zip(DIAL) {
                *row |= rim;
            }
        }
        Folder => {
            tile.0 = FOLDER;
            if beat {
                tile.bar(1, 7, 14, 2);
            }
        }
        Save => {
            tile.rim(1, 1, 14, 14);
            tile.bar(5, 2, 2, 4 - hop);
            tile.bar(6, 5 - hop, 5, 2);
            tile.bar(9, 2, 2, 4 - hop);
            tile.bar(4, 9, 8, 2);
            tile.bar(4, 10, 2, 4);
            tile.bar(10, 10, 2, 4);
            tile.0[1] &= 0xfff0;
            tile.0[2] &= 0xfff8;
        }
        Download => {
            tile.bar(7, sweep, 2, 9);
            for i in 0..4 {
                tile.bar(3 + i, 5 + i + sweep, 3, 1);
                tile.bar(10 - i, 5 + i + sweep, 3, 1);
            }
            tile.bar(1, 11, 2, 3);
            tile.bar(13, 11, 2, 3);
            tile.bar(2, 13, 12, 2);
        }
        Camera => {
            tile.rim(0, 3, 16, 12);
            tile.bar(5, 1, 6, 2);
            tile.bar(4, 2, 8, 1);
            tile.bar(6, 6, 4, 1);
            tile.bar(5, 7, 6, 4);
            tile.bar(6, 11, 4, 1);
            if !matches!(t, 3..=4) {
                for row in &mut tile.0[8..10] {
                    *row &= !0x180;
                }
            } else {
                tile.0.rotate_right(1);
            }
            if matches!(t, 3..=6) {
                tile.bar(13, 1, 1, 1);
                if matches!(t, 3..=4) {
                    tile.bar(12, 1, 3, 1);
                    tile.bar(13, 0, 1, 3);
                }
            }
        }
        Brackets => {
            for _ in 0..2 {
                tile.bar(1 - hop, 2, 2, 12);
                tile.bar(2 - hop, 2, 4, 2);
                tile.bar(2 - hop, 12, 4, 2);
                tile.mirror();
            }
        }
        Book => {
            tile.rim(0, 2, 9, 12);
            tile.rim(7, 2, 9, 12);
            tile.bar(7, 13, 2, 2);
            if beat {
                tile.bar(10, 4, 2, 8);
            }
        }
        Notice => {
            tile.rim(1, 1, 14, 12);
            tile.bar(4, 12, 2, 3);
            tile.bar(6, 12, 2, 2);
            tile.bar(5, 5, if beat { 3 } else { 6 }, 2);
            tile.bar(5, 8, 4, 1);
        }
        Question => {
            tile.bar(5, 1 - hop, 6, 2);
            tile.bar(4, 2 - hop, 8, 1);
            tile.bar(3, 3 - hop, 2, 3);
            tile.bar(5, 3 - hop, 1, 1);
            tile.bar(10, 3 - hop, 1, 1);
            tile.bar(11, 3 - hop, 2, 4);
            tile.bar(10, 6 - hop, 2, 2);
            tile.bar(8, 7 - hop, 3, 2);
            tile.bar(7, 8 - hop, 2, 3);
            tile.bar(7, 13 - usize::from(matches!(t, 4..=6)), 2, 2);
        }
        Warning => {
            tile.bar(7, 1, 2, 1);
            for i in 0..6 {
                tile.bar(6 - i, 2 + 2 * i, 2, 2);
                tile.bar(8 + i, 2 + 2 * i, 2, 2);
            }
            tile.bar(1, 13, 14, 2);
            tile.bar(7, 6 - hop, 2, 3);
            tile.bar(7, 10, 2, 2);
        }
        Solo => {
            tile.bar(4, 2 - hop, 8, 2);
            tile.bar(3, 3 - hop, 2, 5);
            tile.bar(4, 7 - hop, 8, 2);
            tile.bar(11, 8 - hop, 2, 5);
            tile.bar(4, 12 - hop, 8, 2);
        }
        Sine | Balanced | Fluid | Triangle => {
            // Keep the sine stroke optically even across the crests and steep slopes.
            let heights = match g {
                Sine => [7, 5, 3, 3, 3, 3, 4, 6, 8, 10, 12, 13, 13, 12, 9, 7],
                Balanced => [8, 7, 6, 5, 5, 5, 6, 7, 8, 9, 10, 10, 10, 9, 8, 7],
                Fluid => [12, 12, 12, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 3, 3, 3],
                _ => [12, 11, 10, 9, 8, 7, 6, 5, 5, 6, 7, 8, 9, 10, 11, 12],
            };
            for (x, y) in heights.into_iter().enumerate() {
                let lift = usize::from((2 + x / 2..=5 + x / 2).contains(&t));
                let h = if g == Sine {
                    [4, 4, 3, 2, 2, 3, 4, 4][x % 8]
                } else {
                    3
                };
                tile.bar(x, y - 1 - lift, 1, h);
            }
        }
        Square => {
            tile.bar(0, 4 - hop, 2, 9 + hop);
            tile.bar(1, 4 - hop, 7, 2);
            tile.bar(7, 4 - hop, 2, 8 + hop * 2);
            tile.bar(8, 10 + hop, 7, 2);
            tile.bar(14, 3, 2, 9 + hop);
        }
        Sun => {
            tile.rim(5, 5, 6, 6);
            for _ in 0..4 {
                tile.bar(7, hop, 2, 3);
                tile.bar(2 + hop, 2 + hop, 2, 2);
                tile.turn();
            }
        }
        Bolt => {
            for i in 0..7 {
                let width = (2 + i).min(5);
                tile.bar(9 - i, 1 + i, width, 1);
                tile.bar(7 + i - width, 14 - i, width, 1);
            }
            tile.bar(2, 7, 12, 2);
            if beat {
                tile.bar(1, 3, 2, 2);
                tile.bar(13, 11, 2, 2);
            }
        }
        Moon => {
            // A small cutout under the leading horn leaves room for a glint.
            tile.0 = mask([
                b"................",
                b".....###........",
                b"...####.........",
                b"..####..........",
                b"..####..........",
                b".####...........",
                b".#####..........",
                b".#####..........",
                b".######.........",
                b".########....##.",
                b"..############..",
                b"..###########...",
                b"...#########....",
                b".....#####......",
                b"................",
                b"................",
            ]);
            tile.bar(11, 3 - hop, 1, 3 + hop * 2);
            tile.bar(10 - hop, 4, 3 + hop * 2, 1);
        }
        Swatches => {
            tile.0 = mask([
                b"................",
                b".....######.....",
                b"...##########...",
                b"..###......###..",
                b"..##...##...##..",
                b".##....##....##.",
                b".##.##....##.##.",
                b".##.##....##.##.",
                b".##..........##.",
                b".##.....######..",
                b".###....#####...",
                b"..###....##.....",
                b"...###...##.....",
                b"....#######.....",
                b"......####......",
                b"................",
            ]);
            if beat {
                tile.bar(4, 9, 2, 2);
            }
        }
        Pine => {
            for i in 0..3 {
                for j in 0..4 {
                    let x = 7 - i - j;
                    tile.bar(x, 1 + 4 * i + j - hop, 16 - 2 * x, 1);
                }
            }
            tile.bar(7, 11, 2, 4);
        }
        Balloon => {
            tile.0 = mask([
                b"................",
                b".....######.....",
                b"...####..####...",
                b"..###.#..#.###..",
                b"..##.##..##.##..",
                b"..##.##..##.##..",
                b"..##.##..##.##..",
                b"...##.#..#.##...",
                b"....###..###....",
                b".....######.....",
                b"......####......",
                b"................",
                b"......####......",
                b"......####......",
                b"................",
                b"................",
            ]);
            if hop > 0 {
                tile.0.rotate_left(1);
            }
        }
        _ => return None,
    }
    Some(tile.0)
}
