//! `/skins`: the menu.

use soulshale_plugin::Concurrent;
use soulshale_plugin::prelude::*;

use crate::SoulSkins;
use crate::menus::picker;
use crate::permissions;

pub fn register(load: &mut Load<SoulSkins, Concurrent>) -> Result<()> {
    load.command(
        Command::<SoulSkins, Concurrent>::literal("skins")
            .requires(permissions::GUI)
            .executes(|this, _, inv| {
                picker::open_later(&this.app, inv.player()?.uuid(), 0)?;
                Ok(1)
            }),
    )
}
