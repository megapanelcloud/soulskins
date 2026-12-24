//! Changing what players wear: checks on the command's thread, lookups on the plugin's threads
//! and the change itself on the player's owner.

mod apply;
mod clear;
mod update;
mod wear;

use std::sync::Arc;
use std::time::{Duration, Instant};

use soulshale_plugin::prelude::*;

pub use apply::put_on;

use crate::app::{App, lock};
use crate::logic::choose::{self, Plan};
use crate::logic::input;
use crate::logic::skin::{self, SkinRef};
use crate::messages::{self, Actor};
use crate::permissions;

#[derive(Clone, Debug)]
pub struct Target {
    pub id: Uuid,
    pub name: String,
}

#[derive(Clone, Debug)]
pub enum Change {
    Wear(SkinRef),
    Clear,
    Update,
}

fn has(actor: Actor, node: &str) -> bool {
    match actor {
        Actor::Console => true,
        Actor::Player(id) => Player::new(id).has_permission(node).unwrap_or(false),
    }
}

/// Why the actor may not choose this skin, as a text key.
pub fn forbidden(app: &App, actor: Actor, skin: &SkinRef) -> Option<&'static str> {
    let rules = &app.settings.restrictions;
    match skin {
        SkinRef::Name { name } => (rules.disabled_enabled
            && input::name_disabled(name, &rules.disabled)
            && !has(actor, permissions::BYPASS_DISABLED))
        .then_some("soulskins.error.disabled"),
        SkinRef::Url { url, .. } => {
            if !has(actor, permissions::SET_URL) {
                Some("soulskins.error.permission")
            } else if rules.urls_enabled && !input::url_allowed(url, &rules.urls) {
                Some("soulskins.error.url-not-allowed")
            } else if !app.skins.mineskin.enabled() && app.skins.cached(skin).is_none() {
                Some("soulskins.error.url-off")
            } else {
                None
            }
        }
    }
}

/// Starts a change for the targets; called on an owner, returns at once.
pub fn start(app: &Arc<App>, actor: Actor, targets: Vec<Target>, change: Change) -> Result<()> {
    if targets.is_empty() {
        messages::tell(actor, "soulskins.error.no-target", &[]);
        return Ok(());
    }
    if let Change::Wear(skin) = &change
        && let Some(key) = forbidden(app, actor, skin)
    {
        messages::tell(actor, key, &[]);
        return Ok(());
    }
    if let Actor::Player(id) = actor {
        let bypass = has(actor, permissions::BYPASS_COOLDOWN);
        let begun = lock(&app.cooldowns).begin(id.to_u128(), Instant::now(), bypass);
        if let Err(refusal) = begun {
            messages::refusal(actor, &refusal);
            return Ok(());
        }
    }
    match change {
        Change::Wear(skin) => wear::start(app, actor, targets, skin),
        Change::Clear => clear::start(app, actor, targets),
        Change::Update => update::start(app, actor, targets),
    }
    Ok(())
}

/// Ends the actor's running change; how long the next one waits depends on the outcome.
fn finish(app: &App, actor: Actor, done: bool) {
    if let Actor::Player(id) = actor {
        let cooldowns = &app.settings.cooldowns;
        let wait = if done {
            cooldowns.skin_change
        } else {
            cooldowns.skin_error
        };
        let wait = Duration::from_secs(wait);
        lock(&app.cooldowns).finish(id.to_u128(), Instant::now(), wait);
    }
}

/// Runs `work` on the plugin's threads for this skin and ends the change with its outcome.
fn in_background(
    app: &Arc<App>,
    actor: Actor,
    skin: Option<&SkinRef>,
    work: impl FnOnce(&Arc<App>) -> bool + Send + 'static,
) {
    let worker = Arc::clone(app);
    let job = move || {
        let done = work(&worker);
        finish(&worker, actor, done);
    };
    if app.pool(skin).run(job).is_err() {
        messages::tell(actor, "soulskins.error.queue-full", &[]);
        finish(app, actor, false);
    }
}

/// What the player wears with `chosen` as its choice.
pub fn plan_for(app: &App, player: Uuid, name: &str, chosen: Option<SkinRef>) -> Plan {
    let id = player.to_u128();
    let has_skin = skin::textures_of(&app.original(id)).is_some();
    choose::plan(chosen, name, id, has_skin, &app.rules)
}

fn is_self(actor: Actor, target: &Target) -> bool {
    matches!(actor, Actor::Player(id) if id.to_u128() == target.id.to_u128())
}
