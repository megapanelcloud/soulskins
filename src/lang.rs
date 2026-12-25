//! The texts of `lang/`. The server picks them for each player's language, except item names,
//! tooltips and menu titles, which are picked here the same way.

use std::collections::BTreeMap;

use soulshale_plugin::prelude::*;
use soulshale_plugin::{DataHolder, translations};

const ENGLISH: &str = include_str!("../lang/en_us.json");
const GERMAN: &str = include_str!("../lang/de_de.json");
/// Where a player's data keeps the language of its client, so that a reload does not lose it.
const LOCALE_KEY: &str = "soulskins:locale";

type Texts = BTreeMap<String, String>;

fn parse(bundled: &str) -> Result<Texts> {
    serde_json::from_str(bundled).map_err(|e| Error::msg(format!("bundled texts: {e}")))
}

fn missing(texts: Texts, known: impl Fn(&str) -> bool) -> Texts {
    texts.into_iter().filter(|(key, _)| !known(key)).collect()
}

fn add(locale: &str, texts: Texts) -> Result<()> {
    if texts.is_empty() {
        return Ok(());
    }
    let json = serde_json::to_string(&texts).map_err(|e| Error::msg(e.to_string()))?;
    translations::register(locale, &json)
}

/// Registers only what the installed files lack, as registered texts win over the files.
pub fn register_bundled() -> Result<()> {
    let english = missing(parse(ENGLISH)?, |key| {
        translations::pattern(key, "en_us").is_ok()
    });
    add("en_us", english)?;
    // `lang/de_de.json` serves `de_de` only; under `de` every German client gets the texts. A
    // key answered in English has no German text yet.
    let german = missing(parse(GERMAN)?, |key| {
        translations::pattern(key, "de").ok() != translations::pattern(key, "en_us").ok()
    });
    add("de", german)
}

/// Keeps the language a player's client reports. Written a moment later: at the join the server
/// reports it while the player's data cannot be written.
pub fn remember(player: Uuid, locale: &str) -> Result<()> {
    let locale = locale.to_ascii_lowercase();
    scheduler::run_on(Owner::of_entity(player), 1, move |ctx| {
        ctx.entity(player).put_data(LOCALE_KEY, locale)
    })?;
    Ok(())
}

/// The language of one reader, such as `de_at`.
pub struct Language(String);

impl Language {
    pub fn english() -> Language {
        Language("en_us".to_owned())
    }

    /// What the player's client last reported; English until it did.
    pub fn of(ctx: &Ctx<'_>, player: Uuid) -> Language {
        match ctx.entity(player).get_data::<String>(LOCALE_KEY) {
            Ok(Some(locale)) => Language(locale),
            _ => Language::english(),
        }
    }

    /// The text of a key as the server picks it for this language.
    pub fn text(&self, key: &str) -> String {
        translations::pattern(key, &self.0).unwrap_or_else(|_| key.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_unknown_keys_are_filled_in() {
        let texts = parse(ENGLISH).unwrap();
        assert!(texts.contains_key("soulskins.set"));
        let left = missing(texts, |key| key != "soulskins.set");
        assert_eq!(left.keys().collect::<Vec<_>>(), ["soulskins.set"]);
    }

    #[test]
    fn german_has_every_text_with_the_same_values() {
        let values = |texts: Texts| -> Vec<(String, usize)> {
            texts
                .into_iter()
                .map(|(key, text)| (key, text.matches("%s").count()))
                .collect()
        };
        assert_eq!(
            values(parse(GERMAN).unwrap()),
            values(parse(ENGLISH).unwrap())
        );
    }
}
