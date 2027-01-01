//! Play sessions: the clips of one game saved in one sitting. Nothing about
//! a session is stored. It follows from when clips were saved, so clips
//! from before sessions existed have theirs too, and moving or deleting a
//! clip can never leave one behind.

use super::Clip;

/// This long without a clip of a game ends its session. Long enough for a
/// quiet hour and a meal in the middle of an evening, short enough that the
/// next day is a session of its own.
pub const QUIET_SECS: i64 = 3 * 60 * 60;

/// One sitting with one game, its clips in the order they happened.
#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    pub game: String,
    pub clips: Vec<Clip>,
}

impl Session {
    pub fn ended(&self) -> i64 {
        self.clips.last().map_or(0, |c| c.saved_at)
    }

    /// From what the first clip shows to the moment the last was saved.
    pub fn span(&self) -> f64 {
        self.clips.first().map_or(0.0, |c| (self.ended() - c.saved_at) as f64 + c.seconds)
    }
}

/// The sessions `clips` belong to, the one that ended last first. Switching
/// to another game and back does not cut a session in two.
pub fn sessions(mut clips: Vec<Clip>) -> Vec<Session> {
    clips.sort_by_key(|c| (c.saved_at, c.id));
    let mut all: Vec<Session> = Vec::new();
    // Where each game's latest session is in `all`.
    let mut open: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for clip in clips {
        match open.get(&clip.game) {
            Some(&at) if clip.saved_at - all[at].ended() <= QUIET_SECS => all[at].clips.push(clip),
            _ => {
                open.insert(clip.game.clone(), all.len());
                all.push(Session { game: clip.game.clone(), clips: vec![clip] });
            }
        }
    }
    all.sort_by_key(|s| std::cmp::Reverse(s.ended()));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(id: i64, game: &str, saved_at: i64) -> Clip {
        Clip {
            id,
            path: format!("/clips/{game}/{id}.mp4").into(),
            game: game.into(),
            title: String::new(),
            saved_at,
            seconds: 60.0,
            width: 1920,
            height: 1080,
            fps: 60.0,
            bytes: 1,
            favorite: false,
            tracks: Vec::new(),
            edit: None,
            tags: Vec::new(),
            notes: String::new(),
        }
    }
    fn ids(s: &Session) -> Vec<i64> {
        s.clips.iter().map(|c| c.id).collect()
    }

    #[test]
    fn an_evening_is_one_session_in_the_order_it_happened() {
        // Newest first, the way the library lists them.
        let hour = 3600;
        let found = sessions(vec![clip(3, "REPO", 3 * hour), clip(2, "REPO", hour), clip(1, "REPO", 0)]);
        assert_eq!(found.len(), 1);
        assert_eq!(ids(&found[0]), [1, 2, 3]);
        assert_eq!(found[0].span(), 3.0 * 3600.0 + 60.0);
    }

    #[test]
    fn a_long_quiet_ends_it_and_the_latest_comes_first() {
        let found = sessions(vec![clip(1, "REPO", 0), clip(2, "REPO", QUIET_SECS), clip(3, "REPO", 2 * QUIET_SECS + 1)]);
        assert_eq!(found.iter().map(ids).collect::<Vec<_>>(), [vec![3], vec![1, 2]]);
    }

    #[test]
    fn another_game_in_between_has_its_own_and_cuts_nothing() {
        let found = sessions(vec![clip(1, "REPO", 0), clip(2, "Arena", 600), clip(3, "REPO", 1200)]);
        assert_eq!(found.iter().map(|s| s.game.as_str()).collect::<Vec<_>>(), ["REPO", "Arena"]);
        assert_eq!(ids(&found[0]), [1, 3]);
    }

    #[test]
    fn no_clips_is_no_session() {
        assert!(sessions(Vec::new()).is_empty());
    }
}
