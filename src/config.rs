//! `config.toml` as typed settings with checked values.

use serde::Deserialize;
use soulshale_plugin::TextColor;

use crate::logic::choose::Rules;
use crate::logic::input;
use crate::logic::skin::SkinRef;

pub const DEFAULTS: &str = include_str!("../config.toml");
/// The server waits this long at most for a joining player's skin.
const MAX_LOGIN_TIMEOUT_MS: u64 = 10_000;

#[derive(Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Settings {
    pub config_version: u32,
    pub cooldowns: Cooldown,
    pub skins: Skin,
    pub restrictions: Restrictions,
    pub menu: Menu,
    pub mojang: Mojang,
    pub mineskin: MineSkin,
    pub style: Style,
    pub sounds: Sounds,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Cooldown {
    pub skin_change: u64,
    pub skin_error: u64,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Skin {
    pub default_enabled: bool,
    pub default: Vec<String>,
    pub default_for_premium: bool,
    pub always_apply: bool,
    pub expire_minutes: u64,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Restrictions {
    pub disabled_enabled: bool,
    pub disabled: Vec<String>,
    pub urls_enabled: bool,
    pub urls: Vec<String>,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Menu {
    pub title: String,
    pub skins: Vec<String>,
    /// Offer the skins online players wear.
    pub online_skins: bool,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Mojang {
    pub login_timeout_ms: u64,
    pub name_url: String,
    pub profile_url: String,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct MineSkin {
    pub api_key: String,
    pub secret_skins: bool,
    pub url: String,
}

/// Colours are names such as `gray` or `#rrggbb`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Style {
    /// Put before chat messages; empty for none.
    pub prefix: String,
    pub accent: String,
    pub text: String,
    pub value: String,
    pub error: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Sounds {
    pub enabled: bool,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            prefix: "Skins".to_owned(),
            accent: "#5ec8ff".to_owned(),
            text: "gray".to_owned(),
            value: "white".to_owned(),
            error: "#ff6b6b".to_owned(),
        }
    }
}

impl Default for Sounds {
    fn default() -> Self {
        Sounds { enabled: true }
    }
}

impl Style {
    /// Replaces what is no colour with the default and names those keys.
    pub fn check_colors(&mut self) -> Vec<&'static str> {
        let defaults = Style::default();
        [
            ("accent", &mut self.accent, defaults.accent),
            ("text", &mut self.text, defaults.text),
            ("value", &mut self.value, defaults.value),
            ("error", &mut self.error, defaults.error),
        ]
        .into_iter()
        .filter_map(|(key, color, default)| {
            if TextColor::parse(color).is_some() {
                return None;
            }
            *color = default;
            Some(key)
        })
        .collect()
    }
}

impl Default for Cooldown {
    fn default() -> Self {
        Cooldown {
            skin_change: 30,
            skin_error: 5,
        }
    }
}

impl Default for Skin {
    fn default() -> Self {
        Skin {
            default_enabled: false,
            default: Vec::new(),
            default_for_premium: false,
            always_apply: false,
            expire_minutes: 15,
        }
    }
}

impl Default for Menu {
    fn default() -> Self {
        Menu {
            title: "Choose a skin".to_owned(),
            skins: Vec::new(),
            online_skins: true,
        }
    }
}

impl Default for Restrictions {
    fn default() -> Self {
        let sites = [
            "i.imgur.com",
            "storage.googleapis.com",
            "cdn.discordapp.com",
            "textures.minecraft.net",
        ];
        Restrictions {
            disabled_enabled: false,
            disabled: vec!["steve".to_owned(), "owner".to_owned()],
            urls_enabled: true,
            urls: sites
                .iter()
                .flat_map(|site| [format!("https://{site}"), format!("http://{site}")])
                .collect(),
        }
    }
}

impl Default for Mojang {
    fn default() -> Self {
        Mojang {
            login_timeout_ms: 3000,
            name_url: "https://api.minecraftservices.com/minecraft/profile/lookup/name/{name}"
                .to_owned(),
            profile_url:
                "https://sessionserver.mojang.com/session/minecraft/profile/{uuid}?unsigned=false"
                    .to_owned(),
        }
    }
}

impl Default for MineSkin {
    fn default() -> Self {
        MineSkin {
            api_key: String::new(),
            secret_skins: false,
            url: "https://api.mineskin.org".to_owned(),
        }
    }
}

/// The entries that are account names or URLs, and the ones that are neither.
pub fn skin_list(entries: &[String]) -> (Vec<SkinRef>, Vec<&str>) {
    let mut skins = Vec::new();
    let mut bad = Vec::new();
    for entry in entries {
        match input::parse(entry) {
            Ok(skin) => skins.push(skin),
            Err(_) => bad.push(entry.as_str()),
        }
    }
    (skins, bad)
}

impl Settings {
    /// Reads the file's text and brings every number into its range.
    pub fn parse(text: &str) -> Result<Settings, String> {
        let mut settings: Settings = toml::from_str(text).map_err(|e| describe(text, &e))?;
        settings.mojang.login_timeout_ms =
            settings.mojang.login_timeout_ms.min(MAX_LOGIN_TIMEOUT_MS);
        Ok(settings)
    }

    pub fn rules(&self) -> Rules {
        let skins = &self.skins;
        Rules {
            defaults: if skins.default_enabled {
                skin_list(&skins.default).0
            } else {
                Vec::new()
            },
            default_for_premium: skins.default_for_premium,
            always_apply: skins.always_apply,
        }
    }
}

/// What is wrong and in which line, without quoting the file: the line may hold the API key.
fn describe(text: &str, error: &toml::de::Error) -> String {
    let message = error.message();
    // "invalid type: integer `5`, expected a string" repeats the value.
    let message = match message.split_once(", expected ") {
        // What an unquoted text that starts like a number gets.
        Some((start, "nothing")) if start.starts_with("invalid ") => {
            "not a valid value; texts need quotation marks".to_owned()
        }
        Some((start, expected)) if start.starts_with("invalid ") => {
            format!("wrong value, expected {expected}")
        }
        _ => message.to_owned(),
    };
    let line = error
        .span()
        .and_then(|span| text.get(..span.start))
        .map(|before| before.matches('\n').count() + 1);
    match line {
        Some(line) => format!("line {line}: {message}"),
        None => message,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_file_holds_the_defaults() {
        let shipped = Settings::parse(DEFAULTS).unwrap();
        let expected = Settings {
            config_version: 1,
            ..Settings::default()
        };
        assert_eq!(shipped, expected);
    }

    #[test]
    fn the_site_list_is_on_unless_a_file_turns_it_off() {
        let missing = Settings::parse("[restrictions]\ndisabled-enabled = true").unwrap();
        assert!(missing.restrictions.urls_enabled);
        assert_eq!(missing.restrictions.urls.len(), 8);
        // What files written by earlier versions say stays.
        let old = Settings::parse("[restrictions]\nurls-enabled = false").unwrap();
        assert!(!old.restrictions.urls_enabled);
    }

    #[test]
    fn missing_keys_keep_defaults_and_numbers_are_limited() {
        let settings = Settings::parse("[mojang]\nlogin-timeout-ms = 99999").unwrap();
        assert_eq!(settings.mojang.login_timeout_ms, MAX_LOGIN_TIMEOUT_MS);
        assert_eq!(settings.cooldowns.skin_change, 30);
        assert!(Settings::parse("[cooldowns]\nskin-change = -1").is_err());
    }

    #[test]
    fn errors_name_the_line_but_never_the_api_key() {
        let key = "0f9a8b7c6d5e4f3a2b1c";
        let typos = [
            format!("api-key = {key}"),
            format!("api-key = \"{key}"),
            format!("api-key = {key}\""),
            format!("api-key \"{key}\""),
            format!("api-key = \"{key}\" x"),
            "api-key = 1234567890".to_owned(),
        ];
        for typo in typos {
            let error = Settings::parse(&format!("[mineskin]\n{typo}\n")).unwrap_err();
            assert!(error.starts_with("line 2: "), "{error}");
            assert!(
                !error.contains(key) && !error.contains("1234567890"),
                "{error}"
            );
        }
    }

    #[test]
    fn a_wrong_colour_falls_back_to_the_default() {
        let mut style = Style {
            accent: "#12ab34".into(),
            text: "grey-ish".into(),
            ..Style::default()
        };
        assert_eq!(style.check_colors(), ["text"]);
        assert_eq!(style.text, Style::default().text);
        assert_eq!(style.accent, "#12ab34");
    }

    #[test]
    fn default_skins_count_only_when_enabled() {
        let mut settings = Settings::default();
        settings.skins.default = vec!["bob".into(), "not a name".into()];
        assert!(settings.rules().defaults.is_empty());
        settings.skins.default_enabled = true;
        assert_eq!(settings.rules().defaults, vec![SkinRef::name("bob")]);
        assert_eq!(skin_list(&settings.skins.default).1, vec!["not a name"]);
    }
}
