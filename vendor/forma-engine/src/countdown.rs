//! A countdown driven by the host's monotonic clock, independent of frame rate.
#[derive(Clone, Debug)]
pub struct Countdown {
    duration: u32,
    now: f64,
    deadline: Option<f64>,
    remaining: f64,
}
impl Countdown {
    pub fn new(seconds: u32) -> Self {
        Self {
            duration: seconds,
            now: 0.,
            deadline: None,
            remaining: seconds as f64,
        }
    }
    /// Supply seconds on the same timeline before handling input or painting.
    /// Returns true once when a running timer crosses zero.
    pub fn sync(&mut self, now: f64) -> bool {
        if !now.is_finite() || now < self.now {
            return false;
        }
        self.now = now;
        if let Some(end) = self.deadline {
            self.remaining = (end - now).max(0.);
            if self.remaining == 0. {
                self.deadline = None;
                return true;
            }
        }
        false
    }
    pub fn duration(&self) -> u32 {
        self.duration
    }
    pub fn seconds_left(&self) -> u32 {
        self.remaining.ceil() as u32
    }
    pub fn running(&self) -> bool {
        self.deadline.is_some()
    }
    pub fn progress(&self) -> f32 {
        1. - (self.remaining / self.duration.max(1) as f64) as f32
    }
    /// Time until the next display change, or None while stationary.
    pub fn next_tick(&self) -> Option<f32> {
        self.deadline
            .map(|_| (1. + self.remaining - self.remaining.ceil()) as f32)
    }
    pub fn start(&mut self) {
        if self.remaining == 0. {
            self.remaining = self.duration as f64
        }
        if self.remaining > 0. && !self.running() {
            self.deadline = Some(self.now + self.remaining)
        }
    }
    pub fn pause(&mut self) {
        self.deadline = None
    }
    pub fn reset(&mut self, seconds: u32) {
        self.pause();
        self.duration = seconds;
        self.remaining = seconds as f64;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pause_and_late_wakes_keep_fractional_seconds() {
        let mut c = Countdown::new(60);
        c.sync(100.);
        c.start();
        assert_eq!(c.next_tick(), Some(1.));
        c.sync(107.25);
        c.pause();
        c.sync(400.);
        c.start();
        c.sync(398.);
        assert_eq!(c.seconds_left(), 53);
        assert_eq!(c.next_tick(), Some(0.75));
        assert!(c.sync(500.));
        assert!(!c.sync(501.));
        assert_eq!(c.seconds_left(), 0);
        assert_eq!(c.next_tick(), None);
        c.start();
        assert_eq!(c.seconds_left(), 60);
        c.reset(0);
        c.start();
        assert!(!c.running());
    }
}
