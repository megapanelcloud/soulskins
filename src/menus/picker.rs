//! The `/skins` menu: the server's skins, the ones the player used and, unless turned off, what
//! others online wear.

use std::collections::HashSet;
use std::sync::Arc;

use soulshale_plugin::prelude::*;
use soulshale_plugin::{abi, raw, services};

use super::items::{self, Lore};
use crate::SoulSkins;
use crate::actions::{self, Change, Target};
use crate::app::{App, lock};
use crate::config;
use crate::lang::Language;
use crate::logic::layout::{self, CLOSE, EMPTY, NEXT, OWN, PER_PAGE, PREVIOUS, RESET, SIZE};
use crate::logic::skin::{self, SkinRef, Texture};
use crate::logic::{text, visible};
use crate::look::{self, Sound};
use crate::messages::{self, Actor, fill};
use crate::permissions;

const MENU_TYPE: &str = "minecraft:generic_9x6";

#[derive(Clone, Debug)]
pub struct Entry {
    skin: SkinRef,
    texture: Option<Texture>,
    note: &'static str,
    /// Offered only because a player online wears it.
    online: bool,
}

/// The menu a player has open.
#[derive(Debug)]
pub struct Open {
    container: u32,
    page: usize,
    entries: Vec<Entry>,
}

/// What the other online players wear, of those the viewer may see.
fn online(app: &App, viewer: Uuid) -> Result<Vec<SkinRef>> {
    let hidden: Vec<u128> = Player::new(viewer)
        .hidden()?
        .iter()
        .map(|id| id.to_u128())
        .collect();
    let others = Player::online()?
        .into_iter()
        .map(|other| other.uuid().to_u128())
        .filter(|&id| id != viewer.to_u128())
        .collect();
    let sessions = lock(&app.sessions);
    Ok(visible::seen(others, |&id| id, &hidden)
        .into_iter()
        .filter_map(|id| sessions.get(id).and_then(|s| s.skin.clone()))
        .collect())
}

/// Configured skins, then the player's own history, then what others online wear; each once.
fn entries(app: &App, viewer: Uuid) -> Result<Vec<Entry>> {
    let cached = |skin: SkinRef, note| Entry {
        texture: app.skins.cached(&skin),
        skin,
        note,
        online: false,
    };
    let mut entries: Vec<Entry> = config::skin_list(&app.settings.menu.skins)
        .0
        .into_iter()
        .map(|skin| cached(skin, "soulskins.menu.configured"))
        .collect();
    let history = app.skins.store.read(|d| d.history(viewer.to_u128()));
    entries.extend(
        history
            .into_iter()
            .map(|skin| cached(skin, "soulskins.menu.recent")),
    );
    if app.settings.menu.online_skins {
        for skin in online(app, viewer)? {
            entries.push(Entry {
                online: true,
                ..cached(skin, "soulskins.menu.online")
            });
        }
    }
    let mut seen = HashSet::new();
    entries.retain(|e| seen.insert(e.skin.key()));
    Ok(entries)
}

fn title(app: &App, language: &Language, viewer: Uuid) -> Text {
    let Some(title) = text::custom_title(&app.settings.menu.title) else {
        return Text::plain(language.text("soulskins.menu.title"));
    };
    // Without a provider plugin the placeholders stay as written.
    let resolve = |written: &str| {
        services::resolve_placeholders(Some(viewer), written)
            .ok()
            .filter(|value| value != written)
    };
    Text::mini(&text::foreign(title, resolve))
}

/// Opens the menu in a task of the player's owner, so that a click is done with its menu before
/// the next one replaces it.
pub fn open_later(app: &Arc<App>, viewer: Uuid, page: usize) -> Result<()> {
    let app = Arc::clone(app);
    scheduler::run_on(Owner::of_entity(viewer), 0, move |ctx| {
        open(&app, ctx, viewer, page)
    })?;
    Ok(())
}

/// The viewer's own skin in the top row.
fn own_head(language: &Language, worn: Option<&SkinRef>, viewer: Uuid) -> Result<ItemStack> {
    let properties = raw::players::profile_properties(viewer)?;
    let wearing = match worn {
        Some(SkinRef::Name { name }) => fill(&language.text("soulskins.menu.own.wearing"), &[name]),
        Some(SkinRef::Url { .. }) => language.text("soulskins.menu.custom"),
        None => language.text("soulskins.menu.own.none"),
    };
    items::head(
        &language.text("soulskins.menu.own"),
        skin::textures_of(&properties).as_ref(),
        false,
        &[
            Lore::Info(wearing),
            Lore::Gap,
            Lore::info(language, "soulskins.menu.own.hint"),
        ],
    )
}

fn entry_head(
    app: &App,
    language: &Language,
    viewer: Uuid,
    entry: &Entry,
    worn: bool,
) -> Result<ItemStack> {
    let custom = language.text("soulskins.menu.custom");
    let name = entry.skin.account().unwrap_or(&custom);
    let hint = match actions::forbidden(app, Actor::Player(viewer), &entry.skin) {
        _ if !Player::new(viewer).has_permission(permissions::SET)? => {
            Lore::Blocked(language.text("soulskins.error.permission"))
        }
        Some(key) => Lore::Blocked(language.text(key)),
        None if worn => Lore::action(language, "soulskins.menu.worn"),
        None => Lore::action(language, "soulskins.menu.wear"),
    };
    let lore = [Lore::info(language, entry.note), Lore::Gap, hint];
    items::head(name, entry.texture.as_ref(), worn, &lore)
}

/// Back to the own skin, and close.
fn buttons(menu: Menu, language: &Language, viewer: Uuid) -> Result<Menu> {
    let hint = if Player::new(viewer).has_permission(permissions::CLEAR)? {
        Lore::action(language, "soulskins.menu.clear.click")
    } else {
        Lore::Blocked(language.text("soulskins.error.permission"))
    };
    let reset = items::button(
        "minecraft:milk_bucket",
        &language.text("soulskins.menu.clear"),
        &[
            Lore::info(language, "soulskins.menu.clear.about"),
            Lore::Gap,
            hint,
        ],
    )?;
    let name = language.text("soulskins.menu.close");
    let close = items::button("minecraft:barrier", &name, &[])?;
    Ok(menu.set(RESET, reset).set(CLOSE, close))
}

fn arrows(mut menu: Menu, language: &Language, page: usize, pages: usize) -> Result<Menu> {
    let lore = [items::page_of(language, page, pages)];
    if page > 0 {
        let name = language.text("soulskins.menu.previous");
        menu = menu.set(PREVIOUS, items::button("minecraft:arrow", &name, &lore)?);
    }
    if page + 1 < pages {
        let name = language.text("soulskins.menu.next");
        menu = menu.set(NEXT, items::button("minecraft:arrow", &name, &lore)?);
    }
    Ok(menu)
}

pub fn open(app: &App, ctx: &Ctx<'_>, viewer: Uuid, page: usize) -> Result<()> {
    let entries = entries(app, viewer)?;
    let pages = layout::pages(entries.len());
    let page = page.min(pages - 1);
    let worn = lock(&app.sessions)
        .get(viewer.to_u128())
        .and_then(|s| s.skin.clone());
    let worn_key = worn.as_ref().map(SkinRef::key);
    let language = Language::of(ctx, viewer);
    let mut menu = Menu::chest(layout::ROWS, title(app, &language, viewer));
    for slot in (0..SIZE).filter(|&slot| layout::is_frame(slot)) {
        menu = menu.set(slot, items::pane()?);
    }
    menu = menu.set(OWN, own_head(&language, worn.as_ref(), viewer)?);
    let shown = entries.iter().skip(page * PER_PAGE).take(PER_PAGE);
    for (index, entry) in shown.enumerate() {
        let worn = worn_key.as_ref() == Some(&entry.skin.key());
        if let Some(slot) = layout::slot_of(index) {
            menu = menu.set(slot, entry_head(app, &language, viewer, entry, worn)?);
        }
    }
    if entries.is_empty() {
        let name = language.text("soulskins.menu.empty");
        let lore = [Lore::info(&language, "soulskins.menu.empty.about")];
        menu = menu.set(EMPTY, items::button("minecraft:paper", &name, &lore)?);
    }
    menu = buttons(arrows(menu, &language, page, pages)?, &language, viewer)?;
    let container = ctx.player(viewer).open(&menu)?;
    lock(&app.menus).insert(
        viewer.to_u128(),
        Open {
            container,
            page,
            entries,
        },
    );
    Ok(())
}

/// What a click on a slot asks for.
enum Picked {
    Change(Change),
    /// A skin offered because someone online wore it when the page was built.
    Online {
        skin: SkinRef,
        page: usize,
    },
    Page(usize),
    Close,
}

fn picked(open: &Open, slot: u32) -> Option<Picked> {
    match slot {
        PREVIOUS => open.page.checked_sub(1).map(Picked::Page),
        NEXT => {
            let next = open.page + 1;
            (next < layout::pages(open.entries.len())).then_some(Picked::Page(next))
        }
        RESET => Some(Picked::Change(Change::Clear)),
        CLOSE => Some(Picked::Close),
        _ => {
            let index = open.page * PER_PAGE + layout::index_of(slot)?;
            let entry = open.entries.get(index)?;
            let skin = entry.skin.clone();
            Some(if entry.online {
                let page = open.page;
                Picked::Online { skin, page }
            } else {
                Picked::Change(Change::Wear(skin))
            })
        }
    }
}

fn close(app: &App, ctx: &Ctx<'_>, viewer: Uuid) -> Result<()> {
    ctx.player(viewer).close_menu()?;
    lock(&app.menus).remove(&viewer.to_u128());
    Ok(())
}

/// Closes every menu still open, before nothing guards them any more: their items would be free
/// to take.
pub fn close_all(app: &App, ctx: &Ctx<'_>) {
    // Closing runs the close handler, so the lock is released first. A menu that is no longer
    // the plugin's own has left the map through that handler.
    let viewers: Vec<u128> = lock(&app.menus).drain().map(|(id, _)| id).collect();
    for id in viewers {
        if let Err(e) = ctx.player(Uuid::from_u128(id)).close_menu() {
            soulshale_plugin::warn!("could not close a skin menu: {e}");
        }
    }
}

fn click(app: &Arc<App>, ctx: &Ctx<'_>, viewer: Uuid, picked: Picked) -> Result<()> {
    let change = match picked {
        Picked::Page(page) => {
            look::play(viewer, Sound::Page);
            return open_later(app, viewer, page);
        }
        Picked::Close => {
            look::play(viewer, Sound::Click);
            return close(app, ctx, viewer);
        }
        Picked::Online { skin, page } => {
            // Whoever wore it may have vanished or left since; both look the same.
            let key = skin.key();
            if !online(app, viewer)?.iter().any(|s| s.key() == key) {
                messages::tell(Actor::Player(viewer), "soulskins.error.gone", &[]);
                return open_later(app, viewer, page);
            }
            Change::Wear(skin)
        }
        Picked::Change(change) => change,
    };
    let node = match change {
        Change::Clear => permissions::CLEAR,
        _ => permissions::SET,
    };
    look::play(viewer, Sound::Click);
    close(app, ctx, viewer)?;
    let actor = Actor::Player(viewer);
    if !Player::new(viewer).has_permission(node)? {
        messages::tell(actor, "soulskins.error.permission", &[]);
        return Ok(());
    }
    let target = Target {
        id: viewer,
        name: raw::players::name(viewer)?,
    };
    actions::start(app, actor, vec![target], change)
}

fn ours(menu_type: &str, flags: u32) -> bool {
    menu_type == MENU_TYPE && flags & abi::events::menu_flag::PLUGIN != 0
}

pub fn register(load: &mut Load<SoulSkins, soulshale_plugin::Concurrent>) -> Result<()> {
    load.on::<event::InventoryClick>().handle(|this, ctx, e| {
        let viewer = e.player();
        if !ours(e.menu_type(), e.flags()) {
            return Ok(());
        }
        let slot = u32::try_from(e.slot()).ok();
        let picked = {
            let menus = lock(&this.app.menus);
            let Some(open) = menus.get(&viewer.to_u128()) else {
                return Ok(());
            };
            slot.and_then(|slot| picked(open, slot))
        };
        LockedSlots::top(SIZE).guard_click(e);
        match picked {
            Some(picked) => click(&this.app, ctx, viewer, picked),
            None => Ok(()),
        }
    })?;
    load.on::<event::InventoryDrag>().handle(|this, _ctx, e| {
        if ours(e.menu_type(), e.flags())
            && lock(&this.app.menus).contains_key(&e.player().to_u128())
        {
            LockedSlots::top(SIZE).guard_drag(e);
        }
        Ok(())
    })?;
    // Opening the next page closes the last one from inside this plugin's own call.
    load.on::<event::InventoryClose>()
        .nested()
        .handle(|this, _ctx, e| {
            let mut menus = lock(&this.app.menus);
            let id = e.player().to_u128();
            if menus
                .get(&id)
                .is_some_and(|open| open.container == e.container())
            {
                menus.remove(&id);
            }
            Ok(())
        })?;
    Ok(())
}
