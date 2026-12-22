//! Is the playback page still alive? Flashback's `lib/watchdog.js`: pure, so
//! the clock comes from outside.

use std::time::{Duration, Instant};

#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    Ok,
    /// Silent for the warning time; said once.
    Warn,
    /// Silent for the restart time; said once.
    Restart,
    Recovered,
}

pub struct Watchdog {
    last: Instant,
    level: u8,
}

impl Watchdog {
    pub fn new(now: Instant) -> Self {
        Self {
            last: now,
            level: 0,
        }
    }
    pub fn beat(&mut self, now: Instant) {
        self.last = now;
    }
    /// `restart`: `None` never restarts.
    pub fn check(&mut self, now: Instant, warn: Duration, restart: Option<Duration>) -> Verdict {
        let gap = now.saturating_duration_since(self.last);
        if gap < warn {
            return if std::mem::take(&mut self.level) > 0 {
                Verdict::Recovered
            } else {
                Verdict::Ok
            };
        }
        if restart.is_some_and(|r| gap >= r) && self.level < 2 {
            self.level = 2;
            return Verdict::Restart;
        }
        if self.level < 1 {
            self.level = 1;
            return Verdict::Warn;
        }
        Verdict::Ok
    }
}

/// More than three crashes in a minute: loading the page again will not help.
#[derive(Default)]
pub struct CrashLoop(Vec<Instant>);

impl CrashLoop {
    /// Counts a crash; true when it is one too many.
    pub fn hit(&mut self, now: Instant) -> bool {
        self.0
            .retain(|t| now.saturating_duration_since(*t) < Duration::from_secs(60));
        self.0.push(now);
        self.0.len() > 3
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warns_once_restarts_once_and_recovers() {
        let t = Instant::now();
        let at = |s: u64| t + Duration::from_secs(s);
        let (warn, restart) = (Duration::from_secs(3), Some(Duration::from_secs(10)));
        let mut w = Watchdog::new(t);
        assert_eq!(w.check(at(2), warn, restart), Verdict::Ok);
        assert_eq!(w.check(at(3), warn, restart), Verdict::Warn);
        assert_eq!(w.check(at(4), warn, restart), Verdict::Ok);
        assert_eq!(w.check(at(10), warn, restart), Verdict::Restart);
        assert_eq!(w.check(at(11), warn, restart), Verdict::Ok);
        w.beat(at(12));
        assert_eq!(w.check(at(12), warn, restart), Verdict::Recovered);
        assert_eq!(w.check(at(100), warn, None), Verdict::Warn);
        assert_eq!(w.check(at(900), warn, None), Verdict::Ok);
    }

    #[test]
    fn the_fourth_crash_in_a_minute_is_one_too_many() {
        let t = Instant::now();
        let at = |s: u64| t + Duration::from_secs(s);
        let mut c = CrashLoop::default();
        assert!(!c.hit(at(0)) && !c.hit(at(1)) && !c.hit(at(2)));
        assert!(c.hit(at(3)));
        assert!(!c.hit(at(200)));
    }
}
