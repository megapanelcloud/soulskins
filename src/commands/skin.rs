//! `/skin`: set, set by URL, clear and update, for oneself and for others.

use soulshale_plugin::prelude::*;
use soulshale_plugin::{Concurrent, Invocation, Sender, SuggestRequest, raw};

use crate::SoulSkins;
use crate::actions::{self, Change, Target};
use crate::commands::help;
use crate::config;
use crate::logic::input::{self, InputError};
use crate::logic::skin::SkinRef;
use crate::logic::suggest;
use crate::logic::visible;
use crate::messages::{self, Actor};
use crate::permissions;

type Node = Command<SoulSkins, Concurrent>;

fn actor(inv: &Invocation<'_>) -> Actor {
    inv.player()
        .map_or(Actor::Console, |p| Actor::Player(p.uuid()))
}

/// The players named by the command, or the one who runs it. Players hidden from the sender are
/// not there for it, so no answer names them.
fn targets(inv: &Invocation<'_>, others: bool) -> Result<Vec<Target>> {
    let ids = if others {
        let named = inv.players("players");
        match inv.player() {
            Ok(sender) => {
                let hidden = sender.hidden()?;
                let hidden: Vec<u128> = hidden.iter().map(|id| id.to_u128()).collect();
                visible::seen(named, |id| id.to_u128(), &hidden)
            }
            Err(_) => named,
        }
    } else {
        vec![inv.player()?.uuid()]
    };
    ids.into_iter()
        .map(|id| {
            Ok(Target {
                id,
                name: raw::players::name(id)?,
            })
        })
        .collect()
}

fn run(this: &SoulSkins, inv: &Invocation<'_>, others: bool, change: Change) -> Result<i32> {
    actions::start(&this.app, actor(inv), targets(inv, others)?, change)?;
    Ok(1)
}

fn wear(
    this: &SoulSkins,
    inv: &Invocation<'_>,
    others: bool,
    skin: std::result::Result<SkinRef, InputError>,
) -> Result<i32> {
    match skin {
        Ok(skin) => run(this, inv, others, Change::Wear(skin)),
        Err(error) => {
            let key = match error {
                InputError::Name => "soulskins.error.invalid-name",
                InputError::Url => "soulskins.error.invalid-url",
            };
            messages::tell(actor(inv), key, &[]);
            Ok(0)
        }
    }
}

fn help(this: &SoulSkins, _: &Ctx<'_>, inv: &Invocation<'_>) -> Result<i32> {
    help::send(this, actor(inv));
    Ok(1)
}

/// The server's skins and the ones the sender used, to complete a name.
fn suggestions(this: &SoulSkins, request: &SuggestRequest<'_>) -> Vec<String> {
    let app = &this.app;
    let mut skins = config::skin_list(&app.settings.menu.skins).0;
    if let Sender::Player(player) = request.sender() {
        let id = player.to_u128();
        skins.extend(app.skins.store.read(|d| d.history(id)));
    }
    let names = skins
        .iter()
        .filter_map(|skin| skin.account().map(str::to_owned));
    suggest::matching(names, request.remaining())
}

/// `<name> [players]`
fn name_argument() -> Node {
    Node::argument("name", ArgType::String)
        .requires(permissions::SET)
        .suggests(|this, _, request| Ok(suggestions(this, request)))
        .executes(|this, _, inv| {
            wear(
                this,
                inv,
                false,
                input::parse(inv.string("name").unwrap_or_default()),
            )
        })
        .then(
            Node::argument("players", ArgType::Players)
                .requires(permissions::SET_OTHER)
                .executes(|this, _, inv| {
                    wear(
                        this,
                        inv,
                        true,
                        input::parse(inv.string("name").unwrap_or_default()),
                    )
                }),
        )
}

/// `<word> [players]` for the changes without a skin argument.
fn plain(word: &str, node: &str, other: &str, change: fn() -> Change) -> Node {
    Node::literal(word)
        .requires(node)
        .executes(move |this, _, inv| run(this, inv, false, change()))
        .then(
            Node::argument("players", ArgType::Players)
                .requires(other)
                .executes(move |this, _, inv| run(this, inv, true, change())),
        )
}

pub fn register(load: &mut Load<SoulSkins, Concurrent>) -> Result<()> {
    let mut skin = Node::literal("skin")
        .requires(permissions::COMMAND)
        .executes(help)
        .then(Node::literal("help").executes(help))
        .then(Node::literal("url").requires(permissions::SET_URL).then(
            Node::argument("url", ArgType::GreedyString).executes(|this, _, inv| {
                wear(
                    this,
                    inv,
                    false,
                    input::parse_url(inv.string("url").unwrap_or_default()),
                )
            }),
        ))
        .then(name_argument());
    for word in ["set", "select"] {
        skin = skin.then(
            Node::literal(word)
                .requires(permissions::SET)
                .then(name_argument()),
        );
    }
    for word in ["clear", "reset"] {
        skin = skin.then(plain(
            word,
            permissions::CLEAR,
            permissions::CLEAR_OTHER,
            || Change::Clear,
        ));
    }
    for word in ["update", "refresh"] {
        let change = || Change::Update;
        skin = skin.then(plain(
            word,
            permissions::UPDATE,
            permissions::UPDATE_OTHER,
            change,
        ));
    }
    load.command(skin)
}
