//! Before a player enters, its login profile gets the skin. Runs on the server's login
//! threads, where waiting a moment for Mojang stops no world.

use std::time::{Duration, Instant};

use soulshale_plugin::prelude::*;

use crate::SoulSkins;
use crate::app::{Session, lock};
use crate::logic::choose::{self, Plan};
use crate::logic::skin::{self, SkinRef};
use crate::skins::{SkinError, Source, Want};

pub fn register(load: &mut Load<SoulSkins, soulshale_plugin::Concurrent>) -> Result<()> {
    load.on::<event::PlayerPreLogin>()
        .priority(Priority::HIGH)
        .ignore_cancelled()
        .handle(|this, _ctx, e| {
            let app = &this.app;
            let id = e.player().to_u128();
            let name = e.name().to_owned();
            let original = e.properties().to_owned();
            let timeout = Duration::from_millis(app.settings.mojang.login_timeout_ms);
            let chosen = app.skins.store.read(|d| d.chosen(id));
            let has_skin = skin::textures_of(&original).is_some();
            let plan = choose::plan(chosen, &name, id, has_skin, &app.rules);
            let keep = plan == Plan::Keep;
            let dressed = app.skins.dress(plan, Want::Login(Instant::now() + timeout));
            if let Some(texture) = &dressed.texture {
                let properties = skin::with_textures(&original, Some(texture));
                e.set_profile(&Text::plain(skin::login_profile(&properties)));
            }
            // Deferred ones are not logged: a flood of made-up names must not fill the log.
            if let Some(error) = &dressed.retry
                && !matches!(error, SkinError::Deferred(_))
            {
                soulshale_plugin::info!("{name} joins without its skin for now: {error:?}");
            }
            let session = Session {
                skin: if keep {
                    Some(SkinRef::name(&name))
                } else {
                    dressed.skin
                },
                source: if keep { Source::Login } else { dressed.source },
                retry: dressed.retry.is_some(),
                original,
            };
            lock(&app.sessions).announce(id, Instant::now(), session);
            Ok(())
        })?;
    Ok(())
}
