//! The items of the `/skins` menu. Item names are not translated by the server, so they read
//! English or what the server's `lang/en_us.json` says.

use soulshale_plugin::Profile;
use soulshale_plugin::prelude::*;

use crate::logic::skin::Texture;
use crate::look;
use crate::messages::{english, fill};

/// A line of an item's name or tooltip in one of the configured colours, not italic.
fn styled(color: &str, text: &str) -> Text {
    Text::mini(&format!("<!italic><{color}>{text}"))
}

/// What a tooltip line says, which decides its colour.
pub enum Lore {
    Info(String),
    Action(String),
    Blocked(String),
    Gap,
}

impl Lore {
    pub fn info(key: &str) -> Lore {
        Lore::Info(english(key))
    }

    pub fn action(key: &str) -> Lore {
        Lore::Action(english(key))
    }

    fn text(&self) -> Text {
        let style = &look::get().style;
        match self {
            Lore::Info(text) => styled(&style.text, text),
            Lore::Action(text) => styled(&style.accent, text),
            Lore::Blocked(text) => styled(&style.error, text),
            Lore::Gap => Text::plain(""),
        }
    }
}

/// An item with a name in the value colour and its tooltip.
pub fn button(kind: &str, name: &str, lore: &[Lore]) -> Result<ItemStack> {
    let meta = ItemMeta::new()
        .name(styled(&look::get().style.value, name))
        .lore(lore.iter().map(Lore::text));
    ItemStack::of(kind, 1)?.with(&meta)
}

/// The frame around the menu, without a tooltip.
pub fn pane() -> Result<ItemStack> {
    ItemStack::of("minecraft:gray_stained_glass_pane", 1)?.with(&ItemMeta::new().hide_tooltip())
}

/// A player head that shows a skin, glinting when it is the one worn.
pub fn head(name: &str, texture: Option<&Texture>, worn: bool, lore: &[Lore]) -> Result<ItemStack> {
    let head = button("minecraft:player_head", name, lore)?;
    if worn {
        head.apply(&ItemMeta::new().glint(true))?;
    }
    if let Some(texture) = texture {
        let profile = Profile::default().property(
            "textures",
            texture.value.clone(),
            texture.signature.clone(),
        );
        head.apply(&ItemMeta::new().profile(&profile))?;
    }
    Ok(head)
}

/// `Page 2 of 3`.
pub fn page_of(page: usize, pages: usize) -> Lore {
    let (page, pages) = ((page + 1).to_string(), pages.to_string());
    Lore::Info(fill(&english("soulskins.menu.page"), &[&page, &pages]))
}
