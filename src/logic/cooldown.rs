//! The wait between skin changes; one change of a player runs at a time.

use std::collections::HashMap;
use std::time::{Duration, Instant};

#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The last change still runs.
    Busy,
    /// Seconds left, rounded up.
    Wait(u64),
}

#[derive(Debug, Default)]
pub struct Cooldowns {
    /// When each player may change again; `None` while a change runs.
    players: HashMap<u128, Option<Instant>>,
}

impl Cooldowns {
    /// Starts a change. `bypass` skips the wait, not the running one.
    pub fn begin(&mut self, player: u128, now: Instant, bypass: bool) -> Result<(), Refusal> {
        match self.players.get(&player) {
            Some(None) => return Err(Refusal::Busy),
            Some(Some(ready)) if !bypass && *ready > now => {
                let left = ready.duration_since(now);
                return Err(Refusal::Wait(
                    left.as_secs() + u64::from(left.subsec_nanos() > 0),
                ));
            }
            _ => {}
        }
        self.players.insert(player, None);
        Ok(())
    }

    /// Ends the running change; the next one waits `wait`.
    pub fn finish(&mut self, player: u128, now: Instant, wait: Duration) {
        self.players
            .retain(|_, ready| ready.is_none_or(|r| r > now));
        if wait.is_zero() {
            self.players.remove(&player);
        } else {
            self.players.insert(player, Some(now + wait));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_blocks_until_it_ends_and_the_wait_passed() {
        let mut cooldowns = Cooldowns::default();
        let now = Instant::now();
        assert_eq!(cooldowns.begin(1, now, false), Ok(()));
        assert_eq!(cooldowns.begin(1, now, true), Err(Refusal::Busy));
        cooldowns.finish(1, now, Duration::from_secs(30));
        let soon = now + Duration::from_millis(500);
        assert_eq!(cooldowns.begin(1, soon, false), Err(Refusal::Wait(30)));
        assert_eq!(cooldowns.begin(2, soon, false), Ok(()));
        assert_eq!(cooldowns.begin(1, soon, true), Ok(()));
        cooldowns.finish(1, soon, Duration::ZERO);
        assert_eq!(cooldowns.begin(1, soon, false), Ok(()));
    }
}
