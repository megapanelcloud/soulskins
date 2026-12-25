//! The items of the `/skins` menu. The server does not translate item names and tooltips, so
//! they are written in the viewer's language.

use soulshale_plugin::Profile;
use soulshale_plugin::prelude::*;

use crate::lang::Language;
use crate::logic::skin::Texture;
use crate::look;
use crate::messages::fill;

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
    pub fn info(language: &Language, key: &str) -> Lore {
        Lore::Info(language.text(key))
    }

    pub fn action(language: &Language, key: &str) -> Lore {
        Lore::Action(language.text(key))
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
pub fn page_of(language: &Language, page: usize, pages: usize) -> Lore {
    let (page, pages) = ((page + 1).to_string(), pages.to_string());
    let pattern = language.text("soulskins.menu.page");
    Lore::Info(fill(&pattern, &[&page, &pages]))
}
