//! When the router is asked: every [`Pace::every`] while a tile is live,
//! never while all are frozen.

use std::time::{Duration, SystemTime};

#[derive(Clone, Copy, Debug)]
pub struct Pace {
    pub every: Duration,
    /// Sooner after a failure: a phone that wakes has no network yet.
    pub retry: Duration,
}

/// The clock is the wall's: a monotonic one stands still while the phone
/// sleeps, and a reading from before would pass for a new one.
#[derive(Debug)]
pub struct Polls {
    pace: Pace,
    /// When the last answer came, and whether it was a reading.
    last: Option<(SystemTime, bool)>,
    asking: bool,
}

impl Polls {
    pub fn new(pace: Pace) -> Self {
        Self {
            pace,
            last: None,
            asking: false,
        }
    }

    pub fn asked(&mut self) {
        self.asking = true;
    }

    pub fn answered(&mut self, now: SystemTime, reading: bool) {
        self.asking = false;
        self.last = Some((now, reading));
    }

    /// How long until the router is asked next; `None` while nobody looks
    /// or an answer is still to come.
    pub fn next(&self, now: SystemTime, live: bool) -> Option<Duration> {
        if !live || self.asking {
            return None;
        }
        let Some((last, reading)) = self.last else {
            return Some(Duration::ZERO);
        };
        let wait = if reading {
            self.pace.every
        } else {
            self.pace.retry
        };
        // A clock set back says nothing about the reading: ask.
        let since = now.duration_since(last).unwrap_or(wait);
        Some(wait.saturating_sub(since))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PACE: Pace = Pace {
        every: Duration::from_secs(120),
        retry: Duration::from_secs(30),
    };

    fn at(seconds: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
    }

    #[test]
    fn asks_at_once_then_every_two_minutes_while_live() {
        let mut polls = Polls::new(PACE);
        assert_eq!(polls.next(at(0), true), Some(Duration::ZERO));
        polls.asked();
        assert_eq!(polls.next(at(1), true), None);
        polls.answered(at(1), true);
        assert_eq!(polls.next(at(1), true), Some(PACE.every));
        assert_eq!(polls.next(at(101), true), Some(Duration::from_secs(20)));
    }

    #[test]
    fn never_asks_while_frozen_and_at_once_when_live_after_long() {
        let mut polls = Polls::new(PACE);
        assert_eq!(polls.next(at(0), false), None);
        polls.asked();
        polls.answered(at(0), true);
        assert_eq!(polls.next(at(9000), false), None);
        assert_eq!(polls.next(at(9000), true), Some(Duration::ZERO));
    }

    #[test]
    fn a_failure_is_tried_again_sooner() {
        let mut polls = Polls::new(PACE);
        polls.asked();
        polls.answered(at(0), false);
        assert_eq!(polls.next(at(0), true), Some(PACE.retry));
    }

    #[test]
    fn a_clock_set_back_does_not_stop_it() {
        let mut polls = Polls::new(PACE);
        polls.asked();
        polls.answered(at(9000), true);
        assert_eq!(polls.next(at(10), true), Some(Duration::ZERO));
    }
}
