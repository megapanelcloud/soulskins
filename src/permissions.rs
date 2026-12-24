//! The permission nodes, named as in `SkinsRestorer` so existing setups keep working.

use soulshale_plugin::prelude::*;

pub const COMMAND: &str = "skinsrestorer.command";
pub const GUI: &str = "skinsrestorer.command.gui";
pub const SET: &str = "skinsrestorer.command.set";
pub const SET_OTHER: &str = "skinsrestorer.command.set.other";
pub const SET_URL: &str = "skinsrestorer.command.set.url";
pub const CLEAR: &str = "skinsrestorer.command.clear";
pub const CLEAR_OTHER: &str = "skinsrestorer.command.clear.other";
pub const UPDATE: &str = "skinsrestorer.command.update";
pub const UPDATE_OTHER: &str = "skinsrestorer.command.update.other";
pub const BYPASS_COOLDOWN: &str = "skinsrestorer.bypasscooldown";
pub const BYPASS_DISABLED: &str = "skinsrestorer.bypassdisabled";

pub fn register<P: Send + 'static, M: soulshale_plugin::Mode<P>>(
    load: &mut Load<P, M>,
) -> Result<()> {
    for node in [COMMAND, GUI, SET, SET_URL, CLEAR, UPDATE] {
        load.permission(node, PermissionDefault::True)?;
    }
    for node in [
        SET_OTHER,
        CLEAR_OTHER,
        UPDATE_OTHER,
        BYPASS_COOLDOWN,
        BYPASS_DISABLED,
    ] {
        load.permission(node, PermissionDefault::Op)?;
    }
    Ok(())
}
