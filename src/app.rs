//! The state every part shares.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::config::Settings;
use crate::logic::choose::Rules;
use crate::logic::cooldown::Cooldowns;
use crate::logic::sessions::Sessions;
use crate::logic::skin::SkinRef;
use crate::logic::turns::Turns;
use crate::menus::picker::Open;
use crate::skins::{Skins, Source};
use crate::workers::{Pool, Stop};

/// Changed data is written this often, so that many lookups cause one write.
const SAVE_EVERY: Duration = Duration::from_secs(30);
/// The longest the server's shutdown waits for running jobs; it saves its worlds only after.
const STOP_WAIT: Duration = Duration::from_secs(2);

/// What is known about an online player; gone when it leaves.
#[derive(Debug)]
pub struct Session {
    /// The profile properties it logged in with.
    pub original: String,
    pub skin: Option<SkinRef>,
    pub source: Source,
    /// The login could not fetch the skin; try again once it has joined.
    pub retry: bool,
}

pub struct App {
    pub settings: Settings,
    pub rules: Rules,
    pub skins: Skins,
    pub cooldowns: Mutex<Cooldowns>,
    /// By player UUID.
    pub sessions: Mutex<Sessions<Session>>,
    pub turns: Mutex<Turns>,
    pub menus: Mutex<HashMap<u128, Open>>,
    /// Look up accounts.
    pub names: Pool,
    /// Wait for `MineSkin`, which takes long and must not hold back account names.
    pub images: Pool,
    /// Writes `data.json`.
    pub saver: Pool,
    pub stop: Arc<Stop>,
}

/// Locks a mutex; never hold one while calling into the server.
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl App {
    /// The threads for a lookup that involves this skin.
    pub fn pool(&self, skin: Option<&SkinRef>) -> &Pool {
        if skin.is_some_and(|s| self.skins.needs_generation(s)) {
            &self.images
        } else {
            &self.names
        }
    }

    /// Notes what a player wears now.
    pub fn wears(&self, player: u128, skin: Option<SkinRef>, source: Source) {
        if let Some(session) = lock(&self.sessions).get_mut(player) {
            session.skin = skin;
            session.source = source;
        }
    }

    /// The properties the player logged in with; empty when the plugin did not see the login.
    pub fn original(&self, player: u128) -> String {
        lock(&self.sessions)
            .get(player)
            .map(|s| s.original.clone())
            .unwrap_or_default()
    }

    /// Ends the threads and writes what is left.
    pub fn shut_down(&self) {
        self.stop.set();
        let pools = [&self.names, &self.images, &self.saver];
        for pool in pools {
            pool.close();
        }
        let deadline = Instant::now() + STOP_WAIT;
        let left: usize = pools.iter().map(|p| p.join_until(deadline)).sum();
        if left > 0 {
            soulshale_plugin::info!("not waiting for {left} lookups that are still running");
        }
        self.save();
    }

    fn save(&self) {
        if let Err(e) = self.skins.store.save() {
            soulshale_plugin::warn!("could not write data.json: {e}");
        }
    }
}

/// Writes changed data every so often until the plugin shuts down.
pub fn save_regularly(app: &Arc<App>) {
    let copy = Arc::clone(app);
    // Refused only when the plugin shuts down, which saves by itself.
    let _ = app.saver.run_after(SAVE_EVERY, move || {
        copy.save();
        save_regularly(&copy);
    });
}
