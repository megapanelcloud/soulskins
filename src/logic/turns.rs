//! The order of skin changes: one asked for earlier never replaces one asked for later, however
//! long its lookup took.

use std::collections::HashMap;

#[derive(Debug, Default)]
pub struct Turns {
    taken: u64,
    /// The turn whose skin each player wears.
    worn: HashMap<u128, u64>,
}

impl Turns {
    /// A number for a change that is being asked for now.
    pub fn take(&mut self) -> u64 {
        self.taken += 1;
        self.taken
    }

    /// Claims the player for this turn; `false` when a later one was applied already.
    pub fn apply(&mut self, player: u128, turn: u64) -> bool {
        let worn = self.worn.entry(player).or_default();
        let newer = turn >= *worn;
        if newer {
            *worn = turn;
        }
        newer
    }

    /// Whether this turn is still the one the player wears.
    pub fn holds(&self, player: u128, turn: u64) -> bool {
        self.worn.get(&player) == Some(&turn)
    }

    pub fn forget(&mut self, player: u128) {
        self.worn.remove(&player);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_later_change_beats_a_slow_earlier_one() {
        let mut turns = Turns::default();
        let (retry, command) = (turns.take(), turns.take());
        assert!(turns.apply(1, command));
        assert!(!turns.apply(1, retry));
        assert!(turns.holds(1, command));
        // The same change may apply a second time, and others are not affected.
        assert!(turns.apply(1, command));
        assert!(turns.apply(2, retry));
        turns.forget(1);
        assert!(!turns.holds(1, command));
    }
}
