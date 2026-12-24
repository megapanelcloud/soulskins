//! Who is online, by UUID. A login is only announced until the player joins: the server removes
//! an older connection of the same player in between, and a login it refuses never ends with a
//! leave.

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// A login that has not joined by now never will; resource packs can make joining slow.
const ANNOUNCED_FOR: Duration = Duration::from_secs(600);

#[derive(Debug)]
pub struct Sessions<T> {
    announced: HashMap<u128, (Instant, T)>,
    online: HashMap<u128, T>,
}

impl<T> Default for Sessions<T> {
    fn default() -> Self {
        Sessions {
            announced: HashMap::new(),
            online: HashMap::new(),
        }
    }
}

impl<T> Sessions<T> {
    /// A player is logging in; an older session of it stays until it leaves.
    pub fn announce(&mut self, player: u128, now: Instant, session: T) {
        self.announced
            .retain(|_, (at, _)| now.saturating_duration_since(*at) < ANNOUNCED_FOR);
        self.announced.insert(player, (now, session));
    }

    /// The announced login becomes the player's session.
    pub fn join(&mut self, player: u128) -> Option<&mut T> {
        let (_, session) = self.announced.remove(&player)?;
        self.online.insert(player, session);
        self.online.get_mut(&player)
    }

    /// Ends the session of the leaving connection; an announced login is another one.
    pub fn leave(&mut self, player: u128) {
        self.online.remove(&player);
    }

    pub fn get(&self, player: u128) -> Option<&T> {
        self.online.get(&player)
    }

    pub fn get_mut(&mut self, player: u128) -> Option<&mut T> {
        self.online.get_mut(&player)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_login_survives_the_leave_of_the_first() {
        let mut sessions = Sessions::default();
        let now = Instant::now();
        sessions.announce(1, now, "old");
        assert_eq!(sessions.get(1), None);
        assert_eq!(sessions.join(1), Some(&mut "old"));
        sessions.announce(1, now, "new");
        assert_eq!(sessions.get(1), Some(&"old"));
        sessions.leave(1);
        assert_eq!(sessions.join(1), Some(&mut "new"));
        assert_eq!(sessions.get(1), Some(&"new"));
    }

    #[test]
    fn refused_logins_are_dropped_after_a_while() {
        let mut sessions = Sessions::default();
        let now = Instant::now();
        sessions.announce(1, now, "refused");
        sessions.announce(2, now + ANNOUNCED_FOR, "next");
        assert_eq!(sessions.join(1), None);
        assert!(sessions.join(2).is_some());
    }
}
