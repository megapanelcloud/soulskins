//! After the join: try again later when the login got no answer. After leaving: forget the
//! player.

use std::sync::Arc;

use soulshale_plugin::prelude::*;
use soulshale_plugin::raw;

use crate::SoulSkins;
use crate::app::lock;
use crate::retry;

pub fn register(load: &mut Load<SoulSkins, soulshale_plugin::Concurrent>) -> Result<()> {
    load.on::<event::PlayerJoin>().handle(|this, _ctx, e| {
        let id = e.player();
        let retry = lock(&this.app.sessions)
            .join(id.to_u128())
            .is_some_and(|s| std::mem::take(&mut s.retry));
        if retry {
            // The account name; the entity's `name` is its custom name.
            let name = raw::players::name(id)?;
            let turn = lock(&this.app.turns).take();
            retry::later(&Arc::clone(&this.app), id, name, turn);
        }
        Ok(())
    })?;
    load.on::<event::PlayerLeave>().handle(|this, _ctx, e| {
        let id = e.player().to_u128();
        lock(&this.app.sessions).leave(id);
        lock(&this.app.turns).forget(id);
        lock(&this.app.menus).remove(&id);
        Ok(())
    })?;
    Ok(())
}
