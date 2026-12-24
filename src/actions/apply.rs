//! The change itself, on the player's owner.

use std::sync::Arc;

use soulshale_plugin::prelude::*;
use soulshale_plugin::raw;

use crate::app::{App, lock};
use crate::logic::skin::{self, Texture};
use crate::messages::{self, Actor};

/// Puts a skin on an online player, then reports; nothing happens when a later change got there
/// first.
pub fn put_on(
    app: &Arc<App>,
    player: Uuid,
    texture: Option<Texture>,
    actor: Actor,
    turn: u64,
    then: impl FnOnce() + Send + 'static,
) {
    let app = Arc::clone(app);
    let task = scheduler::run_on(Owner::of_entity(player), 0, move |ctx| {
        if !lock(&app.turns).holds(player.to_u128(), turn) {
            return Ok(());
        }
        match change_profile(ctx, player, texture.as_ref()) {
            Ok(()) => then(),
            Err(e) => {
                soulshale_plugin::warn!("could not change the skin of {player:?}: {e}");
                messages::tell(actor, "soulskins.error.apply", &[]);
            }
        }
        Ok(())
    });
    if let Err(e) = task {
        soulshale_plugin::warn!("could not schedule a skin change: {e}");
    }
}

/// Everyone, the player included, sees the new skin.
fn change_profile(ctx: &Ctx<'_>, player: Uuid, texture: Option<&Texture>) -> Result<()> {
    let name = raw::players::name(player)?;
    let properties = raw::players::profile_properties(player)?;
    let properties = skin::with_textures(&properties, texture);
    raw::players::set_profile(ctx, player, &name, &properties)?;
    // A dead player shows the new skin when it respawns.
    if ctx.entity(player).health()? > 0.0 {
        raw::players::refresh(ctx, player, true)?;
    }
    Ok(())
}
