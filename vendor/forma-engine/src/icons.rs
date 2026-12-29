//! Icon inventory and original pixel masks. Rows read left to right, one bit per cell.
//! Blank rows and columns are part of the alignment box.

pub(crate) const fn mask<const N: usize>(rows: [&[u8; N]; N]) -> [u16; N] {
    let mut bits = [0; N];
    let mut y = 0;
    while y < N {
        let mut x = 0;
        while x < N {
            match rows[y][x] {
                b'#' => bits[y] |= 1 << (N - 1 - x),
                b'.' => {}
                _ => panic!("invalid icon cell"),
            }
            x += 1;
        }
        y += 1;
    }
    bits
}

// Playback uses an even grid. Two rows share the tip, with the optical
// center of the triangle just to the left of the center of the box.
const PLAY: [u16; 10] = mask([
    b"..........",
    b"...##.....",
    b"...###....",
    b"...#####..",
    b"...######.",
    b"...######.",
    b"...#####..",
    b"...###....",
    b"...##.....",
    b"..........",
]);
const PAUSE: [u16; 10] = mask([
    b"..........",
    b"..##..##..",
    b"..##..##..",
    b"..##..##..",
    b"..##..##..",
    b"..##..##..",
    b"..##..##..",
    b"..##..##..",
    b"..##..##..",
    b"..........",
]);
const STOP: [u16; 10] = mask([
    b"..........",
    b"..........",
    b"..######..",
    b"..######..",
    b"..######..",
    b"..######..",
    b"..######..",
    b"..######..",
    b"..........",
    b"..........",
]);
const NEXT: [u16; 10] = mask([
    b"..........",
    b".##....##.",
    b".###...##.",
    b".####..##.",
    b".#####.##.",
    b".#####.##.",
    b".####..##.",
    b".###...##.",
    b".##....##.",
    b"..........",
]);
const PREVIOUS: [u16; 10] = {
    let mut rows = NEXT;
    let mut i = 0;
    while i < rows.len() {
        rows[i] = rows[i].reverse_bits() >> 6;
        i += 1;
    }
    rows
};
const REPEAT: [u16; 10] = mask([
    b"......#...",
    b"......##..",
    b".########.",
    b"##....##..",
    b"#.....#..#",
    b"#..#.....#",
    b"..##....##",
    b".########.",
    b"..##......",
    b"...#......",
]);

const fn mirror(mut rows: [u16; 9]) -> [u16; 9] {
    let mut i = 0;
    while i < 9 {
        rows[i] = rows[i].reverse_bits() >> 7;
        i += 1;
    }
    rows
}

const fn rotate(rows: [u16; 9]) -> [u16; 9] {
    let mut out = [0; 9];
    let mut y = 0;
    while y < 9 {
        let mut x = 0;
        while x < 9 {
            out[y] |= ((rows[8 - x] >> (8 - y)) & 1) << (8 - x);
            x += 1;
        }
        y += 1;
    }
    out
}

// The native gallery, website export and renderer share the same inventory.
macro_rules! collection {
    ($($family:literal { $($name:ident => $grid:expr,)+ })+) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Glyph {
            $($($name,)+)+
            Custom([u16; 9]),
        }
        impl Glyph {
            /// Named icons in display order, grouped by function.
            pub const FAMILIES: &'static [(&'static str, &'static [Self])] = &[
                $(($family, &[$(Self::$name,)+]),)+
            ];

            // Build each outline once, avoiding map lookups and per-frame parsing.
            pub(crate) fn symbol(self) -> Option<&'static crate::symbols::Symbol> {
                use crate::symbols::Symbol;
                use std::sync::OnceLock;
                match self {
                    $($(Self::$name => {
                        static SYMBOL: OnceLock<Option<Symbol>> = OnceLock::new();
                        SYMBOL.get_or_init(|| Symbol::build(self)).as_ref()
                    },)+)+
                    Self::Custom(_) => None,
                }
            }

            /// Native square mask. The leftmost bit is at position grid.len() - 1.
            pub fn grid(&self) -> &[u16] {
                match self {
                    $($(Self::$name => &const { $grid },)+)+
                    Self::Custom(rows) => rows,
                }
            }
        }
    };
}

const LEFT: [u16; 9] = mask([
    b".........",
    b".....##..",
    b"....##...",
    b"...##....",
    b"..##.....",
    b"...##....",
    b"....##...",
    b".....##..",
    b".........",
]);
const RIGHT: [u16; 9] = mirror(LEFT);
const ARROWRIGHT: [u16; 9] = mask([
    b".........",
    b"....##...",
    b".....##..",
    b"......##.",
    b"#########",
    b"......##.",
    b".....##..",
    b"....##...",
    b".........",
]);
const ARROWLEFT: [u16; 9] = mirror(ARROWRIGHT);
const UNDO: [u16; 9] = mask([
    b".........",
    b"..#......",
    b".##......",
    b"########.",
    b".##....##",
    b"..#.....#",
    b".......##",
    b"..######.",
    b".........",
]);

const TRIM_START: [u16; 9] = mask([
    b".###.....",
    b".#.......",
    b".#.......",
    b".#..#....",
    b".#..#####",
    b".#..#....",
    b".#.......",
    b".#.......",
    b".###.....",
]);

const SIDEBAR: [u16; 9] = mask([
    b".........",
    b"#########",
    b"#.#.....#",
    b"#.#.....#",
    b"#.#.....#",
    b"#.#.....#",
    b"#.#.....#",
    b"#########",
    b".........",
]);

collection! {
    "Playback" {
        Previous => PREVIOUS,
        Play => PLAY,
        Pause => PAUSE,
        Stop => STOP,
        Next => NEXT,
        Repeat => REPEAT,
    }
    "Sound" {
        Sine => mask([
            b".........",
            b".###.....",
            b"##.##....",
            b"#..##....",
            b"#...#...#",
            b"....##..#",
            b"....##.##",
            b".....###.",
            b".........",
        ]),
        Triangle => mask([
            b".........",
            b"....#....",
            b"...###...",
            b"..##.##..",
            b"..#...#..",
            b".##...##.",
            b"##.....##",
            b"#.......#",
            b".........",
        ]),
        Square => mask([
            b".........",
            b".........",
            b"#####...#",
            b"#...#...#",
            b"#...#...#",
            b"#...#...#",
            b"#...#####",
            b".........",
            b".........",
        ]),
        Speaker => mask([
            b".........",
            b"....#..#.",
            b"...##...#",
            b"#####.#.#",
            b"#####.#.#",
            b"#####.#.#",
            b"...##...#",
            b"....#..#.",
            b".........",
        ]),
        Muted => mask([
            b".........",
            b"....#....",
            b"...##....",
            b"#####.#.#",
            b"#####..#.",
            b"#####.#.#",
            b"...##....",
            b"....#....",
            b".........",
        ]),
        Solo => mask([
            b".........",
            b"..#####..",
            b".##...##.",
            b".##......",
            b"..#####..",
            b"......##.",
            b".##...##.",
            b"..#####..",
            b".........",
        ]),
    }
    "Motion" {
        Feather => mask([
            b".....####",
            b"...######",
            b"..#####.#",
            b"..####.##",
            b".####.##.",
            b".###.##..",
            b".##.####.",
            b".##......",
            b".#.......",
        ]),
        Bolt => mask([
            b".....##..",
            b"....##...",
            b"...###...",
            b"..###....",
            b".#######.",
            b"....###..",
            b"...###...",
            b"...##....",
            b"..##.....",
        ]),
        Bounce => mask([
            b"...###...",
            b"..#####..",
            b"..#####..",
            b"..#####..",
            b"...###...",
            b".........",
            b"#.......#",
            b"..#####..",
            b".........",
        ]),
        Fluid => mask([
            b".........",
            b".....###.",
            b"....#####",
            b"...##...#",
            b"...#.....",
            b"..##.....",
            b"###......",
            b"##.......",
            b".........",
        ]),
        Balanced => mask([
            b".........",
            b"..#......",
            b".###.....",
            b"##.##...#",
            b"#...#...#",
            b"....##.##",
            b".....###.",
            b"......#..",
            b".........",
        ]),
        Precise => mask([
            b".........",
            b".......##",
            b"......##.",
            b".....##..",
            b"....##...",
            b"...##....",
            b"..##.....",
            b".##......",
            b".........",
        ]),
    }
    "Favorites" {
        Cat => mask([
            b"#.......#",
            b"##.....##",
            b"#########",
            b"#########",
            b"##.###.##",
            b"##.###.##",
            b"#########",
            b".#######.",
            b"..#####..",
        ]),
        Heart => mask([
            b".........",
            b".###.###.",
            b"#########",
            b"#########",
            b"#########",
            b".#######.",
            b"..#####..",
            b"...###...",
            b"....#....",
        ]),
        HeartOutline => mask([
            b".........",
            b".###.###.",
            b"##..#..##",
            b"#.......#",
            b"##.....##",
            b".##...##.",
            b"..##.##..",
            b"...###...",
            b"....#....",
        ]),
        Star => mask([
            b"....#....",
            b"....#....",
            b"...###...",
            b"..#####..",
            b"#########",
            b"..#####..",
            b"...###...",
            b"....#....",
            b"....#....",
        ]),
        Done => mask([
            b".........",
            b"........#",
            b".......##",
            b"......##.",
            b"#....##..",
            b"##..##...",
            b".####....",
            b"..##.....",
            b".........",
        ]),
        Diamond => mask([
            b"....#....",
            b"...###...",
            b"..##.##..",
            b".##...##.",
            b"##.....##",
            b".##...##.",
            b"..##.##..",
            b"...###...",
            b"....#....",
        ]),
    }
    "Tools" {
        Pencil => mask([
            b"......##.",
            b"......###",
            b"....#..##",
            b"...###...",
            b"..#####..",
            b".#####...",
            b"#.###....",
            b"##.#.....",
            b"###......",
        ]),
        Scissors => mask([
            b".........",
            b"###....##",
            b"#.#...##.",
            b"####.##..",
            b"...###...",
            b"####.##..",
            b"#.#...##.",
            b"###....##",
            b".........",
        ]),
        Search => mask([
            b"..###....",
            b".#...#...",
            b"#.....#..",
            b"#.....#..",
            b"#.....#..",
            b".#...##..",
            b"..###.##.",
            b"......###",
            b".......##",
        ]),
        Copy => mask([
            b"...######",
            b"...#....#",
            b"........#",
            b"######..#",
            b"#....#..#",
            b"#....#.##",
            b"#....#...",
            b"#....#...",
            b"######...",
        ]),
        Remove => mask([
            b"...###...",
            b"#########",
            b".#.....#.",
            b".#.#.#.#.",
            b".#.#.#.#.",
            b".#.#.#.#.",
            b".#.....#.",
            b".#.....#.",
            b"..#####..",
        ]),
        Filter => mask([
            b".........",
            b"#########",
            b".#.....#.",
            b"..#...#..",
            b"...#.#...",
            b"....#....",
            b"....#....",
            b"....#....",
            b".........",
        ]),
    }
    "Files" {
        Undo => UNDO,
        Redo => mirror(UNDO),
        Reset => mask([
            b"...####..",
            b"#.##..##.",
            b"###....##",
            b"####....#",
            b"........#",
            b"........#",
            b".#.....##",
            b".##...##.",
            b"..#####..",
        ]),
        Save => mask([
            b"#######..",
            b"#.#...##.",
            b"#.#...#.#",
            b"#.#####.#",
            b"#.......#",
            b"#.#####.#",
            b"#.#...#.#",
            b"#.#...#.#",
            b"#########",
        ]),
        Folder => mask([
            b".........",
            b".###.....",
            b"#..#.....",
            b"#########",
            b"#.......#",
            b"#.......#",
            b"#.......#",
            b"#########",
            b".........",
        ]),
        Download => mask([
            b"....#....",
            b"....#....",
            b"....#....",
            b"..#.#.#..",
            b"...###...",
            b"....#....",
            b".........",
            b"#.......#",
            b"#########",
        ]),
    }
    "Layout" {
        Grid => mask([
            b"####.####",
            b"#..#.#..#",
            b"#..#.#..#",
            b"####.####",
            b".........",
            b"####.####",
            b"#..#.#..#",
            b"#..#.#..#",
            b"####.####",
        ]),
        GridFilled => mask([
            b"####.####",
            b"####.####",
            b"####.####",
            b"####.####",
            b".........",
            b"####.####",
            b"####.####",
            b"####.####",
            b"####.####",
        ]),
        Sidebar => SIDEBAR,
        Keyboard => mask([
            b".........",
            b"#########",
            b"#.......#",
            b"#.#.#.#.#",
            b"#.......#",
            b"#.#####.#",
            b"#.......#",
            b"#########",
            b".........",
        ]),
        More => mask([
            b".........",
            b".........",
            b".........",
            b".........",
            b".#..#..#.",
            b".........",
            b".........",
            b".........",
            b".........",
        ]),
        MenuBars => mask([
            b".........",
            b".........",
            b"#########",
            b".........",
            b"#########",
            b".........",
            b"#########",
            b".........",
            b".........",
        ]),
    }
    "Navigation" {
        Left => LEFT,
        Right => RIGHT,
        Up => rotate(LEFT),
        Down => rotate(RIGHT),
        Open => mask([
            b".........",
            b"...#####.",
            b"......##.",
            b".....###.",
            b"....##.#.",
            b"...##..#.",
            b"..##.....",
            b".##......",
            b".........",
        ]),
        Close => mask([
            b".........",
            b".##...##.",
            b"..##.##..",
            b"...###...",
            b"....#....",
            b"...###...",
            b"..##.##..",
            b".##...##.",
            b".........",
        ]),
    }
    "Actions" {
        Plus => mask([
            b".........",
            b"....#....",
            b"....#....",
            b"....#....",
            b".#######.",
            b"....#....",
            b"....#....",
            b"....#....",
            b".........",
        ]),
        Minus => mask([
            b".........",
            b".........",
            b".........",
            b".........",
            b".#######.",
            b".........",
            b".........",
            b".........",
            b".........",
        ]),
        Hash => mask([
            b"..#...#..",
            b"..#...#..",
            b"#########",
            b"..#...#..",
            b"..#...#..",
            b"..#...#..",
            b"#########",
            b"..#...#..",
            b"..#...#..",
        ]),
        ArrowLeft => ARROWLEFT,
        ArrowRight => ARROWRIGHT,
        ArrowUp => rotate(ARROWLEFT),
    }
    "Studio" {
        Vial => mask([
            b"...###...",
            b"...#.#...",
            b"...#.#...",
            b"..#...#..",
            b".#.....#.",
            b".#.###.#.",
            b".#######.",
            b".#######.",
            b"..#####..",
        ]),
        Swatches => mask([
            b"..#####..",
            b".#.....#.",
            b"#..#..#.#",
            b"#.......#",
            b"#.#...###",
            b"#....#...",
            b"#..#..#..",
            b".#....#..",
            b"..####...",
        ]),
        Clock => mask([
            b"..#####..",
            b".#.....#.",
            b"#...#...#",
            b"#...#...#",
            b"#...##..#",
            b"#.......#",
            b"#.......#",
            b".#.....#.",
            b"..#####..",
        ]),
        Book => mask([
            b".........",
            b"###...###",
            b"#..###..#",
            b"#...#...#",
            b"#...#...#",
            b"#...#...#",
            b"#...#...#",
            b"###.#.###",
            b"...###...",
        ]),
        Brackets => mask([
            b".........",
            b".........",
            b"..##.##..",
            b".##...##.",
            b"##.....##",
            b".##...##.",
            b"..##.##..",
            b".........",
            b".........",
        ]),
        Sun => mask([
            b"....#....",
            b".#.....#.",
            b"...###...",
            b"..#####..",
            b"#.#####.#",
            b"..#####..",
            b"...###...",
            b".#.....#.",
            b"....#....",
        ]),
    }
    "Scenes" {
        Moon => mask([
            b"...##....",
            b"..##.....",
            b".##....#.",
            b"###...###",
            b"###....#.",
            b"####.....",
            b".####...#",
            b"..######.",
            b"...####..",
        ]),
        Sunrise => mask([
            b"....#....",
            b"...###...",
            b"..#.#.#..",
            b"....#....",
            b".........",
            b"...###...",
            b"..#####..",
            b".........",
            b"#########",
        ]),
        Sunset => mask([
            b"....#....",
            b".#..#..#.",
            b"..#...#..",
            b"...###...",
            b"..#####..",
            b".#######.",
            b".........",
            b"#########",
            b"...###...",
        ]),
        Hills => mask([
            b"......##.",
            b"......##.",
            b"..#......",
            b".###.....",
            b"#####..#.",
            b"######.##",
            b"#########",
            b"#########",
            b".........",
        ]),
        Cabin => mask([
            b"....#....",
            b"...#.#...",
            b"..#.#.#..",
            b".#.....#.",
            b"#.#####.#",
            b"..#...#..",
            b"..#.#.#..",
            b"..#.#.#..",
            b".#######.",
        ]),
        Fireflies => mask([
            b"......#..",
            b".....###.",
            b"..#...#..",
            b".###.....",
            b"..#......",
            b".....#...",
            b"....###..",
            b".....#...",
            b".........",
        ]),
    }
    "World" {
        City => mask([
            b".........",
            b"....###..",
            b"....#.#..",
            b"....###..",
            b"###.#.#..",
            b"#.#.###.#",
            b"###.#.#.#",
            b"#.#.###.#",
            b"#########",
        ]),
        CityLights => mask([
            b"....#....",
            b"...###...",
            b"...#.#...",
            b"##.###.##",
            b"##.#.#.##",
            b"##.###.##",
            b"##.#.#.##",
            b"##.###.##",
            b"#########",
        ]),
        Cloud => mask([
            b".........",
            b"....###..",
            b"...##.##.",
            b".###...#.",
            b"##.....##",
            b"#.......#",
            b"##.....##",
            b".#######.",
            b".........",
        ]),
        Rain => mask([
            b"....###..",
            b"...##.##.",
            b".###...#.",
            b"##.....##",
            b"#.......#",
            b".#######.",
            b".........",
            b"..#.#.#..",
            b".#.#.#...",
        ]),
        Ghost => mask([
            b"...###...",
            b"..#####..",
            b".#######.",
            b"#########",
            b"##.###.##",
            b"##.###.##",
            b"#########",
            b"#########",
            b"#.#.#.#.#",
        ]),
        GhostSleep => mask([
            b".........",
            b".........",
            b"...###...",
            b"..#####..",
            b".#######.",
            b"#########",
            b"#..###..#",
            b"#########",
            b".#######.",
        ]),
    }
    "Library" {
        Favorite => mask([
            b"....#....",
            b"....#....",
            b"...###...",
            b"#########",
            b".#######.",
            b"..#####..",
            b"..#####..",
            b".###.###.",
            b".##...##.",
        ]),
        Settings => mask([
            b"....#....",
            b".#.###.#.",
            b".#######.",
            b".##...##.",
            b"###...###",
            b".##...##.",
            b".#######.",
            b".#.###.#.",
            b"....#....",
        ]),
        Gamepad => mask([
            b".........",
            b".##...##.",
            b"#########",
            b"##.####.#",
            b"#...#.###",
            b"##.######",
            b"###...###",
            b"##.....##",
            b".........",
        ]),
        Camera => mask([
            b".........",
            b"...###...",
            b"#########",
            b"#.......#",
            b"#..###..#",
            b"#..#.#..#",
            b"#..###..#",
            b"#.......#",
            b"#########",
        ]),
        Pine => mask([
            b"....#....",
            b"...###...",
            b"..#####..",
            b"...###...",
            b".#######.",
            b"...###...",
            b"..#####..",
            b"#########",
            b"....#....",
        ]),
        Balloon => mask([
            b"..#####..",
            b".#..#..#.",
            b"#..#.#..#",
            b"#..#.#..#",
            b".#.#.#.#.",
            b"..#.#.#..",
            b"...###...",
            b".........",
            b"...###...",
        ]),
    }
    "Editing" {
        Cinema => mask([
            b".........",
            b"###...###",
            b"#.......#",
            b"#.......#",
            b".........",
            b"#.......#",
            b"#.......#",
            b"###...###",
            b".........",
        ]),
        TrimStart => TRIM_START,
        TrimEnd => mirror(TRIM_START),
        Question => mask([
            b"..#####..",
            b".##...##.",
            b".##...##.",
            b".....###.",
            b"....###..",
            b"...###...",
            b".........",
            b"...###...",
            b"...###...",
        ]),
        Warning => mask([
            b"....#....",
            b"...#.#...",
            b"...#.#...",
            b"..#.#.#..",
            b"..#.#.#..",
            b".#.....#.",
            b".#..#..#.",
            b"#.......#",
            b"#########",
        ]),
        Notice => mask([
            b".#######.",
            b"#.......#",
            b"#.#####.#",
            b"#.......#",
            b"#.###...#",
            b"#.......#",
            b"###..###.",
            b"..#.#....",
            b"..##.....",
        ]),
    }
    "Workspace" {
        SidebarRight => mirror(SIDEBAR),
        Sort => [0,0x1ff,0,0,0x1fc,0,0,0x1e0,0],
        Minimize => [0,0,0,0,0,0,0,0xfe,0],
        Maximize => [0,254,130,130,130,130,130,254,0],
        Restore => [0,62,34,250,138,142,136,248,0],
        LastFrame => [0,0b110001010,0b111001010,0b111101010,0b111101010,0b111101010,0b111001010,0b110001010,0],
    }
}

impl Glyph {
    /// Fixed 9×9 masks for existing integrations. Use [Self::grid] for new artwork.
    pub fn rows(self) -> [u16; 9] {
        match self {
            Self::Play => [0, 64, 112, 124, 127, 124, 112, 64, 0],
            Self::Pause => [0, 198, 198, 198, 198, 198, 198, 198, 0],
            Self::Stop => [0, 0xfe, 0xfe, 0xfe, 0xfe, 0xfe, 0xfe, 0xfe, 0],
            Self::Previous => [0, 130, 134, 142, 158, 142, 134, 130, 0],
            Self::Next => [0, 130, 194, 226, 242, 226, 194, 130, 0],
            Self::Repeat => [4, 126, 133, 257, 257, 257, 322, 252, 64],
            _ => self.grid().try_into().expect("standard icon grid"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Glyph::*;

    #[test]
    fn compact_playback_geometry() {
        for icon in [Previous, Play, Pause, Stop, Next, Repeat] {
            let grid = icon.grid();
            assert_eq!(grid.len(), 10);
            assert!(grid.iter().all(|row| *row < 1024));
            if icon != Repeat {
                assert!(grid.iter().eq(grid.iter().rev()), "{icon:?}");
            }
        }
        let widths = |icon: super::Glyph| {
            icon.grid()
                .iter()
                .map(|r| r.count_ones())
                .collect::<Vec<_>>()
        };
        assert_eq!(widths(Play), [0, 2, 3, 5, 6, 6, 5, 3, 2, 0]);
        assert_eq!(widths(Pause).iter().sum::<u32>(), 32);
        assert_eq!(widths(Stop).iter().sum::<u32>(), 36);
        for (i, &row) in Next.grid().iter().enumerate() {
            assert_eq!(Previous.grid()[i], row.reverse_bits() >> 6);
            assert_eq!(row & 0b1000, 0, "bar must stay separate");
            assert_eq!(Repeat.grid()[9 - i], Repeat.grid()[i].reverse_bits() >> 6);
            for icon in [Pause, Stop] {
                let r = icon.grid()[i];
                assert_eq!(r, r.reverse_bits() >> 6);
            }
        }
    }

    #[test]
    fn icons_preserve_their_axes() {
        for icon in [
            Pause,
            Stop,
            HeartOutline,
            Heart,
            Hash,
            Bounce,
            Triangle,
            Up,
            Down,
            Sun,
            ArrowUp,
            Grid,
            GridFilled,
            Diamond,
            Vial,
            Sunrise,
            Sunset,
            Star,
            Cat,
            Favorite,
            Settings,
            Pine,
            Balloon,
            Cinema,
            Warning,
            Camera,
        ] {
            for row in icon.rows() {
                assert_eq!(row, row.reverse_bits() >> 7, "{icon:?}");
            }
        }
        for icon in [
            Play, Pause, Stop, Hash, Star, Settings, Cinema, TrimStart, TrimEnd,
        ] {
            let mut rows = icon.rows();
            rows.reverse();
            assert_eq!(rows, icon.rows(), "{icon:?}");
        }
        for icon in [Sine, Square, Bolt] {
            let mut rows = icon.rows();
            rows.reverse();
            assert_eq!(
                rows.map(|row| row.reverse_bits() >> 7),
                icon.rows(),
                "{icon:?}"
            );
        }
    }

    #[test]
    fn named_grids_are_distinct_and_fit_their_cells() {
        let mut grids = std::collections::BTreeSet::new();
        for &(name, icons) in super::Glyph::FAMILIES {
            assert_eq!(icons.len(), 6, "{name}");
            for icon in icons {
                let grid = icon.grid();
                assert!(grids.insert(grid), "duplicate drawing for {icon:?}");
                assert!(grid.iter().all(|row| *row < 1 << grid.len()));
                assert!(grid.iter().any(|row| *row != 0));
                if grid.len() == 9 {
                    assert_eq!(grid, icon.rows());
                }
            }
        }
        assert_eq!(grids.len(), 90);
    }

    #[test]
    fn paired_actions_preserve_their_geometry() {
        for (left, right) in [
            (TrimStart, TrimEnd),
            (Left, Right),
            (Undo, Redo),
            (ArrowLeft, ArrowRight),
        ] {
            assert_eq!(super::mirror(left.rows()), right.rows());
        }
        assert_eq!(super::rotate(Left.rows()), Up.rows());
        assert_eq!(super::rotate(Right.rows()), Down.rows());
        for (speaker, muted) in Speaker.rows().into_iter().zip(Muted.rows()) {
            assert_eq!(speaker >> 3, muted >> 3);
            assert_eq!((speaker | muted) & 8, 0, "keep a gap after the cone");
        }
        for (outline, fill) in Grid.rows().into_iter().zip(GridFilled.rows()) {
            assert_eq!(outline & fill, outline);
        }
    }

    #[test]
    fn filling_the_heart_keeps_the_same_contour() {
        for (edge, fill) in HeartOutline.rows().into_iter().zip(Heart.rows()) {
            assert_eq!(edge & fill, edge);
            assert_eq!(edge.leading_zeros(), fill.leading_zeros());
            assert_eq!(edge.trailing_zeros(), fill.trailing_zeros());
        }
    }
}
