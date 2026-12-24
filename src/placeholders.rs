//! `%soulskins_skin%` and `%soulskins_source%`, answered from memory.

use std::sync::Arc;

use soulshale_plugin::prelude::*;
use soulshale_plugin::services::{self, ServicePriority};

use crate::app::{App, lock};
use crate::logic::skin::SkinRef;
use crate::skins::Source;

/// The value of a placeholder for what a player wears.
fn value(params: &str, skin: Option<&SkinRef>, source: Source) -> Option<String> {
    match params {
        "skin" => Some(match skin {
            Some(SkinRef::Name { name }) => name.clone(),
            // The address of an image may be private.
            Some(SkinRef::Url { .. }) => "custom".to_owned(),
            None => String::new(),
        }),
        "source" => Some(source.name().to_owned()),
        _ => None,
    }
}

pub fn register(app: &Arc<App>) -> Result<()> {
    let app = Arc::clone(app);
    services::register_placeholders(
        "soulskins",
        ServicePriority::Normal,
        move |player, params| {
            let id = player?.to_u128();
            let online = lock(&app.sessions)
                .get(id)
                .map(|s| (s.skin.clone(), s.source));
            let (skin, source) = online.unwrap_or_else(|| {
                let chosen = app.skins.store.read(|d| d.chosen(id));
                let source = if chosen.is_some() {
                    Source::Chosen
                } else {
                    Source::None
                };
                (chosen, source)
            });
            value(params, skin.as_ref(), source)
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_without_revealing_urls() {
        let name = SkinRef::name("bob");
        assert_eq!(
            value("skin", Some(&name), Source::Own).as_deref(),
            Some("bob")
        );
        let url = SkinRef::Url {
            url: "https://secret/x.png".into(),
            variant: None,
        };
        assert_eq!(
            value("skin", Some(&url), Source::Chosen).as_deref(),
            Some("custom")
        );
        assert_eq!(value("skin", None, Source::None).as_deref(), Some(""));
        assert_eq!(
            value("source", None, Source::Default).as_deref(),
            Some("default")
        );
        assert_eq!(value("other", None, Source::None), None);
    }
}
