//! SoulSkins: player skins for Soulshale, a port of the core of `SkinsRestorer`.

mod actions;
mod app;
mod commands;
mod config;
mod events;
mod lang;
mod logic;
mod look;
mod menus;
mod messages;
mod permissions;
mod placeholders;
mod retry;
mod skins;
mod storage;
mod web;
mod workers;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use soulshale_plugin::prelude::*;
use soulshale_plugin::{Concurrent, data_dir};

use crate::app::{App, save_regularly};
use crate::config::Settings;
use crate::skins::{Skins, Want, unix_now};
use crate::storage::Store;
use crate::workers::{Pool, Stop};

struct SoulSkins {
    app: Arc<App>,
}

/// The settings of `config.toml`; the defaults when the file cannot be used.
///
/// The server's `load.config` is not used: its parse error quotes the line, which may hold the
/// API key.
fn settings() -> Result<Settings> {
    let parsed = storage::read_config(&data_dir()?, config::DEFAULTS)
        .map_err(|e| e.to_string())
        .and_then(|text| Settings::parse(&text));
    let mut settings = match parsed {
        Ok(settings) => settings,
        Err(e) => {
            soulshale_plugin::error!("config.toml is not usable, using the defaults: {e}");
            Settings::parse(config::DEFAULTS).map_err(Error::msg)?
        }
    };
    for key in settings.style.check_colors() {
        soulshale_plugin::warn!("config.toml: style.{key} is no colour; using the default");
    }
    for list in [&settings.skins.default, &settings.menu.skins] {
        for entry in config::skin_list(list).1 {
            soulshale_plugin::warn!("config.toml: {entry} is no account name or URL; ignored");
        }
    }
    Ok(settings)
}

/// A few threads of the plugin's own, with room for `ready` jobs now and `later` ones.
fn pool(name: &str, threads: usize, ready: usize, later: usize) -> Result<Pool> {
    Pool::start(name, threads, ready, later)
        .map_err(|e| Error::msg(format!("could not start the {name} threads: {e}")))
}

fn app(settings: Settings, store: Store) -> Result<App> {
    let stop = Arc::new(Stop::default());
    Ok(App {
        rules: settings.rules(),
        skins: Skins::new(&settings, store, Arc::clone(&stop)),
        settings,
        cooldowns: Mutex::default(),
        sessions: Mutex::default(),
        turns: Mutex::default(),
        menus: Mutex::new(HashMap::new()),
        names: pool("soulskins-names", 2, 64, 512)?,
        images: pool("soulskins-images", 2, 8, 64)?,
        saver: pool("soulskins-saver", 1, 1, 1)?,
        stop,
    })
}

/// Fetches the skins the menu offers, so their heads show them.
fn fetch_menu_skins(app: &Arc<App>) {
    let (images, names): (Vec<_>, Vec<_>) = config::skin_list(&app.settings.menu.skins)
        .0
        .into_iter()
        .partition(|skin| app.skins.needs_generation(skin));
    for (pool, skins) in [(&app.images, images), (&app.names, names)] {
        let worker = Arc::clone(app);
        let job = move || {
            for skin in skins {
                if worker.stop.is_set() {
                    return;
                }
                if let Err(e) = worker.skins.resolve(&skin, Want::Command) {
                    soulshale_plugin::warn!("menu skin {}: {e:?}", skin.key());
                }
            }
        };
        if pool.run(job).is_err() {
            soulshale_plugin::warn!("could not fetch the skins of the menu");
        }
    }
}

impl ConcurrentPlugin for SoulSkins {
    fn load(load: &mut Load<Self, Concurrent>) -> Result<Self> {
        let settings = settings()?;
        look::set(look::Look {
            style: settings.style.clone(),
            sounds: settings.sounds.clone(),
        });
        lang::fill_missing()?;
        let (store, warning) = Store::open(&data_dir()?, unix_now());
        if let Some(warning) = warning {
            soulshale_plugin::error!("{warning}");
        }
        let app = Arc::new(app(settings, store)?);
        permissions::register(load)?;
        events::login::register(load)?;
        events::session::register(load)?;
        menus::picker::register(load)?;
        commands::skin::register(load)?;
        commands::skins::register(load)?;
        placeholders::register(&app)?;
        Ok(SoulSkins { app })
    }

    fn enable(&self, _ctx: &Ctx<'_>) -> Result<()> {
        save_regularly(&self.app);
        fetch_menu_skins(&self.app);
        Ok(())
    }

    fn disable(&self, _ctx: &Ctx<'_>) -> Result<()> {
        self.app.shut_down();
        Ok(())
    }
}

soulshale_plugin::export_plugin!(concurrent SoulSkins);
