//! What the plugin keeps between restarts: each player's choice and looked-up skins.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::skin::{SkinRef, Texture};

/// Skins a player used before, offered in the menu.
const HISTORY: usize = 9;
/// Unreferenced cache entries are dropped after this many seconds.
const KEEP_SECONDS: u64 = 30 * 24 * 60 * 60;
/// Most looked-up skins kept, about 5 MB.
const CACHE_LIMIT: usize = 4000;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerData {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen: Option<SkinRef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub history: Vec<SkinRef>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cached {
    pub texture: Texture,
    /// Unix seconds of the lookup.
    pub fetched: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Data {
    /// By hyphenated or plain UUID text, as written by the plugin.
    #[serde(default)]
    players: HashMap<String, PlayerData>,
    /// By [`SkinRef::key`].
    #[serde(default)]
    skins: HashMap<String, Cached>,
}

fn player_key(player: u128) -> String {
    format!("{player:032x}")
}

impl Data {
    pub fn chosen(&self, player: u128) -> Option<SkinRef> {
        self.players.get(&player_key(player))?.chosen.clone()
    }

    pub fn history(&self, player: u128) -> Vec<SkinRef> {
        self.players
            .get(&player_key(player))
            .map(|p| p.history.clone())
            .unwrap_or_default()
    }

    /// Records the player's choice; `by_self` puts it first in its history.
    pub fn choose(&mut self, player: u128, skin: &SkinRef, by_self: bool) {
        let data = self.players.entry(player_key(player)).or_default();
        data.chosen = Some(skin.clone());
        if by_self {
            data.history.retain(|h| h.key() != skin.key());
            data.history.insert(0, skin.clone());
            data.history.truncate(HISTORY);
        }
    }

    pub fn clear(&mut self, player: u128) {
        if let Some(data) = self.players.get_mut(&player_key(player)) {
            data.chosen = None;
        }
    }

    pub fn skin(&self, skin: &SkinRef) -> Option<&Cached> {
        self.skins.get(&skin.key())
    }

    pub fn store(&mut self, skin: &SkinRef, texture: Texture, now: u64) {
        let key = skin.key();
        let cached = Cached {
            texture,
            fetched: now,
        };
        self.skins.insert(key.clone(), cached);
        if self.skins.len() > CACHE_LIMIT {
            // Room for a while, so that this does not run on every new skin.
            self.shrink(CACHE_LIMIT - CACHE_LIMIT / 10, &key);
        }
    }

    /// Drops skins until `keep` are left, never `newest`: unused ones first, then old entries of
    /// histories, then chosen names and last chosen images, which cost the most to fetch again.
    fn shrink(&mut self, keep: usize, newest: &str) {
        let excess = self.skins.len().saturating_sub(keep);
        let mut ranks: HashMap<String, u8> = HashMap::new();
        for player in self.players.values() {
            for skin in &player.history {
                let rank = ranks.entry(skin.key()).or_default();
                *rank = (*rank).max(1);
            }
            if let Some(chosen) = &player.chosen {
                let rank = 2 + u8::from(chosen.account().is_none());
                ranks.insert(chosen.key(), rank);
            }
        }
        let mut order: Vec<(u8, u64, String)> = self
            .skins
            .iter()
            .filter(|(key, _)| key.as_str() != newest)
            .map(|(key, c)| (ranks.get(key).copied().unwrap_or(0), c.fetched, key.clone()))
            .collect();
        order.sort_unstable();
        for (_, _, key) in order.into_iter().take(excess) {
            self.skins.remove(&key);
        }
    }

    /// Drops old cache entries no player chose or used.
    pub fn prune(&mut self, now: u64) {
        let used: HashSet<String> = self
            .players
            .values()
            .flat_map(|p| p.chosen.iter().chain(&p.history))
            .map(SkinRef::key)
            .collect();
        self.skins.retain(|key, cached| {
            used.contains(key) || now.saturating_sub(cached.fetched) < KEEP_SECONDS
        });
        if self.skins.len() > CACHE_LIMIT {
            self.shrink(CACHE_LIMIT, "");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texture() -> Texture {
        Texture {
            value: "v".into(),
            signature: None,
        }
    }

    #[test]
    fn choices_build_a_short_history() {
        let mut data = Data::default();
        for i in 0..12 {
            data.choose(1, &SkinRef::name(&format!("p{i}")), true);
        }
        data.choose(1, &SkinRef::name("P5"), true);
        let history = data.history(1);
        assert_eq!(history.len(), HISTORY);
        assert_eq!(history.first(), Some(&SkinRef::name("P5")));
        assert_eq!(history.iter().filter(|h| h.key() == "name:p5").count(), 1);
        data.choose(1, &SkinRef::name("admin"), false);
        assert_eq!(data.chosen(1), Some(SkinRef::name("admin")));
        assert_eq!(data.history(1), history);
        data.clear(1);
        assert_eq!(data.chosen(1), None);
    }

    #[test]
    fn pruning_keeps_used_and_fresh_skins() {
        let mut data = Data::default();
        let (used, old, fresh) = (SkinRef::name("a"), SkinRef::name("b"), SkinRef::name("c"));
        data.choose(1, &used, true);
        data.store(&used, texture(), 0);
        data.store(&old, texture(), 0);
        data.store(&fresh, texture(), KEEP_SECONDS);
        data.prune(KEEP_SECONDS + 1);
        assert!(data.skin(&used).is_some());
        assert!(data.skin(&old).is_none());
        assert!(data.skin(&fresh).is_some());
    }

    #[test]
    fn the_cache_is_limited_and_keeps_chosen_skins() {
        let mut data = Data::default();
        let chosen = SkinRef::name("chosen");
        data.choose(1, &chosen, true);
        data.store(&chosen, texture(), 0);
        for i in 1..=CACHE_LIMIT {
            data.store(&SkinRef::name(&format!("p{i}")), texture(), i as u64);
        }
        assert!(data.skins.len() <= CACHE_LIMIT);
        assert!(data.skin(&chosen).is_some());
        assert!(data.skin(&SkinRef::name("p1")).is_none());
        let newest = SkinRef::name(&format!("p{CACHE_LIMIT}"));
        assert!(data.skin(&newest).is_some());
    }

    #[test]
    fn survives_a_round_trip() {
        let mut data = Data::default();
        let url = SkinRef::Url {
            url: "https://a/b.png".into(),
            variant: None,
        };
        data.choose(7, &url, true);
        data.store(&url, texture(), 3);
        let json = serde_json::to_string(&data).unwrap();
        let back: Data = serde_json::from_str(&json).unwrap();
        assert_eq!(back.chosen(7), Some(url.clone()));
        assert_eq!(back.skin(&url).unwrap().fetched, 3);
    }
}
