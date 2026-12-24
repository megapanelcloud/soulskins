//! `/skin <name>` and `/skin url`: look the skin up, then choose and put it on.

use std::sync::Arc;

use super::{Target, finish, in_background, is_self, put_on};
use crate::app::{App, lock};
use crate::logic::skin::SkinRef;
use crate::messages::{self, Actor};
use crate::skins::{Source, Want};

pub fn start(app: &Arc<App>, actor: Actor, targets: Vec<Target>, skin: SkinRef) {
    let turn = lock(&app.turns).take();
    // A cached skin needs no request and must not wait behind slow ones.
    if app.skins.ready(&skin) {
        let done = wear(app, actor, &targets, &skin, turn);
        finish(app, actor, done);
        return;
    }
    messages::working(actor, app.skins.needs_generation(&skin));
    let wanted = skin.clone();
    in_background(app, actor, Some(&wanted), move |app| {
        wear(app, actor, &targets, &skin, turn)
    });
}

/// Whether the skin was found.
fn wear(app: &Arc<App>, actor: Actor, targets: &[Target], skin: &SkinRef, turn: u64) -> bool {
    let account = skin.account().map(str::to_owned);
    let label = account
        .clone()
        .unwrap_or_else(|| messages::english("soulskins.menu.custom"));
    let found = app.skins.resolve(skin, Want::Command);
    // The server is stopping: nobody is told and nothing is put on anymore.
    if app.stop.is_set() {
        return false;
    }
    let texture = match found {
        Ok(texture) => texture,
        Err(error) => {
            messages::skin_error(actor, &label, &error);
            return false;
        }
    };
    for target in targets {
        let by_self = is_self(actor, target);
        let id = target.id.to_u128();
        {
            let mut turns = lock(&app.turns);
            // A later change, such as an operator's clear, stays.
            if !turns.apply(id, turn) {
                continue;
            }
            app.skins.store.update(|d| d.choose(id, skin, by_self));
        }
        app.wears(id, Some(skin.clone()), Source::Chosen);
        let (account, name) = (account.clone(), target.name.clone());
        let told = move || match (by_self, &account) {
            (true, Some(account)) => messages::tell(actor, "soulskins.set", &[account]),
            (true, None) => messages::tell(actor, "soulskins.set.image", &[]),
            (false, Some(account)) => {
                messages::tell(actor, "soulskins.set.other", &[&name, account]);
            }
            (false, None) => messages::tell(actor, "soulskins.set.image.other", &[&name]),
        };
        put_on(app, target.id, Some(texture.clone()), actor, turn, told);
    }
    true
}
