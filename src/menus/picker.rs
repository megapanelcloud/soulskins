//! The `/skins` menu: the server's skins, the ones the player used and what others online wear.

use std::collections::HashSet;
use std::sync::Arc;

use soulshale_plugin::prelude::*;
use soulshale_plugin::{PlayerView, Profile, abi, raw, services};

use crate::SoulSkins;
use crate::actions::{self, Change, Target};
use crate::app::{App, lock};
use crate::config;
use crate::logic::skin::{SkinRef, Texture};
use crate::messages::{self, Actor, english};
use crate::permissions;

const SIZE: u32 = 54;
const PAGE: usize = 45;
const PREVIOUS: u32 = 45;
const CLEAR: u32 = 49;
const NEXT: u32 = 53;
const EMPTY: u32 = 22;
const MENU_TYPE: &str = "minecraft:generic_9x6";

#[derive(Clone, Debug)]
pub struct Entry {
    skin: SkinRef,
    texture: Option<Texture>,
    note: &'static str,
}

/// The menu a player has open.
#[derive(Debug)]
pub struct Open {
    container: u32,
    page: usize,
    entries: Vec<Entry>,
}

/// Configured skins, then the player's own history, then what others online wear; each once.
fn entries(app: &App, viewer: Uuid) -> Result<Vec<Entry>> {
    let cached = |skin: SkinRef, note| Entry {
        texture: app.skins.cached(&skin),
        skin,
        note,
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
    // Hidden players, such as operators watching, must not show up by their skin.
    let hidden = PlayerView::hidden_by_default()?;
    for other in Player::online()? {
        let id = other.uuid().to_u128();
        if hidden.iter().any(|h| h.to_u128() == id) {
            continue;
        }
        let worn = lock(&app.sessions).get(id).and_then(|s| s.skin.clone());
        if id != viewer.to_u128()
            && let Some(skin) = worn
        {
            entries.push(cached(skin, "soulskins.menu.online"));
        }
    }
    let mut seen = HashSet::new();
    entries.retain(|e| seen.insert(e.skin.key()));
    Ok(entries)
}

fn label(kind: &str, name: &str, lore: Option<&str>) -> Result<ItemStack> {
    let mut meta = ItemMeta::new().name(Text::mini(&format!("<!italic><yellow>{name}")));
    if let Some(lore) = lore {
        meta = meta.lore([Text::mini(&format!("<!italic><gray>{lore}"))]);
    }
    ItemStack::of(kind, 1)?.with(&meta)
}

fn head(entry: &Entry) -> Result<ItemStack> {
    let custom = english("soulskins.menu.custom");
    let name = entry.skin.account().unwrap_or(&custom);
    let head = label("minecraft:player_head", name, Some(&english(entry.note)))?;
    if let Some(texture) = &entry.texture {
        let profile = Profile::default().property(
            "textures",
            texture.value.clone(),
            texture.signature.clone(),
        );
        head.apply(&ItemMeta::new().profile(&profile))?;
    }
    Ok(head)
}

fn title(app: &App, viewer: Uuid) -> Text {
    let title = &app.settings.menu.title;
    let filled = services::resolve_placeholders(Some(viewer), title);
    Text::mini(filled.as_deref().unwrap_or(title))
}

/// Opens the menu on the player's owner: a command's context may not open one itself.
pub fn open_later(app: &Arc<App>, viewer: Uuid, page: usize) -> Result<()> {
    let app = Arc::clone(app);
    scheduler::run_on(Owner::of_entity(viewer), 0, move |ctx| {
        open(&app, ctx, viewer, page)
    })?;
    Ok(())
}

fn open(app: &App, ctx: &Ctx<'_>, viewer: Uuid, page: usize) -> Result<()> {
    let entries = entries(app, viewer)?;
    let pages = entries.len().div_ceil(PAGE).max(1);
    let page = page.min(pages - 1);
    let mut menu = Menu::chest(SIZE / 9, title(app, viewer));
    for (slot, entry) in (0..).zip(entries.iter().skip(page * PAGE).take(PAGE)) {
        menu = menu.set(slot, head(entry)?);
    }
    if entries.is_empty() {
        menu = menu.set(
            EMPTY,
            label("minecraft:paper", &english("soulskins.menu.empty"), None)?,
        );
    }
    if page > 0 {
        let name = english("soulskins.menu.previous");
        menu = menu.set(PREVIOUS, label("minecraft:arrow", &name, None)?);
    }
    if page + 1 < pages {
        let name = english("soulskins.menu.next");
        menu = menu.set(NEXT, label("minecraft:arrow", &name, None)?);
    }
    menu = menu.set(
        CLEAR,
        label("minecraft:barrier", &english("soulskins.menu.clear"), None)?,
    );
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
    Page(usize),
}

fn picked(open: &Open, slot: u32) -> Option<Picked> {
    let index = usize::try_from(slot).ok()?;
    match slot {
        PREVIOUS => open.page.checked_sub(1).map(Picked::Page),
        NEXT => Some(Picked::Page(open.page + 1)),
        CLEAR => Some(Picked::Change(Change::Clear)),
        _ if index < PAGE => {
            let entry = open.entries.get(open.page * PAGE + index)?;
            Some(Picked::Change(Change::Wear(entry.skin.clone())))
        }
        _ => None,
    }
}

fn click(app: &Arc<App>, ctx: &Ctx<'_>, viewer: Uuid, picked: Picked) -> Result<()> {
    let change = match picked {
        Picked::Page(page) => return open_later(app, viewer, page),
        Picked::Change(change) => change,
    };
    let node = match change {
        Change::Clear => permissions::CLEAR,
        _ => permissions::SET,
    };
    ctx.player(viewer).close_menu()?;
    lock(&app.menus).remove(&viewer.to_u128());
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
