//! Another look for players whose skin could not be fetched, after a login without an answer or
//! a cleared choice. It waits out outages and rate limits.

use std::sync::Arc;
use std::time::Duration;

use soulshale_plugin::prelude::*;

use crate::actions::{plan_for, put_on};
use crate::app::{App, lock};
use crate::logic::choose::Plan;
use crate::logic::gate;
use crate::messages::Actor;
use crate::skins::{SkinError, Want};

/// Looks before a player is left to `/skin update`.
const ATTEMPTS: u32 = 5;

/// What one player waits for.
struct Wait {
    player: Uuid,
    name: String,
    /// Changes asked for after this one win.
    turn: u64,
    attempts: u32,
}

/// Looks again once the services are asked again.
pub fn later(app: &Arc<App>, player: Uuid, name: String, turn: u64) {
    let wait = Wait {
        player,
        name,
        turn,
        attempts: ATTEMPTS,
    };
    schedule(app, wait, app.skins.closed_for());
}

fn schedule(app: &Arc<App>, wait: Wait, delay: Duration) {
    let chosen = app.skins.store.read(|d| d.chosen(wait.player.to_u128()));
    let worker = Arc::clone(app);
    let name = wait.name.clone();
    let job = move || attempt(&worker, wait);
    if app.pool(chosen.as_ref()).run_after(delay, job).is_err() && !app.stop.is_set() {
        soulshale_plugin::warn!("too many skins are waiting; {name} can use /skin update");
    }
}

fn attempt(app: &Arc<App>, mut wait: Wait) {
    let id = wait.player.to_u128();
    if lock(&app.sessions).get(id).is_none() {
        return;
    }
    let chosen = app.skins.store.read(|d| d.chosen(id));
    let plan = plan_for(app, wait.player, &wait.name, chosen);
    if plan == Plan::Keep {
        return;
    }
    let dressed = app.skins.dress(plan, Want::Retry);
    if app.stop.is_set() {
        return;
    }
    if let Some(error) = &dressed.retry {
        // A turn that only waits for the limit on unknown names is no failed attempt.
        if !matches!(error, SkinError::Deferred(_)) {
            wait.attempts -= 1;
        }
        if wait.attempts > 0 {
            let asked = match error {
                SkinError::RateLimited(pause) | SkinError::Deferred(pause) => Some(*pause),
                _ => None,
            };
            schedule(app, wait, gate::retry_delay(app.skins.closed_for(), asked));
        }
        return;
    }
    let Some(texture) = dressed.texture else {
        return;
    };
    if !lock(&app.turns).apply(id, wait.turn) {
        return;
    }
    app.wears(id, dressed.skin, dressed.source);
    let actor = Actor::Player(wait.player);
    let name = wait.name;
    put_on(
        app,
        wait.player,
        Some(texture),
        actor,
        wait.turn,
        move || {
            soulshale_plugin::info!("{name} now has its skin");
        },
    );
}
