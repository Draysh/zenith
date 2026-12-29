use crate::{Rect, rect};

/// Editor geometry in logical pixels for a large video, one tabbed inspector
/// and two visible audio lanes. Supply the available content rectangle after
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
    const GAP: f32 = 24.;
    const TOP: f32 = 72.;
    const TRACKS: f32 = 214.;
    const ASPECT: f32 = 16. / 9.;

    /// Returns None when the host needs a compact layout.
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

    /// Compact desktop chrome with room for up to three complete audio lanes.
    /// Additional lanes scroll without displacing more of the video.
    pub fn fit_tracks(bounds: Rect, tracks: u32) -> Option<Self> {
        Self::arrange(bounds, Some(tracks))
    }

    fn arrange(bounds: Rect, tracks: Option<u32>) -> Option<Self> {
        if bounds.w < Self::MIN_WIDTH
            || bounds.h < Self::MIN_HEIGHT
            || ![bounds.x, bounds.y, bounds.right(), bounds.bottom()]
                .iter()
                .all(|n| n.is_finite())
        {
            return None;
        }
        let (header, dock, spacing, margin, gap, max_sidebar) = match tracks {
            Some(n) => {
                // Transport, ruler, film, lane separation and bottom padding.
                let dock = 38. + 22. + 44. + 8. + 43. * n.clamp(1, 3) as f32 + 5.;
                (
                    44.,
                    dock,
                    8.,
                    (bounds.w / 96.).clamp(12., 24.).round(),
                    16.,
                    480.,
                )
            }
            None => (
                Self::TOP - (700. - bounds.h).clamp(0., 8.),
                Self::TRACKS,
                14.,
                32.,
                Self::GAP,
                320.,
            ),
        };
        let top = bounds.y + header;
        let row = bounds.bottom() - dock;
        let available = row - spacing - top;
        let width = (bounds.w - 2. * margin).min(available * Self::ASPECT + gap + max_sidebar);
        let left = bounds.x + (bounds.w - width) * 0.5;
        let w = (width - gap - 232.).min(available * Self::ASPECT);
        let h = (w / Self::ASPECT).min(available);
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
    fn three_tracks_fit_without_shrinking_the_desktop_picture() {
        for (w, h) in [(1280., 720.), (1280., 840.), (1920., 1080.), (2560., 1440.)] {
            let bounds = rect(0., 0., w, h);
            let plan = PlayerLayout::fit_tracks(bounds, 3).unwrap();
            assert!(plan.video.w >= PlayerLayout::fit(bounds).unwrap().video.w);
            assert!(plan.video.x <= 24.);
            assert_eq!(plan.video.y, 44.);
            assert_eq!(plan.timeline.h, 246.);
            assert_eq!(plan.timeline.bottom(), h);
            assert_eq!(PlayerLayout::fit_tracks(bounds, 8), Some(plan));
            assert!(PlayerLayout::fit_tracks(bounds, 2).unwrap().timeline.h < plan.timeline.h);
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
