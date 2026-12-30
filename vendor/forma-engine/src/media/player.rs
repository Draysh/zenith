use crate::{rect, Rect};
use std::ops::Range;

/// Editor geometry in logical pixels for a large video, one tabbed inspector
/// and a timeline. Supply the available content rectangle after
/// native window decorations. A smaller host can switch to its stacked layout.
///
/// The sidebar stays fixed when changing tabs. The transport is part of the
/// timeline header, so it never obscures the video. A 16:9 source needs no crop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerLayout {
    pub video: Rect,
    pub sidebar: Rect,
    pub timeline: Rect,
    pub transport: Rect,
}

impl PlayerLayout {
    pub const MIN_WIDTH: f32 = 992.;
    pub const MIN_HEIGHT: f32 = 640.;
    const ASPECT: f32 = 16. / 9.;
    const HEADER: f32 = 44.;
    const SPACING: f32 = 8.;
    // Transport, ruler, filmstrip, lane separation and bottom padding.
    const DOCK: f32 = 38. + 22. + 44. + 8. + 5.;
    const LANE: f32 = 37. + 6.;

    /// Standard layout with space for two audio lanes. Returns `None` when
    /// the host needs a smaller layout.
    ///
    /// ```
    /// use forma_engine::{media::PlayerLayout, rect};
    /// let editor = PlayerLayout::fit(rect(0., 0., 1280., 840.)).unwrap();
    /// assert_eq!(editor.video, rect(32., 72., 960., 540.));
    /// assert_eq!(editor.sidebar.x, 1016.);
    /// ```
    pub fn fit(bounds: Rect) -> Option<Self> {
        Self::arrange(bounds, None)
    }

    /// Compact desktop layout with space for one to three complete audio lanes.
    /// Extra tracks scroll without shrinking the picture. An empty recording
    /// reserves a single lane for the empty state.
    pub fn fit_tracks(bounds: Rect, tracks: u32) -> Option<Self> {
        Self::fit_track_window(bounds, tracks, 0, 3).map(|(layout, _)| layout)
    }

    /// Compact layout and the zero-based track indices to display. Clamp the
    /// first index to keep the last page full. Reduce the row count on short
    /// windows to leave at least 168 logical pixels for the picture.
    /// A zero row limit hides the audio lanes, including the empty state.
    ///
    /// ```
    /// use forma_engine::{media::PlayerLayout, rect};
    /// let bounds = rect(0., 0., 1280., 720.);
    /// let (layout, rows) = PlayerLayout::fit_track_window(bounds, 8, 7, 3).unwrap();
    /// assert_eq!(rows, 5..8);
    /// assert_eq!(layout.timeline.h, 246.);
    /// ```
    pub fn fit_track_window(
        bounds: Rect,
        tracks: u32,
        first: u32,
        max_rows: u32,
    ) -> Option<(Self, Range<u32>)> {
        let room = bounds.h - Self::HEADER - Self::SPACING - Self::DOCK - 168.;
        let capacity = max_rows.min((room / Self::LANE) as u32);
        let rows = capacity.min(tracks.max(1));
        let visible = rows.min(tracks);
        let start = first.min(tracks - visible);
        let plan = Self::arrange(bounds, Some(rows))?;
        Some((plan, start..start + visible))
    }

    fn arrange(bounds: Rect, compact_rows: Option<u32>) -> Option<Self> {
        if bounds.w < Self::MIN_WIDTH
            || bounds.h < Self::MIN_HEIGHT
            || ![bounds.x, bounds.y, bounds.right(), bounds.bottom()]
                .iter()
                .all(|n| n.is_finite())
        {
            return None;
        }
        let (top, dock, spacing, margin, gap, max_sidebar) = match compact_rows {
            Some(rows) => (
                bounds.y + Self::HEADER,
                Self::DOCK + Self::LANE * rows as f32,
                Self::SPACING,
                (bounds.w / 96.).clamp(12., 24.).round(),
                16.,
                480.,
            ),
            // Reclaim header padding on short displays before reducing the picture.
            None => (
                bounds.y + 72. - (700. - bounds.h).clamp(0., 8.),
                214.,
                14.,
                32.,
                24.,
                320.,
            ),
        };
        let row = bounds.bottom() - dock;
        let available = row - spacing - top;
        let width = (bounds.w - 2. * margin).min(available * Self::ASPECT + gap + max_sidebar);
        let left = bounds.x + (bounds.w - width) * 0.5;
        let w = (width - gap - 232.).min(available * Self::ASPECT);
        let h = w / Self::ASPECT;
        // Keep the compact top edge pixel-aligned despite division rounding.
        let h = if compact_rows.is_some() {
            h.min(available)
        } else {
            h
        };
        let video = rect(left, top + (available - h) * 0.5, w, h);
        let sidebar = rect(video.right() + gap, top, width - w - gap, available);
        let timeline = rect(left, row, width, dock);
        let bar = (width - 594.).min(510.);
        let transport = rect(timeline.cx() + 10. - bar * 0.5, row - 1., bar, 38.);
        Some(Self {
            video,
            sidebar,
            timeline,
            transport,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_dock_grows_only_until_three_rows() {
        let frame = rect(0., 0., 1280., 720.);
        for (tracks, height) in [(0, 160.), (1, 160.), (2, 203.), (3, 246.), (8, 246.)] {
            let plan = PlayerLayout::fit_tracks(frame, tracks).unwrap();
            assert_eq!(plan.timeline.h, height);
            assert_eq!(plan.timeline.bottom(), frame.bottom());
            assert_eq!(plan.sidebar.y, 44.);
            assert_eq!(plan.transport.y, plan.timeline.y - 1.);
        }
        let plan = PlayerLayout::fit_tracks(frame, 3).unwrap();
        assert_eq!(plan, PlayerLayout::fit_tracks(frame, 8).unwrap());
        assert_eq!(plan.timeline.y, 474.);
        assert!((plan.timeline.cx() - frame.cx()).abs() < 0.01);
        assert!((plan.sidebar.w - 480.).abs() < 0.01);
        assert!((plan.video.y - 44.).abs() < 0.01);
        assert!((plan.video.w - 750.22).abs() < 0.01);
        assert!((plan.video.h - 422.).abs() < 0.01);
        assert!((plan.sidebar.x - plan.video.right() - 16.).abs() < 0.01);
    }

    #[test]
    fn scrolling_and_expanding_keep_whole_rows_across_resizes() {
        for (width, height, picture_height) in [
            (992., 640., 342.),
            (1280., 676., 378.),
            (1280., 720., 422.),
            (1280., 840., 542.),
            (1920., 1080., 782.),
        ] {
            let frame = rect(12., 38., width, height);
            let (start, first) = PlayerLayout::fit_track_window(frame, 8, 0, 3).unwrap();
            let (end, last) = PlayerLayout::fit_track_window(frame, 8, 7, 3).unwrap();
            assert_eq!(first, 0..3);
            assert_eq!(last, 5..8);
            assert_eq!(start, end);
            assert_eq!(start, PlayerLayout::fit_tracks(frame, 8).unwrap());
            assert!((start.video.h - picture_height).abs() < 0.01);

            let (expanded, rows) = PlayerLayout::fit_track_window(frame, 8, 7, 8).unwrap();
            assert_eq!(rows, if height < 681. { 1..8 } else { 0..8 });
            assert_eq!(expanded.timeline.h, 117. + 43. * rows.len() as f32);
            assert_eq!(expanded.timeline.bottom(), frame.bottom());
            assert!(expanded.video.h >= 168.);
            assert!(expanded.video.bottom() <= expanded.timeline.y - 7.99);
            assert!((expanded.video.w / expanded.video.h - 16. / 9.).abs() < 0.001);
            assert!(expanded.transport.w > 0.);
        }
    }

    #[test]
    fn empty_hidden_and_out_of_range_tracks_are_safe() {
        let frame = rect(0., 0., 1280., 720.);
        let (empty, rows) = PlayerLayout::fit_track_window(frame, 0, 9, 3).unwrap();
        assert_eq!(rows, 0..0);
        assert_eq!(empty, PlayerLayout::fit_tracks(frame, 1).unwrap());
        let (hidden, rows) = PlayerLayout::fit_track_window(frame, 8, 0, 0).unwrap();
        assert!(rows.is_empty());
        assert_eq!(hidden.timeline.h, 117.);
        let max = u32::MAX;
        let (_, rows) = PlayerLayout::fit_track_window(frame, max, max, max).unwrap();
        assert_eq!(rows, max - 8..max);
        for invalid in [
            rect(0., 0., 991., 720.),
            rect(0., 0., 1280., 639.),
            rect(0., 0., 1280., f32::NAN),
            rect(f32::INFINITY, 0., 1280., 720.),
        ] {
            assert!(PlayerLayout::fit_tracks(invalid, 8).is_none());
        }
    }

    #[test]
    fn fit_uses_the_largest_uncropped_picture_and_respects_host_offsets() {
        for (w, h, available) in [
            (992., 640., 348.),
            (1280., 668., 376.),
            (1280., 696., 400.),
            (992., 700., 400.),
            (1280., 840., 540.),
            (1920., 1080., 780.),
            (3840., 2160., 1860.),
            (3440., 900., 600.),
        ] {
            let frame = rect(12., 38., w, h);
            let plan = PlayerLayout::fit(frame).unwrap();
            assert!((plan.video.w / plan.video.h - 16. / 9.).abs() < 0.001);
            assert!((plan.video.w - (w - 320.).min(available * 16. / 9.)).abs() < 0.01);
            assert!(
                plan.video.x >= frame.x + 31.99 && plan.sidebar.right() <= frame.right() - 31.99
            );
            assert!(plan.video.bottom() <= plan.timeline.y - 13.99);
            assert!((231.99..=320.01).contains(&plan.sidebar.w));
            assert_eq!(plan.timeline.bottom(), frame.bottom());
        }
        assert!(PlayerLayout::fit(rect(0., 0., 991., 840.)).is_none());
        assert!(PlayerLayout::fit(rect(0., 0., 1280., 639.)).is_none());
        assert!(PlayerLayout::fit(rect(0., 0., f32::NAN, 840.)).is_none());
    }
}
