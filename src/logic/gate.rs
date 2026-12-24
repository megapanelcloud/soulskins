//! Keeps requests away from a service that asked for a pause or does not answer, so logins do
//! not wait for it one after another, and limits what unknown names can make the plugin ask.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How long logins stop asking after a request failed.
const OUTAGE_PAUSE: Duration = Duration::from_secs(30);
/// The longest pause a service can ask for; its answers are not to be trusted further.
const LONGEST_PAUSE: Duration = Duration::from_secs(600);
/// Automatic lookups of names without a cached skin per [`UNKNOWN_WINDOW`]. Anyone can log in
/// with made-up names, which would otherwise use up what Mojang allows the server.
const UNKNOWN_LIMIT: usize = 30;
const UNKNOWN_WINDOW: Duration = Duration::from_secs(60);

pub fn cap_pause(pause: Duration) -> Duration {
    pause.min(LONGEST_PAUSE)
}

/// When to look again after a failed lookup: once requests are open, else after the pause the
/// failure asked for.
pub fn retry_delay(closed_for: Duration, asked: Option<Duration>) -> Duration {
    if closed_for.is_zero() {
        cap_pause(asked.unwrap_or(OUTAGE_PAUSE))
    } else {
        closed_for
    }
}

#[derive(Debug, Default)]
pub struct Gate {
    limited_until: Option<Instant>,
    down_until: Option<Instant>,
    unknown: VecDeque<Instant>,
}

fn remaining(until: Option<Instant>, now: Instant) -> Option<Duration> {
    until
        .and_then(|u| u.checked_duration_since(now))
        .filter(|d| !d.is_zero())
}

impl Gate {
    pub fn rate_limited(&mut self, now: Instant, pause: Duration) {
        self.limited_until = now.checked_add(cap_pause(pause));
    }

    pub fn failed(&mut self, now: Instant) {
        self.down_until = Some(now + OUTAGE_PAUSE);
    }

    pub fn succeeded(&mut self) {
        self.down_until = None;
    }

    /// Counts an automatic lookup of an unknown name; how long to wait when there were too many.
    pub fn unknown_name(&mut self, now: Instant) -> Result<(), Duration> {
        let age = |at: &Instant| now.saturating_duration_since(*at);
        while self
            .unknown
            .front()
            .is_some_and(|at| age(at) >= UNKNOWN_WINDOW)
        {
            self.unknown.pop_front();
        }
        match self.unknown.front() {
            Some(oldest) if self.unknown.len() >= UNKNOWN_LIMIT => {
                Err(UNKNOWN_WINDOW.saturating_sub(age(oldest)))
            }
            _ => {
                self.unknown.push_back(now);
                Ok(())
            }
        }
    }

    /// The pause the service asked for; no request at all before it ends.
    pub fn limit_left(&self, now: Instant) -> Option<Duration> {
        remaining(self.limited_until, now)
    }

    /// How long until logins ask again.
    pub fn closed_for(&self, now: Instant) -> Duration {
        let down = remaining(self.down_until, now);
        self.limit_left(now).max(down).unwrap_or_default()
    }

    /// Whether a login may wait for the service. Commands still try during an outage.
    pub fn open_for_login(&self, now: Instant) -> bool {
        self.closed_for(now).is_zero()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outages_stop_logins_and_limits_stop_everything() {
        let mut gate = Gate::default();
        let now = Instant::now();
        assert!(gate.open_for_login(now));
        gate.failed(now);
        assert!(!gate.open_for_login(now));
        assert_eq!(gate.limit_left(now), None);
        assert!(gate.open_for_login(now + OUTAGE_PAUSE));
        gate.succeeded();
        assert!(gate.open_for_login(now));
        gate.rate_limited(now, Duration::from_secs(60));
        assert_eq!(gate.limit_left(now), Some(Duration::from_secs(60)));
        assert!(!gate.open_for_login(now + Duration::from_secs(59)));
        assert!(gate.open_for_login(now + Duration::from_secs(61)));
    }

    #[test]
    fn unknown_names_are_limited_per_window() {
        let mut gate = Gate::default();
        let now = Instant::now();
        for _ in 0..UNKNOWN_LIMIT {
            assert_eq!(gate.unknown_name(now), Ok(()));
        }
        let later = now + Duration::from_secs(20);
        assert_eq!(gate.unknown_name(later), Err(Duration::from_secs(40)));
        // Refused ones do not count, and the limit leaves commands and logins open.
        assert!(gate.open_for_login(later));
        assert_eq!(gate.unknown_name(now + UNKNOWN_WINDOW), Ok(()));
    }

    #[test]
    fn absurd_pauses_are_cut_short() {
        let mut gate = Gate::default();
        let now = Instant::now();
        gate.rate_limited(now, Duration::from_secs(u64::MAX));
        assert_eq!(gate.closed_for(now), LONGEST_PAUSE);
    }

    #[test]
    fn a_retry_waits_until_requests_are_open() {
        let half = Duration::from_secs(12);
        assert_eq!(retry_delay(half, Some(Duration::from_secs(1))), half);
        assert_eq!(retry_delay(Duration::ZERO, None), OUTAGE_PAUSE);
        let huge = Some(Duration::from_secs(u64::MAX));
        assert_eq!(retry_delay(Duration::ZERO, huge), LONGEST_PAUSE);
    }
}
