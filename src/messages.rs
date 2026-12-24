//! Texts of `lang/`, sent in each player's language; the console reads English.

use soulshale_plugin::prelude::*;
use soulshale_plugin::{TextColor, raw, translations};

use crate::logic::cooldown::Refusal;
use crate::logic::tone::{self, Tone};
use crate::look::{self, Sound};
use crate::skins::SkinError;

/// Who asked for a change.
#[derive(Clone, Copy, Debug)]
pub enum Actor {
    Console,
    Player(Uuid),
}

/// The English text of a key, for item names (which the server does not translate) and the
/// console.
pub fn english(key: &str) -> String {
    translations::pattern(key, "en_us").unwrap_or_else(|_| key.to_owned())
}

pub fn fill(pattern: &str, args: &[&str]) -> String {
    let mut args = args.iter();
    let mut parts = pattern.split("%s");
    let mut text = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        text.push_str(args.next().copied().unwrap_or_default());
        text.push_str(part);
    }
    text
}

/// A translated text with its values picked out.
fn translated(key: &str, args: &[&str], color: TextColor) -> Component {
    let value = look::color(&look::get().style.value);
    Component::translatable(key)
        .args(args.iter().map(|a| Component::text(*a).color(value)))
        .color(color)
}

/// A chat line that starts with the plugin's prefix.
pub fn prefixed(line: Component) -> Component {
    let style = &look::get().style;
    let mut whole = Component::empty();
    if !style.prefix.is_empty() {
        whole = whole
            .append(Component::text(style.prefix.clone()).color(look::color(&style.accent)))
            .append(Component::text(" \u{203a} ").color(TextColor::DARK_GRAY));
    }
    whole.append(line)
}

pub fn tell(actor: Actor, key: &str, args: &[&str]) {
    match actor {
        Actor::Console => soulshale_plugin::info!("{}", fill(&english(key), args)),
        Actor::Player(uuid) => {
            let style = &look::get().style;
            let (color, sound) = match tone::of(key) {
                Tone::Failed => (&style.error, Some(Sound::Failed)),
                Tone::Done => (&style.text, Some(Sound::Done)),
                Tone::Plain => (&style.text, None),
            };
            let line = prefixed(translated(key, args, look::color(color)));
            // The player may have left meanwhile.
            let _ = raw::players::send_message(uuid, &line.into());
            if let Some(sound) = sound {
                look::play(uuid, sound);
            }
        }
    }
}

/// Says at once that a lookup runs: above the hotbar, or in the chat for an image, which takes
/// longer than the hotbar text stays.
pub fn working(actor: Actor, image: bool) {
    match actor {
        Actor::Player(uuid) if !image => {
            let color = look::color(&look::get().style.text);
            let text = translated("soulskins.working", &[], color);
            let _ = Player::new(uuid).action_bar(text);
        }
        _ if image => tell(actor, "soulskins.working.image", &[]),
        _ => tell(actor, "soulskins.working", &[]),
    }
}

/// Seconds a player has to wait, at least one.
fn seconds(pause: std::time::Duration) -> String {
    pause.as_secs().max(1).to_string()
}

pub fn refusal(actor: Actor, refusal: &Refusal) {
    match refusal {
        Refusal::Busy => tell(actor, "soulskins.error.busy", &[]),
        Refusal::Wait(left) => tell(actor, "soulskins.error.cooldown", &[&left.to_string()]),
    }
}

/// Tells why a skin could not be found; outages also go to the log.
pub fn skin_error(actor: Actor, skin_name: &str, error: &SkinError) {
    match error {
        SkinError::NotFound => tell(actor, "soulskins.error.not-found", &[skin_name]),
        SkinError::RateLimited(pause) | SkinError::Deferred(pause) => {
            tell(actor, "soulskins.error.rate-limited", &[&seconds(*pause)]);
        }
        SkinError::Unavailable(why) => {
            soulshale_plugin::warn!("could not fetch the skin {skin_name}: {why}");
            tell(actor, "soulskins.error.unavailable", &[]);
        }
        SkinError::UrlOff => tell(actor, "soulskins.error.url-off", &[]),
        SkinError::Rejected(code) => {
            soulshale_plugin::info!("MineSkin refused an image: {code}");
            tell(actor, "soulskins.error.rejected", &[]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_the_placeholders_in_order() {
        assert_eq!(fill("%s wears %s.", &["a", "b"]), "a wears b.");
        assert_eq!(fill("plain", &["a"]), "plain");
        assert_eq!(fill("%s and %s", &["a"]), "a and ");
    }
}
