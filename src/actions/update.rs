//! `/skin update`: look the skin up again, past the cache.

use std::sync::Arc;

use super::{Target, in_background, is_self, plan_for, put_on};
use crate::app::{App, lock};
use crate::logic::choose::Plan;
use crate::logic::skin::{self, SkinRef};
use crate::messages::{self, Actor};
use crate::skins::{Dressed, SkinError, Source, Want};

pub fn start(app: &Arc<App>, actor: Actor, targets: Vec<Target>) {
    let turn = lock(&app.turns).take();
    let image = targets
        .iter()
        .filter_map(|t| app.skins.store.read(|d| d.chosen(t.id.to_u128())))
        .find(|s| app.skins.needs_generation(s));
    messages::working(actor, image.is_some());
    in_background(app, actor, image.as_ref(), move |app| {
        // Every target is tried, also after one failed.
        let mut all = true;
        for target in &targets {
            if app.stop.is_set() {
                break;
            }
            all &= update(app, actor, target, turn);
        }
        all
    });
}

fn update(app: &Arc<App>, actor: Actor, target: &Target, turn: u64) -> bool {
    let id = target.id.to_u128();
    let chosen = app.skins.store.read(|d| d.chosen(id));
    let plan = plan_for(app, target.id, &target.name, chosen);
    let dressed = if plan == Plan::Keep {
        Dressed {
            texture: skin::textures_of(&app.original(id)),
            skin: Some(SkinRef::name(&target.name)),
            source: Source::Login,
            retry: None,
        }
    } else {
        app.skins.dress(plan.clone(), Want::Refresh)
    };
    // The server is stopping: nobody is told and nothing is put on anymore.
    if app.stop.is_set() {
        return false;
    }
    if let Some(error) = &dressed.retry {
        messages::skin_error(actor, &target.name, error);
        return false;
    }
    if dressed.texture.is_none() && !matches!(plan, Plan::Keep | Plan::Nothing) {
        let name = match &plan {
            Plan::Use(skin) => skin.account().unwrap_or(&target.name),
            _ => &target.name,
        };
        messages::skin_error(actor, name, &SkinError::NotFound);
        return false;
    }
    if !lock(&app.turns).apply(id, turn) {
        return true;
    }
    app.wears(id, dressed.skin, dressed.source);
    let (by_self, name) = (is_self(actor, target), target.name.clone());
    put_on(app, target.id, dressed.texture, actor, turn, move || {
        if by_self {
            messages::tell(actor, "soulskins.updated", &[]);
        } else {
            messages::tell(actor, "soulskins.updated.other", &[&name]);
        }
    });
    true
}
