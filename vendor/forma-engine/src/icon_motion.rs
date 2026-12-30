//! Single-shot pixel gestures. Keep the original pitch and origin throughout,
//! with three spare cells for follow-through outside the alignment box.
use crate::Glyph::{self, *};

#[derive(Default)]
struct Frame([u16; 16]);

impl Frame {
    const INSET: i32 = Glyph::FRAME_INSET;
    fn dot(&mut self, x: i32, y: i32) {
        debug_assert!((-3..=12).contains(&x) && (-3..=12).contains(&y));
        self.0[(y + Self::INSET) as usize] |= 1 << (15 - Self::INSET - x);
    }

    fn glint(&mut self, x: i32, y: i32, t: i32) {
        if (0..=6).contains(&t) {
            self.dot(x, y);
            if (2..=4).contains(&t) {
                for (dx, dy) in [(-1, 0), (1, 0), (0, 1), (0, -1)] {
                    self.dot(x + dx, y + dy)
                }
            }
        }
    }

    fn pose(&mut self, rows: &[&str], top: i32) {
        for (y, row) in rows.iter().enumerate() {
            for (x, c) in row.bytes().enumerate() {
                if c == b'#' {
                    self.dot(x as i32, top + y as i32)
                }
            }
        }
    }
}

// Anticipation, quick travel, soft return. Delaying this curve by a few
// frames lets two parts of the same symbol move at different times.
fn flick(t: i32) -> i32 {
    match t {
        1..=2 => -1,
        4 | 8..=10 => 1,
        5..=7 => 2,
        _ => 0,
    }
}

fn lift(t: i32) -> i32 {
    match t {
        1 | 6..=7 => 1,
        2..=5 => 2,
        10..=11 => 1,
        _ => 0,
    }
}

fn heartbeat(t: i32) -> bool {
    matches!(t, 2..=4 | 8..=9)
}
fn look(t: i32) -> i32 {
    match t {
        2..=6 => 1,
        9..=10 => -1,
        _ => 0,
    }
}

impl Glyph {
    pub const MOTION_STEPS: usize = 18;
    pub const STEP_MS: usize = 40;
    pub const FRAME_INSET: i32 = 3;

    /// A frame in the same MSB-first format as grid(), padded to 16×16.
    /// Step zero and all steps from MOTION_STEPS onward are at rest.
    pub fn motion_frame(self, step: usize) -> [u16; 16] {
        let mut f = Frame::default();
        let grid = self.grid();
        let n = grid.len();
        if step == 0 || step >= Self::MOTION_STEPS || matches!(self, Custom(_)) {
            for (y, &row) in grid.iter().enumerate() {
                f.0[y + Self::FRAME_INSET as usize] =
                    (row & ((1 << n) - 1)) << (16 - Self::FRAME_INSET as usize - n);
            }
            return f.0;
        }
        let t = step as i32;
        // A few gestures swap to a complete second pose.
        match self {
            HeartOutline if (2..=10).contains(&t) => return Heart.motion_frame(step),
            GhostSleep if (4..=12).contains(&t) => {
                let mut awake = Frame(Ghost.motion_frame(0));
                awake.glint(9, 0, t - 6);
                return awake.0;
            }
            Scissors if matches!(t, 3..=5 | 9..=10) => {
                f.pose(
                    &[
                        ".##......",
                        "#..#.....",
                        ".########",
                        "#..#.....",
                        ".##......",
                    ],
                    2,
                );
                for y in [2, 6] {
                    f.dot(9 + if t < 6 { t - 3 } else { t - 9 }, y)
                }
                return f.0;
            }
            _ => {}
        }
        self.body(&mut f, t);
        self.details(&mut f, t);
        f.0
    }

    fn body(self, f: &mut Frame, t: i32) {
        let grid = self.grid();
        let n = grid.len();
        let kick = flick(t);
        let beat = heartbeat(t);
        let glance = look(t);
        for (row, &bits) in grid.iter().enumerate() {
            for col in 0..n {
                if bits & (1 << (n - 1 - col)) == 0 {
                    continue;
                }
                let (x, y) = (col as i32, row as i32);
                let mut dx = 0;
                let mut dy = 0;
                match self {
                    Previous | Next => {
                        let dir = if self == Next { 1 } else { -1 };
                        let bar = if dir == 1 { x >= 7 } else { x <= 2 };
                        dx = dir
                            * if bar {
                                kick.max(0).max(flick(t - 2))
                            } else {
                                kick
                            };
                    }
                    Play | Right | ArrowRight | Redo => dx = kick,
                    Left | ArrowLeft | Undo => dx = -kick,
                    Up | ArrowUp => dy = -kick,
                    Down => dy = kick,
                    Open => {
                        dx = kick;
                        dy = -kick
                    }
                    Pause => dy = -lift(t - if x > 4 { 4 } else { 0 }),
                    Stop => {
                        dy = match t {
                            1..=3 => -1,
                            5..=6 => 1,
                            9 => -1,
                            _ => 0,
                        }
                    }
                    Repeat => {
                        // Separate the two hooks before advancing them.
                        let top = y < 4 || (y == 4 && x != 9) || (y == 5 && x == 0);
                        let dir = if top { 1 } else { -1 };
                        dx = dir * kick.signum();
                        dy = -dir * kick.abs().min(1);
                    }
                    Sine | Triangle | Balanced | Fluid => {
                        dy = match t - x {
                            1..=4 => -1,
                            6..=7 => 1,
                            _ => 0,
                        };
                    }
                    Square => {
                        // Open up the high and low plateaus without breaking a corner.
                        let d = lift(t).min(1);
                        if y == 2 && x <= 4 {
                            dy = -d
                        }
                        if y == 6 && x >= 4 {
                            dy = d
                        }
                    }
                    Precise => {
                        dx = kick.signum();
                        dy = -dx
                    }
                    Speaker => {
                        if x > 4 {
                            dx = kick.max(0);
                        }
                    }
                    Muted => {
                        if x > 4 {
                            dy = kick.signum()
                        }
                    }
                    Solo => dy = -lift(t),
                    Feather => {
                        dx = match t {
                            2..=5 => 1,
                            8..=11 => -1,
                            _ => 0,
                        };
                        dy = match t {
                            1 | 7..=9 | 13..=14 => -1,
                            2..=6 => -2,
                            _ => 0,
                        };
                    }
                    Bolt => {
                        if beat {
                            dy = 1;
                            dx = -1
                        }
                    }
                    Bounce => {
                        if y <= 4 {
                            if matches!(t, 3 | 11) {
                                continue;
                            }
                            dy = match t {
                                1 | 9 => 1,
                                2 | 4 | 10 | 12 => 2,
                                6..=7 => -2,
                                14 => -1,
                                _ => 0,
                            }
                        }
                    }
                    Cat | Ghost => {
                        if y == 4 || y == 5 {
                            continue;
                        }
                        if self == Cat
                            && y < 2
                            && ((x < 4 && matches!(t, 2 | 4)) || (x > 4 && t == 13))
                        {
                            dy = 1
                        }
                        if self == Ghost {
                            dy = -lift(t)
                        }
                    }
                    GhostSleep | Scissors => {}
                    Heart | HeartOutline => {
                        if beat {
                            dy = -1
                        }
                    }
                    Star | Diamond => dy = -lift(t).min(1),
                    Done => {
                        if x > t - 1 || (t < 3 && y > t + 4) {
                            continue;
                        }
                    }
                    Pencil => {
                        dx = match t {
                            1..=3 => -2,
                            4 => -1,
                            6 | 10 => 1,
                            7..=9 => 2,
                            _ => 0,
                        };
                        dy = if matches!(t, 1..=2 | 8..=11) { -1 } else { 0 };
                    }
                    Search => {}
                    Copy => {
                        if (x >= 3 && y < 3) || (x > 5 && y <= 5) {
                            continue;
                        }
                    }
                    Remove => {
                        if y <= 1 {
                            dy = -lift(t);
                            dx = glance
                        }
                    }
                    Filter => {}
                    Reset => {
                        if matches!(t, 3..=9) {
                            f.dot(8 - x, 8 - y);
                            continue;
                        }
                    }
                    Save => {
                        if x == 2 && (y == 1 || y == 2) {
                            dx = kick.max(0)
                        }
                    }
                    Folder => {
                        if y == 3 && (1..8).contains(&x) {
                            dy = kick.max(0)
                        }
                    }
                    Download => {
                        if y < 6 {
                            dy = match t {
                                1..=3 => -1,
                                5..=7 => 2,
                                8..=9 | 12 => 1,
                                _ => 0,
                            }
                        } else if matches!(t, 6..=7) {
                            dy = 1
                        }
                    }
                    Grid | GridFilled => {
                        let delay = match (x > 4, y > 4) {
                            (false, false) => 0,
                            (true, false) => 2,
                            (true, true) => 4,
                            _ => 6,
                        };
                        let spread = lift(t - delay).min(1);
                        dx = (x - 4).signum() * spread;
                        dy = (y - 4).signum() * spread;
                    }
                    Sidebar | SidebarRight => {
                        let left = self == Sidebar;
                        if x == if left { 2 } else { 6 } && (2..7).contains(&y) {
                            dx = if left { kick.max(0) } else { -kick.max(0) }
                        }
                    }
                    Keyboard => {
                        if y == 3 || (y == 5 && (2..=6).contains(&x)) {
                            let delay = if y == 3 { x - 2 } else { 8 };
                            if (1..=2).contains(&(t - delay)) {
                                dy = 1
                            }
                        }
                    }
                    More => dy = -lift(t - (x - 1)),
                    Minimize => dy = lift(t).min(1),
                    PreviousFrame | NextFrame | PreviousCut | NextCut | FirstFrame | LastFrame => {
                        let back = matches!(self, PreviousFrame | PreviousCut | FirstFrame);
                        let dir = if back { -1 } else { 1 };
                        let col = if back { 8 - x } else { x };
                        dx = dir
                            * match self {
                                PreviousFrame | NextFrame if col == 1 => 0,
                                FirstFrame | LastFrame if col >= 5 => kick.signum().max(0),
                                _ => kick.signum(),
                            };
                    }
                    Restart => {
                        // The play mark follows the sweep a beat later.
                        let center = (3..=5).contains(&x) && (3..=5).contains(&y);
                        dx = -flick(t - i32::from(center)).signum();
                    }
                    Restore | Maximize => dy = -lift(t).min(1),
                    Sort | MenuBars => dx = flick(t - y + 2),
                    Close | Plus | Minus => {
                        if beat && (x.abs_diff(4) == 3 || y.abs_diff(4) == 3) {
                            continue;
                        }
                    }
                    Hash => {
                        if x == 2 || x == 6 {
                            dy = if x == 2 {
                                kick.signum()
                            } else {
                                -kick.signum()
                            }
                        }
                    }
                    Vial => {
                        if y == 5 && (3..=5).contains(&x) {
                            dx = glance
                        }
                        if y == 0 && x == 4 && (5..=12).contains(&t) {
                            continue;
                        }
                    }
                    Swatches => {
                        if matches!((x, y), (3, 2) | (6, 2) | (2, 4)) {
                            dy = -lift(t - x).min(1)
                        }
                    }
                    Clock => {
                        if (2..=3).contains(&y) && x == 4 {
                            continue;
                        }
                    }
                    Book => {
                        if y == 1
                            && ((x < 3 && matches!(t, 2..=5)) || (x > 5 && matches!(t, 6..=9)))
                        {
                            f.dot(x, 0);
                        }
                    }
                    Brackets => dx = (x - 4).signum() * kick.max(0),
                    Sun => {
                        if (x.abs_diff(4) >= 3 || y.abs_diff(4) >= 3) && (2..=10).contains(&t) {
                            continue;
                        }
                    }
                    Moon => {
                        if x >= 6 && y <= 4 {
                            continue;
                        }
                    }
                    Sunrise => {
                        if y <= 3 {
                            dy = -lift(t)
                        } else if y < 8 {
                            dy = -lift(t - 2).min(1)
                        }
                    }
                    Sunset => {
                        if y < 6 {
                            dy = kick.max(0);
                            if y + dy >= 7 {
                                continue;
                            }
                        }
                    }
                    Hills => {
                        if y <= 1 {
                            dx = -lift(t);
                            dy = -lift(t - 3).min(1)
                        }
                    }
                    Cabin | City | CityLights => {}
                    Fireflies => {
                        if t <= 13 {
                            continue;
                        }
                    }
                    Rain => {
                        if y > 5 && t < 15 {
                            continue;
                        }
                    }
                    Cloud => {
                        if beat {
                            dy = -1
                        }
                    }
                    Favorite => dy = -lift(t).min(1),
                    Settings => {
                        // Advance just the teeth, keeping the bore stationary.
                        if matches!(t, 3..=5 | 8..=9)
                            && ((x - 4).abs().max((y - 4).abs()) == 4
                                || ((x - 4).abs() == 3 && (y - 4).abs() == 3))
                        {
                            f.dot(x - (y - 4).signum(), y + (x - 4).signum());
                            continue;
                        }
                    }
                    Gamepad => dy = i32::from(matches!(t, 3..=4 | 8..=9)),
                    Camera => dy = -i32::from(matches!(t, 3..=5)),
                    Pine => {
                        // Only the top bough leans in the breeze.
                        if y < 3 {
                            dx = glance
                        }
                    }
                    Balloon => dy = -lift(t - i32::from(y == 8) * 2),
                    Cinema => {
                        let spread = lift(t).min(1);
                        dx = (x - 4).signum() * spread;
                        dy = (y - 4).signum() * spread;
                    }
                    TrimStart | TrimEnd => {
                        let dir = if self == TrimStart { 1 } else { -1 };
                        if (x - 4) * dir < 0 {
                            dx = dir * kick.signum()
                        }
                    }
                    Question => {
                        if y < 7 {
                            dy = -lift(t).min(1)
                        }
                    }
                    Warning => {
                        dx = match t {
                            2 | 6 => -1,
                            4 => 1,
                            _ => 0,
                        }
                    }
                    Notice => {
                        if (y == 2 || y == 4) && (2..7).contains(&x) && x > t - (y - 2) * 2 {
                            continue;
                        }
                    }
                    Custom(_) => unreachable!(),
                }
                f.dot(x + dx, y + dy);
            }
        }
    }

    // Details drawn independently of the body.
    fn details(self, f: &mut Frame, t: i32) {
        let kick = flick(t);
        let blink = matches!(t, 7..=8 | 11);
        let glance = look(t);
        match self {
            Cat | Ghost => {
                let top = if self == Ghost { 4 - lift(t) } else { 4 };
                for x in 0..9 {
                    for y in 0..2 {
                        if blink {
                            if y == 1 && matches!(x, 1 | 2 | 6 | 7) {
                                continue;
                            }
                        } else if matches!(x - glance, 2 | 6) {
                            continue;
                        }
                        f.dot(x, top + y);
                    }
                }
            }
            Heart if heartbeat(t) => {
                for y in 2..=3 {
                    f.dot(-1, y);
                    f.dot(9, y)
                }
                for x in [1, 2, 6, 7] {
                    f.dot(x, -1)
                }
            }
            Favorite => {
                f.glint(8, -1, t - 2);
                f.glint(0, 0, t - 7);
            }
            Camera if matches!(t, 3..=5) => {
                f.glint(8, -1, t - 1);
                f.dot(4, 4);
            }
            Gamepad if matches!(t, 3..=4 | 8..=9) => {
                if t < 6 {
                    f.dot(7, 4)
                } else {
                    f.dot(5, 5)
                }
            }
            Star | Diamond => {
                f.glint(8, 0, t - 1);
                f.glint(0, 7, t - 7)
            }
            Bolt => {
                f.glint(0, 0, t - 1);
                f.glint(8, 7, t - 6)
            }
            Bounce if matches!(t, 3 | 11) => f.pose(&["..#####..", ".#######.", "..#####.."], 4),
            Pencil if (4..=13).contains(&t) => {
                for x in -2 + 2 * (t - 8).max(0)..(t - 2).min(9) {
                    f.dot(x, 9)
                }
            }
            Search if (2..=13).contains(&t) => {
                let x = match t {
                    2..=5 => 2,
                    8..=11 => 4,
                    _ => 3,
                };
                f.dot(x, 3);
                if t != 7 {
                    f.dot(x, 4)
                }
            }
            Copy => {
                let d = kick.max(0);
                for i in 0..=5 {
                    for (x, y) in [(3 + i, 0), (3 + i, 5), (3, i), (8, i)] {
                        if x + d > 6 || y - d < 2 {
                            f.dot(x + d, y - d)
                        }
                    }
                }
            }
            Square if lift(t) > 0 => {
                for (x, y) in [(0, 2), (4, 2), (4, 6), (8, 6)] {
                    f.dot(x, y)
                }
            }
            Filter if t < 10 => f.dot(4, t - 3),
            Save if (5..=8).contains(&t) => {
                f.dot(4, 6);
                f.dot(4, 7)
            }
            Folder if kick > 0 => {
                for x in 4..8 {
                    f.dot(x, 2)
                }
            }
            Download if matches!(t, 6..=9) => {
                for x in [0, 8] {
                    f.dot(x, 5 - (t - 6) / 2)
                }
            }
            Vial => {
                for (delay, x) in [(0, 3), (4, 5), (7, 4)] {
                    let k = t - delay;
                    match k {
                        1..=4 => f.dot(if k < 3 { x } else { 4 }, 5 - k),
                        5..=7 => f.dot(if k == 5 { 4 } else { x }, 4 - k),
                        _ => {}
                    }
                }
            }
            Clock => {
                let (x, y) = match t {
                    2..=3 => (1, -1),
                    4..=5 => (1, 0),
                    6..=7 => (1, 1),
                    8..=9 => (0, 1),
                    10..=11 => (-1, 1),
                    12..=13 => (-1, 0),
                    14..=15 => (-1, -1),
                    _ => (0, -1),
                };
                for d in 1..=2 {
                    f.dot(4 + d * x, 4 + d * y)
                }
            }
            Sun if (2..=10).contains(&t) => {
                for (mut x, mut y) in if t < 6 {
                    [(1, -4), (4, -2)]
                } else {
                    [(2, -4), (4, -1)]
                } {
                    for _ in 0..4 {
                        f.dot(4 + x, 4 + y);
                        (x, y) = (-y, x)
                    }
                }
            }
            Moon => {
                if !(4..=6).contains(&t) {
                    f.dot(7, 3)
                }
                if !(2..=7).contains(&t) {
                    for (x, y) in [(7, 2), (7, 4), (6, 3), (8, 3)] {
                        f.dot(x, y)
                    }
                }
                f.glint(9, 0, t - 3);
            }
            Cabin => {
                if (3..=11).contains(&t) {
                    for y in 5..=7 {
                        for x in [3, 5] {
                            f.dot(x, y)
                        }
                    }
                }
                for delay in [0, 4] {
                    let k = t - delay;
                    if (1..=9).contains(&k) {
                        f.dot(7 + ((k / 3) % 2), 2 - k / 2)
                    }
                }
            }
            CityLights => {
                for (delay, y) in [(0, 6), (3, 4), (6, 2)] {
                    if (1..=5).contains(&(t - delay)) {
                        f.dot(4, y)
                    }
                }
            }
            City => {
                for (i, (x, y)) in [(5, 6), (5, 4), (1, 5), (5, 2), (1, 7)]
                    .into_iter()
                    .enumerate()
                {
                    if (1..=6).contains(&(t - 2 * i as i32)) {
                        f.dot(x, y)
                    }
                }
            }
            Fireflies if t <= 13 => {
                for (x, y, delay) in [(6, 1, 1), (2, 3, 5), (6, 6, 9)] {
                    let k = t - delay;
                    if (0..=6).contains(&k) {
                        f.dot(x, y - lift(k))
                    } else {
                        f.glint(x, y, 3)
                    }
                }
            }
            Cloud | Rain if t < 15 => {
                let base = if self == Rain { 7 } else { 9 };
                for (x, delay) in [(2, 1), (4, 5), (6, 3)] {
                    let k = t - delay;
                    if self == Rain && k <= 0 {
                        f.dot(x, 7);
                        f.dot(x - 1, 8)
                    }
                    if (1..=6).contains(&k) {
                        f.dot(x, base + k / 2);
                        if k < 5 {
                            f.dot(x - 1, base + k / 2 + 1)
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn skip_controls_mirror_each_other_throughout_the_gesture() {
        for step in 0..=Glyph::MOTION_STEPS {
            let prev = Previous.motion_frame(step);
            let next = Next.motion_frame(step);
            for (a, b) in prev.into_iter().zip(next) {
                assert_eq!(a, b.reverse_bits());
                if a != 0 {
                    assert_eq!(
                        (a & !(a << 1)).count_ones(),
                        2,
                        "bar touches the arrow at {step}"
                    )
                }
            }
        }
    }

    #[test]
    fn trim_brackets_stay_mirrored_and_separate_in_motion() {
        for step in 0..=Glyph::MOTION_STEPS {
            let start = TrimStart.motion_frame(step);
            let end = TrimEnd.motion_frame(step);
            for (a, b) in start.into_iter().zip(end) {
                // Nine columns leave one spare bit in the padded 16-cell frame.
                assert_eq!(a, b.reverse_bits() << 1);
            }
            let middle = start[Glyph::FRAME_INSET as usize + 4];
            assert_eq!((middle & !(middle << 1)).count_ones(), 2);
        }
    }

    #[test]
    fn gestures_return_to_the_original_grid() {
        for (_, family) in Glyph::FAMILIES {
            for &g in *family {
                let rest = g.motion_frame(0);
                assert_eq!(rest, g.motion_frame(Glyph::MOTION_STEPS));
                let mut changed = false;
                for t in 1..Glyph::MOTION_STEPS {
                    let frame = g.motion_frame(t);
                    assert_ne!(frame, [0; 16], "{g:?} {t}");
                    changed |= frame != rest;
                }
                assert!(changed, "{g:?}");
                for (y, r) in g.grid().iter().enumerate() {
                    assert_eq!(rest[y + 3], r << (13 - g.grid().len()));
                }
            }
        }
        let custom = Custom([0x155; 9]);
        assert_eq!(custom.motion_frame(4), custom.motion_frame(0));
    }
}
