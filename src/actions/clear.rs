//! `/skin clear`: the chosen skin comes off at once, whatever Mojang does; the player's own
//! follows when it is looked up.

use std::sync::Arc;

use super::{Target, finish, in_background, is_self, plan_for, put_on};
use crate::app::{App, lock};
use crate::logic::choose::Plan;
use crate::logic::skin::{self, SkinRef, Texture};
use crate::messages::{self, Actor};
use crate::retry;
use crate::skins::{Dressed, Source, Want};

/// A target whose own skin still has to be looked up.
struct Pending {
    target: Target,
    plan: Plan,
    shown: Option<Texture>,
}

pub fn start(app: &Arc<App>, actor: Actor, targets: Vec<Target>) {
    let turn = lock(&app.turns).take();
    let pending: Vec<Pending> = targets
        .into_iter()
        .filter_map(|target| take_off(app, actor, target, turn))
        .collect();
    if pending.is_empty() {
        finish(app, actor, true);
        return;
    }
    let skin = pending.iter().find_map(|p| p.plan.picked().cloned());
    in_background(app, actor, skin.as_ref(), move |app| {
        let mut all = true;
        for one in pending {
            if app.stop.is_set() {
                break;
            }
            all &= follow(app, actor, one, turn);
        }
        all
    });
}

/// Removes the choice and shows what is at hand without asking anyone.
fn take_off(app: &Arc<App>, actor: Actor, target: Target, turn: u64) -> Option<Pending> {
    let id = target.id.to_u128();
    {
        let mut turns = lock(&app.turns);
        if !turns.apply(id, turn) {
            return None;
        }
        app.skins.store.update(|d| d.clear(id));
    }
    let plan = plan_for(app, target.id, &target.name, None);
    let now = if plan == Plan::Keep {
        Dressed {
            texture: skin::textures_of(&app.original(id)),
            skin: Some(SkinRef::name(&target.name)),
            source: Source::Login,
            retry: None,
        }
    } else {
        app.skins.at_hand(&plan)
    };
    app.wears(id, now.skin, now.source);
    let (by_self, name) = (is_self(actor, &target), target.name.clone());
    put_on(
        app,
        target.id,
        now.texture.clone(),
        actor,
        turn,
        move || {
            if by_self {
                messages::tell(actor, "soulskins.cleared", &[]);
            } else {
                messages::tell(actor, "soulskins.cleared.other", &[&name]);
            }
        },
    );
    (!matches!(plan, Plan::Keep | Plan::Nothing)).then_some(Pending {
        target,
        plan,
        shown: now.texture,
    })
}

/// Puts the player's own skin on; whether it could be looked up.
fn follow(app: &Arc<App>, actor: Actor, pending: Pending, turn: u64) -> bool {
    let Pending {
        target,
        plan,
        shown,
    } = pending;
    let own = app.skins.dress(plan, Want::Command);
    if app.stop.is_set() {
        return false;
    }
    if let Some(error) = &own.retry {
        messages::skin_error(actor, &target.name, error);
        retry::later(app, target.id, target.name, turn);
        return false;
    }
    let id = target.id.to_u128();
    if !lock(&app.turns).apply(id, turn) {
        return true;
    }
    app.wears(id, own.skin, own.source);
    if own.texture != shown {
        put_on(app, target.id, own.texture, actor, turn, || {});
    }
    true
}
