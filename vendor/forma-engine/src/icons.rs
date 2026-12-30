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

// A single step leaves its starting bar. A cut travels two chevrons.
// The two boundary bars distinguish the ends of the clip from track skips.
const NEXT_FRAME: [u16; 9] = mask([
    b".........",
    b".#..##...",
    b".#...##..",
    b".#....##.",
    b".#.....##",
    b".#....##.",
    b".#...##..",
    b".#..##...",
    b".........",
]);
const NEXT_CUT: [u16; 9] = mask([
    b".........",
    b"##..##...",
    b".##..##..",
    b"..##..##.",
    b"...##..##",
    b"..##..##.",
    b".##..##..",
    b"##..##...",
    b".........",
]);
const LAST_FRAME: [u16; 9] = mask([
    b".........",
    b"##...#.#.",
    b"###..#.#.",
    b"####.#.#.",
    b"####.#.#.",
    b"####.#.#.",
    b"###..#.#.",
    b"##...#.#.",
    b".........",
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
    ($($family:literal { $($name:ident : $id:literal => $grid:expr,)+ })+) => {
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

            /// Stable, language-neutral asset ID. Custom masks belong to the host.
            pub const fn id(self) -> Option<&'static str> {
                match self {
                    $($(Self::$name => Some($id),)+)+
                    Self::Custom(_) => None,
                }
            }

            /// Rust spelling for documentation and generated code.
            pub const fn rust_name(self) -> Option<&'static str> {
                match self {
                    $($(Self::$name => Some(stringify!($name)),)+)+
                    Self::Custom(_) => None,
                }
            }

            /// Resolve a literal asset ID. No case folding, translation or mirroring.
            pub fn from_id(id: &str) -> Option<Self> {
                match id {
                    $($($id => Some(Self::$name),)+)+
                    _ => None,
                }
            }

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
        Previous: "previous" => PREVIOUS,
        Play: "play" => PLAY,
        Pause: "pause" => PAUSE,
        Stop: "stop" => STOP,
        Next: "next" => NEXT,
        Repeat: "repeat" => REPEAT,
    }
    "Sound" {
        Sine: "sine" => mask([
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
        Triangle: "triangle" => mask([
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
        Square: "square" => mask([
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
        Speaker: "speaker" => mask([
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
        Muted: "muted" => mask([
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
        Solo: "solo" => mask([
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
        Feather: "feather" => mask([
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
        Bolt: "bolt" => mask([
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
        Bounce: "bounce" => mask([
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
        Fluid: "fluid" => mask([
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
        Balanced: "balanced" => mask([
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
        Precise: "precise" => mask([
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
        Cat: "cat" => mask([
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
        Heart: "heart" => mask([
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
        HeartOutline: "heart-outline" => mask([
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
        Star: "star" => mask([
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
        Done: "done" => mask([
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
        Diamond: "diamond" => mask([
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
        Pencil: "pencil" => mask([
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
        Scissors: "scissors" => mask([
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
        Search: "search" => mask([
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
        Copy: "copy" => mask([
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
        Remove: "remove" => mask([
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
        Filter: "filter" => mask([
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
        Undo: "undo" => UNDO,
        Redo: "redo" => mirror(UNDO),
        Reset: "reset" => mask([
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
        Save: "save" => mask([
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
        Folder: "folder" => mask([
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
        Download: "download" => mask([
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
        Grid: "grid" => mask([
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
        GridFilled: "grid-filled" => mask([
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
        Sidebar: "sidebar" => SIDEBAR,
        Keyboard: "keyboard" => mask([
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
        More: "more" => mask([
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
        MenuBars: "menu-bars" => mask([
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
        Left: "left" => LEFT,
        Right: "right" => RIGHT,
        Up: "up" => rotate(LEFT),
        Down: "down" => rotate(RIGHT),
        Open: "open" => mask([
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
        Close: "close" => mask([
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
        Plus: "plus" => mask([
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
        Minus: "minus" => mask([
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
        Hash: "hash" => mask([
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
        ArrowLeft: "arrow-left" => ARROWLEFT,
        ArrowRight: "arrow-right" => ARROWRIGHT,
        ArrowUp: "arrow-up" => rotate(ARROWLEFT),
    }
    "Studio" {
        Vial: "vial" => mask([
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
        Swatches: "swatches" => mask([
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
        Clock: "clock" => mask([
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
        Book: "book" => mask([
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
        Brackets: "brackets" => mask([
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
        Sun: "sun" => mask([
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
        Moon: "moon" => mask([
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
        Sunrise: "sunrise" => mask([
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
        Sunset: "sunset" => mask([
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
        Hills: "hills" => mask([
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
        Cabin: "cabin" => mask([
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
        Fireflies: "fireflies" => mask([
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
        City: "city" => mask([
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
        CityLights: "city-lights" => mask([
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
        Cloud: "cloud" => mask([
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
        Rain: "rain" => mask([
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
        Ghost: "ghost" => mask([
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
        GhostSleep: "ghost-sleep" => mask([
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
        Favorite: "favorite" => mask([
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
        Settings: "settings" => mask([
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
        Gamepad: "gamepad" => mask([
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
        Camera: "camera" => mask([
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
        Pine: "pine" => mask([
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
        Balloon: "balloon" => mask([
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
        Cinema: "cinema" => mask([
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
        TrimStart: "trim-start" => TRIM_START,
        TrimEnd: "trim-end" => mirror(TRIM_START),
        Question: "question" => mask([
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
        Warning: "warning" => mask([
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
        Notice: "notice" => mask([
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
        SidebarRight: "sidebar-right" => mirror(SIDEBAR),
        Sort: "sort" => [0,0x1ff,0,0,0x1fc,0,0,0x1e0,0],
        Minimize: "minimize" => [0,0,0,0,0,0,0,0xfe,0],
        Maximize: "maximize" => [0,254,130,130,130,130,130,254,0],
        Restore: "restore" => [0,62,34,250,138,142,136,248,0],
        LastFrame: "last-frame" => LAST_FRAME,
    }
    "Transport" {
        FirstFrame: "first-frame" => mirror(LAST_FRAME),
        PreviousCut: "previous-cut" => mirror(NEXT_CUT),
        PreviousFrame: "previous-frame" => mirror(NEXT_FRAME),
        NextFrame: "next-frame" => NEXT_FRAME,
        NextCut: "next-cut" => NEXT_CUT,
        Restart: "restart" => mask([
            b"...#.....",
            b"..######.",
            b"...#....#",
            b"#..##...#",
            b"#..###..#",
            b"#..##...#",
            b"#.......#",
            b".#.....#.",
            b"..#####..",
        ]),
    }
}

impl Glyph {
    /// Visible fallback for an unresolved icon-only action. Keep its accessible
    /// name, or show the original label when the host can display one.
    pub const MISSING: Self = Self::Question;

    /// (Action, left-to-right glyph, right-to-left glyph). Only actions that
    /// follow reading order switch sides. A literal arrow always points in
    /// its named direction, even when it shares a drawing with a back button.
    pub const READING_ORDER: &'static [(&'static str, Self, Self)] = &[
        ("back", Self::Left, Self::Right),
        ("forward", Self::Right, Self::Left),
        ("return", Self::ArrowLeft, Self::ArrowRight),
    ];

    /// Resolve a reading-order action or a literal ID. Use `unwrap_or(Glyph::MISSING)`
    /// for an icon-only button or retain the host's label when this returns None.
    pub fn for_action(action: &str, rtl: bool) -> Option<Self> {
        for &(name, ltr, mirrored) in Self::READING_ORDER {
            if action == name {
                return Some(if rtl { mirrored } else { ltr });
            }
        }
        Self::from_id(action)
    }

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
        assert_eq!(grids.len(), 96);
    }

    #[test]
    fn paired_actions_preserve_their_geometry() {
        for (left, right) in [
            (TrimStart, TrimEnd),
            (FirstFrame, LastFrame),
            (PreviousFrame, NextFrame),
            (PreviousCut, NextCut),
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
