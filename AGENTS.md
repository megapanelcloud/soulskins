# Agent guide for this plugin

This repository is a plugin for [Soulshale](https://github.com/hthoene/soulshale), a Minecraft
Java server. Before you change anything, read the guide
[Building plugins with an AI agent](https://github.com/hthoene/soulshale/blob/dev/docs/plugins-agents.md).
It explains owners and threads, where to look up events and functions, and the rules below
with examples.

## This plugin

- Kind: native (Rust)
- Oldest Soulshale release supported: `v0.1.0-beta.39+mc26.4.1` (the SDK is pinned to it in
  `Cargo.toml`)
- Build: `cargo build --release`; `scripts/package.sh` writes the `.soul` package
- Test: `cargo test` for the logic and the web clients (against a local stub); on a local server
  with [soulshale-bots](https://github.com/hthoene/soulshale-bots), with soulshale-placeholders
  installed and players in two worlds
- Licences: after every change of `Cargo.lock` or `rust-toolchain.toml` run
  `scripts/third-party-licenses.py` (Python 3) and commit `THIRD_PARTY_LICENSES`;
  `scripts/package.sh` packs it.
- A port of parts of [SkinsRestorer](https://github.com/SkinsRestorer/SkinsRestorer)
  (GPL-3.0-or-later): keep the licence and the credits in the README, and keep its command,
  permission and default names compatible.
- No Mojang files and no skins of other people in the repository; README pictures show the real
  plugin.

## Layout

| Where | What |
|---|---|
| `src/lib.rs` | Start and registration, nothing else |
| `src/config.rs` | Typed settings with defaults and `config-version` |
| `src/logic/` | Rules without SDK calls, unit-tested; knows none of the other parts |
| `src/commands/`, `src/events/`, `src/menus/` | Connection to the game, one file per feature |
| `src/actions/`, `src/retry.rs`, `src/skins.rs` | Skin changes, later tries and lookups |
| `src/workers.rs` | The plugin's own threads |
| `src/web/` | Mojang and MineSkin requests; blocking, only off world threads |
| `src/storage.rs` | The only module that touches files |
| `src/placeholders.rs` | The placeholder API |
| `src/messages.rs`, `src/look.rs`, `src/lang.rs` | Chat texts, colours and sounds, missing texts |
| `lang/`, `config.toml` | Texts and default config |

A new feature gets a file of its own.

## Code rules

- Everything in the repository is in English: code, names, comments, logs, docs, commit messages.
  Translations in `lang/` are the only exception; English is always there.
- Rust edition 2024; `rust-toolchain.toml` and the SDK tag follow the supported Soulshale release.
- At most 400 lines per file and 80 per function, tests not counted.
- Before handing over: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test`.
- No `unwrap`, `expect` or `panic` outside tests. Return errors and log them so that they can be
  understood.
- Never block the server: files, databases and the internet belong in the background. Hold no lock
  of your own across a call into the server.
- No dupes: take items or money first, check that it worked, then give.
- Unit tests for all logic, and a run on a test server with bots and two worlds.
- Dependencies only when really needed, with a fitting licence, a fixed version and `Cargo.lock` in
  the repository.
- Never: credentials in the code, dead code, copied blocks.

## Rules of the platform

- **Look it up, don't guess.** Check every API in the SDK source or `cargo doc --open`; do not
  assume a Paper API exists.
- **No main thread.** Callbacks run on the owner of their subject with a context valid only
  during the call. HTTP goes to the plugin's own threads (`src/workers.rs`), never to
  `scheduler::run_async`, whose threads all plugins share, and back with `scheduler::run_on`; only
  the pre-login handler, which runs on login threads, may wait, and only up to its deadline.
- **Stopping is short.** The server saves only after `disable`. Check `app.stop` after every
  blocking call and between players, and never join a thread without a deadline.
- **Config errors never quote the file.** A line may hold the API key; the settings are parsed in
  `src/config.rs`, whose errors name the line and the reason only.
- **No panics on input.** Check lengths and ranges of everything from players, commands, configs,
  files and web replies.
- **Menus stay closed boxes.** Lock every click and drag while a menu is open.
- **Hidden players.** Whatever shows or names another player leaves out the ones hidden from the
  reader (`Player::hidden`), and a menu checks again at the click.
- **Placeholders** are called from any thread: answer from memory, never block, never reveal
  image URLs.
- **Least rights.** Permission nodes with safe defaults.
- **Compatibility.** SemVer for the plugin, a changelog entry per release; keep the SDK pinned to
  the oldest supported Soulshale release.
- **Keep the docs true.** README: commands, permissions, config keys, placeholders, supported
  Soulshale versions.

## Before a release

Run the checklist in
[Before publishing](https://github.com/hthoene/soulshale/blob/dev/docs/plugins-agents.md#10-before-publishing).
To list the plugin on [soulshale.org/plugins](https://soulshale.org/plugins): public GitHub
repository, topic `soulshale-plugin`, a short description.
