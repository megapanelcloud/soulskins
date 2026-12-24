//! `/skin help`: the commands the sender may use; a click types one into the chat.

use soulshale_plugin::prelude::*;
use soulshale_plugin::{ClickEvent, HoverEvent, raw};

use crate::SoulSkins;
use crate::look;
use crate::messages::{self, Actor, english};
use crate::permissions;

struct Line {
    name: &'static str,
    usage: &'static str,
    typed: &'static str,
    node: &'static str,
}

const fn line(
    name: &'static str,
    usage: &'static str,
    typed: &'static str,
    node: &'static str,
) -> Line {
    Line {
        name,
        usage,
        typed,
        node,
    }
}

const LINES: [Line; 5] = [
    line("set", "/skin <name>", "/skin ", permissions::SET),
    line(
        "url",
        "/skin url <url> [classic|slim]",
        "/skin url ",
        permissions::SET_URL,
    ),
    line("clear", "/skin clear", "/skin clear", permissions::CLEAR),
    line(
        "update",
        "/skin update",
        "/skin update",
        permissions::UPDATE,
    ),
    line("menu", "/skins", "/skins", permissions::GUI),
];

fn shown(this: &SoulSkins, actor: Actor, line: &Line) -> bool {
    // Without a MineSkin key images do not work, so the line would only lead to an error.
    if line.name == "url" && !this.app.skins.mineskin.enabled() {
        return false;
    }
    match actor {
        Actor::Console => true,
        Actor::Player(id) => Player::new(id).has_permission(line.node).unwrap_or(false),
    }
}

fn component(line: &Line) -> Component {
    let style = &look::get().style;
    let text = look::color(&style.text);
    let about = format!("soulskins.help.{}.about", line.name);
    Component::text("  ")
        .append(Component::text(line.usage).color(look::color(&style.accent)))
        .append(Component::text("  "))
        .append(Component::translatable(about).color(text))
        .click(ClickEvent::SuggestCommand(line.typed.to_owned()))
        .hover(HoverEvent::text(
            Component::translatable("soulskins.help.click").color(text),
        ))
}

pub fn send(this: &SoulSkins, actor: Actor) {
    let lines = LINES.iter().filter(|line| shown(this, actor, line));
    match actor {
        Actor::Console => {
            for line in lines {
                let about = english(&format!("soulskins.help.{}.about", line.name));
                soulshale_plugin::info!("{}: {about}", line.usage);
            }
        }
        Actor::Player(id) => {
            let value = look::color(&look::get().style.value);
            let title = Component::translatable("soulskins.help.title").color(value);
            // The player may have left meanwhile.
            let _ = raw::players::send_message(id, &messages::prefixed(title).into());
            for line in lines {
                let _ = raw::players::send_message(id, &component(line).into());
            }
        }
    }
}
