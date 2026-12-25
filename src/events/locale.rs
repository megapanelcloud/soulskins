//! Which language each player's client is set to, reported at the join and on every change.

use soulshale_plugin::prelude::*;

use crate::SoulSkins;
use crate::lang;

pub fn register(load: &mut Load<SoulSkins, soulshale_plugin::Concurrent>) -> Result<()> {
    load.on::<event::PlayerClientOptions>()
        .handle(|_, _, e| lang::remember(e.player(), e.locale()))?;
    Ok(())
}
