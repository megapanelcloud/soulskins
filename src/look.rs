//! The configured look and sounds, shared by chat messages and the menu.

use std::sync::OnceLock;

use soulshale_plugin::prelude::*;
use soulshale_plugin::{TextColor, abi, raw};

use crate::config::{Sounds, Style};

#[derive(Debug, Default)]
pub struct Look {
    pub style: Style,
    pub sounds: Sounds,
}

static LOOK: OnceLock<Look> = OnceLock::new();

/// Sets the look once, while the plugin loads.
pub fn set(look: Look) {
    // A second load of the same library keeps the first look, as the config needs a restart.
    let _ = LOOK.set(look);
}

pub fn get() -> &'static Look {
    LOOK.get_or_init(Look::default)
}

/// A configured colour; `config::Settings` has checked that it is one.
pub fn color(name: &str) -> TextColor {
    TextColor::parse(name).unwrap_or(TextColor::GRAY)
}

#[derive(Clone, Copy, Debug)]
pub enum Sound {
    Done,
    Failed,
    Click,
    Page,
}

impl Sound {
    fn spec(self) -> (&'static str, f32, f32) {
        match self {
            Sound::Done => ("minecraft:item.armor.equip_leather", 1.0, 1.1),
            Sound::Failed => ("minecraft:block.note_block.bass", 0.7, 0.7),
            Sound::Click => ("minecraft:ui.button.click", 0.4, 1.0),
            Sound::Page => ("minecraft:item.book.page_turn", 0.8, 1.0),
        }
    }
}

/// Plays a sound where the player stands, for that player only.
pub fn play(player: Uuid, sound: Sound) {
    if !get().sounds.enabled {
        return;
    }
    let (name, volume, pitch) = sound.spec();
    // The player may have left meanwhile.
    let _ = raw::players::position(player).and_then(|at| {
        Player::new(player).sound(
            name,
            abi::players::sound_source::PLAYER,
            at.pos,
            volume,
            pitch,
        )
    });
}
