//! Texts of `lang/`, sent in each player's language; the console reads English.

use soulshale_plugin::prelude::*;
use soulshale_plugin::{TextColor, raw, translations};

use crate::logic::cooldown::Refusal;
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

fn fill(pattern: &str, args: &[&str]) -> String {
    let mut args = args.iter();
    let mut parts = pattern.split("%s");
    let mut text = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        text.push_str(args.next().copied().unwrap_or_default());
        text.push_str(part);
    }
    text
}

fn color(key: &str) -> TextColor {
    if key.starts_with("soulskins.error.") {
        TextColor::RED
    } else if key.starts_with("soulskins.help.") || key == "soulskins.working" {
        TextColor::GRAY
    } else {
        TextColor::GREEN
    }
}

pub fn tell(actor: Actor, key: &str, args: &[&str]) {
    match actor {
        Actor::Console => soulshale_plugin::info!("{}", fill(&english(key), args)),
        Actor::Player(uuid) => {
            let text = Component::translatable(key)
                .args(args.iter().map(|a| Component::text(*a)))
                .color(color(key));
            // The player may have left meanwhile.
            let _ = raw::players::send_message(uuid, &text.into());
        }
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
        SkinError::RateLimited(pause) => {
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
