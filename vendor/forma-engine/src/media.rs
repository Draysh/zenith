//! Frame-exact, host-independent media tools. All spans are half-open.
//! One frame index describes video, audio, filmstrip and playhead positions.
use crate::Id;
use std::collections::BTreeSet;
use std::ops::Range;
mod cards;
pub use cards::FAVORITE_STAR;
mod controls;
pub use controls::{media_action, play_button, timecode, ClipTile};
mod player;
pub use player::PlayerLayout;
mod timeline;
pub use timeline::{EditTrace, Timeline};

/// Only the ranges returned by visible need thumbnails or control registrations.
/// Selection is keyed by source ID and survives sorting and page changes.
#[derive(Default)]
pub struct ClipGrid {
    first: usize,
    anchor: Option<Id>,
    selected: BTreeSet<Id>,
}
impl ClipGrid {
    pub fn visible(&self, count: usize, capacity: usize) -> Range<usize> {
        let page = self
            .first
            .min(count.saturating_sub(1))
            .checked_div(capacity)
            .unwrap_or(0);
        let start = page * capacity;
        start..start.saturating_add(capacity).min(count)
    }
    pub fn page(&mut self, by: i32, count: usize, capacity: usize) {
        let start = self.visible(count, capacity).start;
        self.first = start
            .saturating_add_signed((by as isize).saturating_mul(capacity as isize))
            .min(count.saturating_sub(1));
    }
    pub fn reveal(&mut self, index: usize) {
        self.first = index
    }
    pub fn selected(&self) -> &BTreeSet<Id> {
        &self.selected
    }
    pub fn clear_selection(&mut self) {
        self.selected.clear();
        self.anchor = None;
    }
    pub fn retain_selection(&mut self, keep: impl Fn(Id) -> bool) {
        self.selected.retain(|id| keep(*id));
        self.anchor = self.anchor.filter(|id| keep(*id));
    }
    pub fn select(&mut self, order: &[Id], index: usize, extend: bool, toggle: bool) {
        let Some(&id) = order.get(index) else { return };
        if !toggle {
            self.selected.clear()
        }
        if extend {
            let a = self
                .anchor
                .and_then(|k| order.iter().position(|&i| i == k))
                .unwrap_or(index);
            self.selected.extend(&order[a.min(index)..=a.max(index)]);
            if self.anchor.is_none() {
                self.anchor = Some(id)
            }
        } else {
            self.anchor = Some(id);
            if !self.selected.insert(id) {
                self.selected.remove(&id);
            }
        }
    }
}

/// Non-destructive edits in integer source frames. Always retains a playable frame.
#[derive(Clone, PartialEq, Debug)]
pub struct Sequence {
    frames: u32,
    span: Range<u32>,
    splits: BTreeSet<u32>,
    omitted: Vec<Range<u32>>,
}
impl Sequence {
    pub fn new(frames: u32) -> Self {
        assert!(frames > 0);
        Self {
            frames,
            span: 0..frames,
            splits: Default::default(),
            omitted: Vec::new(),
        }
    }
    pub fn frames(&self) -> u32 {
        self.frames
    }
    pub fn span(&self) -> Range<u32> {
        self.span.clone()
    }
    pub fn splits(&self) -> &BTreeSet<u32> {
        &self.splits
    }
    pub fn omitted(&self) -> &[Range<u32>] {
        &self.omitted
    }
    pub fn contains(&self, frame: u32) -> bool {
        self.span.contains(&frame) && !self.omitted.iter().any(|r| r.contains(&frame))
    }
    pub fn runs(&self) -> Vec<Range<u32>> {
        let mut start = self.span.start;
        let mut result = Vec::new();
        for r in &self.omitted {
            if r.start >= self.span.end {
                break;
            }
            if start < r.start {
                result.push(start..r.start)
            }
            start = start.max(r.end);
        }
        if start < self.span.end {
            result.push(start..self.span.end)
        }
        result
    }
    pub fn len(&self) -> u32 {
        self.runs().iter().map(|r| r.end - r.start).sum()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn trim(&mut self, span: Range<u32>) -> bool {
        if span.start >= span.end || span.end > self.frames {
            return false;
        }
        let old = std::mem::replace(&mut self.span, span);
        if self.is_empty() {
            self.span = old;
            return false;
        }
        true
    }
    pub fn split(&mut self, frame: u32) -> bool {
        frame > 0 && self.contains(frame) && self.contains(frame - 1) && self.splits.insert(frame)
    }
    pub fn section(&self, frame: u32) -> Option<Range<u32>> {
        let mut run = self.runs().into_iter().find(|r| r.contains(&frame))?;
        if let Some(&s) = self.splits.range(..=frame).next_back() {
            run.start = run.start.max(s)
        }
        if let Some(&s) = self.splits.range(frame + 1..).next() {
            run.end = run.end.min(s)
        }
        Some(run)
    }
    pub fn remove(&mut self, frame: u32) -> bool {
        let Some(section) = self.section(frame) else {
            return false;
        };
        if section.end - section.start >= self.len() {
            return false;
        }
        self.omitted.push(section);
        self.omitted.sort_unstable_by_key(|r| r.start);
        true
    }
    /// Map a source frame to a gapless output frame. Gaps snap forward except at the end.
    pub fn output(&self, source: u32) -> u32 {
        self.runs()
            .into_iter()
            .map(|r| source.min(r.end).saturating_sub(r.start))
            .sum::<u32>()
            .min(self.len() - 1)
    }
    pub fn source(&self, mut output: u32) -> u32 {
        let runs = self.runs();
        for r in &runs {
            if output < r.end - r.start {
                return r.start + output;
            }
            output -= r.end - r.start;
        }
        runs.last().unwrap().end - 1
    }
}
/// Transport keeps fractional frames between ticks. Seeking is in source time.
#[derive(Default)]
pub struct Transport {
    pub playing: bool,
    pub looping: bool,
    frame: u32,
    phase: f64,
}
impl Transport {
    pub fn frame(&self) -> u32 {
        self.frame
    }
    pub fn seek(&mut self, seq: &Sequence, frame: u32) {
        self.frame = seq.source(seq.output(frame));
        self.phase = 0.;
    }
    pub fn step(&mut self, seq: &Sequence, delta: i32) {
        self.playing = false;
        self.frame = seq.source(seq.output(self.frame).saturating_add_signed(delta));
        self.phase = 0.
    }
    pub fn toggle(&mut self, seq: &Sequence) {
        self.playing = !self.playing;
        if self.playing && seq.output(self.frame) == seq.len() - 1 {
            self.seek(seq, 0)
        }
    }
    pub fn advance(&mut self, seq: &Sequence, fps: u32, seconds: f64) {
        if !self.playing || !seconds.is_finite() || seconds <= 0. {
            return;
        }
        self.phase += seconds * fps as f64;
        // Ticks such as 1/144 can land a few ulps before a frame boundary.
        // Carry the signed remainder so the tolerance never accumulates.
        let whole = (self.phase + 1e-9).floor();
        self.phase -= whole;
        let next = seq.output(self.frame) as f64 + whole;
        let n = seq.len() as f64;
        if !self.looping && next >= n {
            self.playing = false;
            self.phase = 0.
        }
        self.frame = seq.source(if self.looping {
            next % n
        } else {
            next.min(n - 1.)
        } as u32);
    }
}
/// Gain in percent. The default uses integer steps. Use `AudioTrack<f32>` for continuous gain. Muting preserves the gain and frame offset.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct AudioTrack<G = u16> {
    pub gain: G,
    pub muted: bool,
    pub solo: bool,
    pub offset: i32,
}
impl Default for AudioTrack {
    fn default() -> Self {
        Self {
            gain: 100,
            muted: false,
            solo: false,
            offset: 0,
        }
    }
}
impl<G: Copy + Into<f32>> AudioTrack<G> {
    pub fn with_gain<T>(self, gain: T) -> AudioTrack<T> {
        AudioTrack {
            gain,
            muted: self.muted,
            solo: self.solo,
            offset: self.offset,
        }
    }
    pub fn level(&self, solo_active: bool) -> f32 {
        if self.muted || (solo_active && !self.solo) {
            0.
        } else {
            self.gain.into() * 0.01
        }
    }
}
/// Mono PCM mix. Positive offsets delay a track, uncovered samples are silent.
/// For an integral number of samples per frame, e.g. 24 kHz at 24 fps.
pub fn mix_pcm<G: Copy + Into<f32>>(
    seq: &Sequence,
    samples_per_frame: usize,
    tracks: &[AudioTrack<G>],
    sources: &[Vec<f32>],
) -> Vec<f32> {
    let mut out = vec![0.; seq.len() as usize * samples_per_frame];
    let mut pos = 0;
    for run in seq.runs() {
        let len = (run.end - run.start) as usize * samples_per_frame;
        mix_block(
            &mut out[pos..pos + len],
            run.start,
            samples_per_frame,
            tracks,
            sources,
        );
        pos += len;
    }
    out
}

/// Render a contiguous source interval into caller-owned scratch space.
/// Used for frame metering and each retained run of the full mix.
pub fn mix_block<G: Copy + Into<f32>>(
    out: &mut [f32],
    first_frame: u32,
    samples_per_frame: usize,
    tracks: &[AudioTrack<G>],
    sources: &[Vec<f32>],
) {
    out.fill(0.);
    let solo = tracks.iter().any(|t| t.solo);
    for (t, src) in tracks.iter().zip(sources) {
        let gain = t.level(solo);
        if gain == 0. {
            continue;
        }
        let start = (i64::from(first_frame) - i64::from(t.offset)) * samples_per_frame as i64;
        let skip = (-start).max(0) as usize;
        if let (Some(dst), Some(input)) = (out.get_mut(skip..), src.get(start.max(0) as usize..)) {
            for (d, s) in dst.iter_mut().zip(input) {
                *d += *s * gain
            }
        }
    }
    for s in out {
        *s = s.clamp(-1., 1.)
    }
}
/// Peak envelope for drawing, sampled in equal-sized blocks.
pub fn peaks(samples: &[f32], block: usize) -> Vec<f32> {
    samples
        .chunks(block.max(1))
        .map(|chunk| chunk.iter().fold(0f32, |a, s| a.max(s.abs())))
        .collect()
}
