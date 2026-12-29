//! Layout in logical pixels. Flexible tracks share the space left by fixed tracks.
use crate::{rect, Rect};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Density {
    Compact,
    #[default]
    Standard,
    Spacious,
}
impl Density {
    pub fn height(self) -> f32 {
        match self {
            Self::Compact => 36.,
            Self::Standard => 44.,
            Self::Spacious => 52.,
        }
    }
    pub fn gap(self) -> f32 {
        (self.height() - 24.) / 2.
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Track {
    Fixed(f32),
    Flex(f32),
}

#[derive(Clone, Copy, Debug)]
pub enum Align {
    Start,
    Center,
    End,
}

fn tracks<const N: usize>(width: f32, gap: f32, tracks: [Track; N]) -> [(f32, f32); N] {
    let count = N.saturating_sub(1) as f32;
    let gap = gap.max(0.).min(width.max(0.) / count.max(1.));
    let available = (width - gap * count).max(0.);
    let (mut fixed, mut weight) = (0., 0.);
    for t in tracks {
        match t {
            Track::Fixed(x) => fixed += x.max(0.),
            Track::Flex(x) => weight += x.max(0.),
        }
    }
    let mut start = 0.;
    tracks.map(|t| {
        let size = match t {
            Track::Fixed(w) => w.max(0.) * (available / fixed.max(f32::EPSILON)).min(1.),
            Track::Flex(w) => w.max(0.) * (available - fixed).max(0.) / weight.max(f32::EPSILON),
        };
        let pos = start;
        start += size + gap;
        (pos, size)
    })
}
impl Rect {
    /// Fixed tracks shrink proportionally if the parent is too small.
    pub fn row<const N: usize>(self, gap: f32, spec: [Track; N]) -> [Self; N] {
        tracks(self.w, gap, spec).map(|(x, w)| rect(self.x + x, self.y, w, self.h.max(0.)))
    }
    pub fn stack<const N: usize>(self, gap: f32, spec: [Track; N]) -> [Self; N] {
        tracks(self.h, gap, spec).map(|(y, h)| rect(self.x, self.y + y, self.w.max(0.), h))
    }
    pub fn grid<const R: usize, const C: usize>(
        self,
        gap: f32,
        rows: [Track; R],
        cols: [Track; C],
    ) -> [[Self; C]; R] {
        self.stack(gap, rows).map(|r| r.row(gap, cols))
    }
    pub fn aligned(self, w: f32, h: f32, horizontal: Align, vertical: Align) -> Self {
        let at = |length: f32, a: Align| match a {
            Align::Start => 0.,
            Align::Center => length / 2.,
            Align::End => length,
        };
        let w = w.min(self.w).max(0.);
        let h = h.min(self.h).max(0.);
        rect(
            self.x + at(self.w - w, horizontal),
            self.y + at(self.h - h, vertical),
            w,
            h,
        )
    }
    pub fn intersection(self, b: Self) -> Self {
        let x = self.x.max(b.x);
        let y = self.y.max(b.y);
        rect(
            x,
            y,
            (self.right().min(b.right()) - x).max(0.),
            (self.bottom().min(b.bottom()) - y).max(0.),
        )
    }
}
