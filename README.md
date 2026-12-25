# SoulSkins

<img src="docs/images/icon.png" alt="MegaPanel logo" width="96" align="right">

[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue)](LICENSE)

Player skins on offline-mode [Soulshale](https://soulshale.org) servers: every player gets the skin
of the Minecraft account with their name, and can pick another one by account name, image URL or
from a menu.

SoulSkins is a native Soulshale plugin written in Rust. It is a port of the core of
**[SkinsRestorer](https://github.com/SkinsRestorer/SkinsRestorer)** by the SkinsRestorer Team and
its contributors, licensed like the original under the GPL-3.0. It is not the original and is not
affiliated with its authors; see [Credits](#credits).

![Four players who joined an offline-mode server, each with the skin of their name](docs/images/join.png)

*Four players right after joining an offline-mode test server.*

> [!TIP]
> **Need a Minecraft server?** Host your Soulshale server at [MegaPanel](https://megapanel.cloud/): free Soulshale package, plugins, console and backups in one panel.

![The same players after the second one from the right was given another skin](docs/images/changed.png)

*The same players after `skin set wizard Bob` on the console.*

![The /skins menu: the viewer's skin on top, the skins to pick inside a frame, reset and close below](docs/images/menu.png)

*The `/skins` menu.*

![Chat with the clickable command help and the messages after two skin changes](docs/images/chat.png)

*`/skin help` and two skin changes.*

**Version 0.3.0 and newer need Soulshale `0.1.0-beta.39` or newer** (Minecraft 26.4.1, plugin API 1.0). An
older server skips the plugin at start with `its load failed`; use
[version 0.2.0](https://github.com/megapanelcloud/soulskins/releases/tag/v0.2.0) there.

## Features

- Skins by name when a player joins. The login never fails because of Mojang: after three seconds
  (configurable) the player joins without the skin, and the plugin tries again a little later.
- Requests to Mojang and MineSkin run on threads of the plugin's own, so a slow service does not
  hold back the server or other plugins.
- `/skin` to wear the skin of any account, an image URL, or to go back to one's own skin.
- A `/skins` menu with the server's skins, the player's last nine and those of online players,
  which `menu.online-skins` turns off. It shows the current skin, marks it among the others and
  says in each tooltip what a click does. Players hidden from the viewer are left out; see
  [Vanished players](#vanished-players).
- Clickable command help, tab completion of skin names, a notice above the hotbar while a skin is
  loading and short sounds that can be turned off.
- Changes apply at once, without rejoining. Position, inventory and health stay as they are.
- Optional default skins for names without an account.
- Cooldown, blocked skin names, a list of allowed image sites and permission nodes.
- Choices and looked-up skins are kept across restarts.
- English texts, translatable with `lang/<locale>.json`; colours and prefix in `config.toml`.
- Online-mode servers and players behind a proxy keep the skin they log in with.

## Installation

1. Download `soulskins-0.3.1.soul` from the
   [releases page](https://github.com/megapanelcloud/soulskins/releases) and put it into the
   `plugins/` folder of the server. The released file is built for Linux on x86-64; for other
   platforms see [Building](#building).
2. Start the server. The folder `plugins/soulskins/` gets `config.toml`.
3. The server must be able to reach `api.minecraftservices.com` and
   `sessionserver.mojang.com`.

For permissions for players who are not operators use a permission plugin such as soulshale-perms.

## Commands

| Command | What it does |
|---|---|
| `/skin`, `/skin help` | Shows the commands |
| `/skin <name> [players]` | Wears the skin of the account `<name>`; `set` and `select` work too |
| `/skin url <url> [classic\|slim]` | Wears a skin from an image; needs a [MineSkin key](#image-urls) |
| `/skin clear [players]` | Removes the choice, back to one's own skin; also `reset` |
| `/skin update [players]` | Looks the skin up again; also `refresh` |
| `/skins` | Opens the skin menu |

`[players]` takes names and selectors such as `@a`. The console can use the commands with players.

## Permissions

The nodes are named as in SkinsRestorer, so an existing permission setup keeps working.

| Node | Default | Allows |
|---|---|---|
| `skinsrestorer.command` | everyone | `/skin` |
| `skinsrestorer.command.gui` | everyone | `/skins` |
| `skinsrestorer.command.set` | everyone | Choosing a skin by name |
| `skinsrestorer.command.set.url` | everyone | Choosing a skin by image URL |
| `skinsrestorer.command.clear` | everyone | `/skin clear` |
| `skinsrestorer.command.update` | everyone | `/skin update` |
| `skinsrestorer.command.set.other` | operators | Choosing the skin of others |
| `skinsrestorer.command.clear.other` | operators | Clearing the choice of others |
| `skinsrestorer.command.update.other` | operators | Updating the skin of others |
| `skinsrestorer.bypasscooldown` | operators | No wait between changes |
| `skinsrestorer.bypassdisabled` | operators | Choosing blocked skin names |

## Configuration

`plugins/soulskins/config.toml`. Restart the server after changing it.

| Key | Default | Meaning |
|---|---|---|
| `config-version` | `1` | Format of the file |
| `cooldowns.skin-change` | `30` | Seconds a player waits after a change; `0` turns it off |
| `cooldowns.skin-error` | `5` | Seconds a player waits after a failed change |
| `skins.default-enabled` | `false` | Give default skins to players without a skin of their own |
| `skins.default` | `[]` | Default skins, account names or image URLs; each player keeps one of them |
| `skins.default-for-premium` | `false` | Use the default also for names that have an account |
| `skins.always-apply` | `false` | Also replace the skin of online-mode and proxied players |
| `skins.expire-minutes` | `15` | How long a looked-up skin is used before Mojang is asked again |
| `restrictions.disabled-enabled` | `false` | Block the names in `disabled` |
| `restrictions.disabled` | `["steve", "owner"]` | Account names players cannot choose |
| `restrictions.urls-enabled` | `true` | Accept image URLs only from the sites in `urls` |
| `restrictions.urls` | imgur, Google storage, Discord, Minecraft textures | Allowed sites |
| `menu.title` | `"Choose a skin"` | Menu title; MiniMessage and placeholders work |
| `menu.skins` | `[]` | Skins every player is offered in the menu |
| `menu.online-skins` | `true` | Also offer the skins online players wear; see [Vanished players](#vanished-players) |
| `style.prefix` | `"Skins"` | Name before chat messages; `""` for none |
| `style.accent`, `style.text`, `style.value`, `style.error` | `"#5ec8ff"`, `"gray"`, `"white"`, `"#ff6b6b"` | Colours of commands and hints, text, names and errors: a colour name or `#rrggbb` |
| `sounds.enabled` | `true` | Sounds for the player who changes a skin or uses the menu |
| `mojang.login-timeout-ms` | `3000` | Longest wait of a joining player, at most `10000` |
| `mojang.name-url`, `mojang.profile-url` | Mojang | Where names and skins are looked up |
| `mineskin.api-key` | `""` | Turns image URLs on |
| `mineskin.secret-skins` | `false` | Hide generated skins from MineSkin's public gallery |
| `mineskin.url` | `https://api.mineskin.org` | MineSkin API |

### When skins are looked up on login

The skin is looked up before the server checks bans and the whitelist, because a plugin can only
give a player a skin before the login. So anyone who reaches the server, also with a made-up name,
makes it ask Mojang. To keep such names from using up what Mojang allows, at most 30 names without
a cached skin are looked up by themselves per minute. Beyond that a player joins without waiting
and gets the skin once the limit has room again. Logins never wait for the limit and are never
refused; `/skin` is not affected by it.

### Vanished players

A player who is hidden from you, as vanish plugins do it, is not there for you:

- `/skins` does not offer the skin that player wears. Every viewer gets their own list, so staff
  who may see the player still find it. A skin that is also a server skin or one you used before
  stays in the menu under that heading.
- `/skin <name> <players>`, `/skin clear <players>` and `/skin update <players>` leave that player
  out, also with `@a`, so no answer names them. The console reaches everyone.

A menu that is already open keeps its heads until you turn the page or open it again. Clicking the
head of a player who vanished or left in the meantime does not apply it and shows the menu anew.
`menu.online-skins = false` removes the skins of online players from the menu altogether.

### Image URLs

A client only shows skins signed by Mojang, so an image has to be turned into such a skin by
[MineSkin](https://mineskin.org). MineSkin requires an API key for plugins, so the feature is off
until `mineskin.api-key` holds one (create it at <https://account.mineskin.org/keys>). The image URL
is sent to MineSkin, which downloads the image; its
[terms](https://legal.inventivetalent.org/terms/mineskin) apply.

Images are accepted only from the sites in `restrictions.urls`: by default Imgur
(`i.imgur.com`), Google storage (`storage.googleapis.com`), Discord (`cdn.discordapp.com`) and
`textures.minecraft.net`. A `config.toml` written by version 0.1.x says `urls-enabled = false` and
keeps accepting every site until you set it to `true`.

## Placeholders

Through [soulshale-placeholders](https://github.com/MobilGame06/soulshale-placeholders) or any other
plugin that uses the server's placeholder service:

| Placeholder | Value | Example |
|---|---|---|
| `%soulskins_skin%` | Account name of the worn skin, `custom` for an image, else empty | `jeb_` |
| `%soulskins_source%` | `chosen`, `own`, `default`, `login` or `none` | `chosen` |

SoulSkins also resolves other plugins' placeholders in `menu.title`. It runs without
soulshale-placeholders.

## Good to know

- Differences to SkinsRestorer, the data the plugin keeps and what happens when Mojang is down are
  described in [docs/GUIDE.md](docs/GUIDE.md).
- Item names and tooltips in the menu are not translated per player: everyone reads the texts of
  `lang/en_us.json`.
- A player's own client learns the new skin by a respawn packet; a dead player sees it after
  respawning.

## Building

With Rust from `rust-toolchain.toml`:

```sh
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
scripts/package.sh
```

The script builds the plugin for your own platform and writes `dist/soulskins-<version>.soul` and
`dist/SHA256SUMS`. The package runs on that platform only. With
[cargo-zigbuild](https://github.com/rust-cross/cargo-zigbuild) installed, a Linux package needs glibc
2.28 or newer; without it, at least the glibc of the machine that built it.

## Credits

SoulSkins is based on [SkinsRestorer](https://github.com/SkinsRestorer/SkinsRestorer), Copyright (C)
SkinsRestorer Team and contributors, GPL-3.0-or-later. The plugin was written anew in Rust for
Soulshale in 2026. These parts follow the original closely:

| Here | Follows |
|---|---|
| `src/logic/choose.rs` | Which skin a player gets (`PlayerStorageImpl.getSkinForPlayer`) |
| `src/commands/`, `src/actions/` | Command names, aliases and behaviour (`SkinCommand`) |
| `src/permissions.rs` | Permission node names and defaults |
| `config.toml`, `src/config.rs` | Defaults of cooldowns, blocked skins and allowed sites |
| `src/web/mineskin.rs`, `src/logic/mineskin.rs` | Use of the MineSkin API (`MineSkinAPIImpl`) |

Please report problems with SoulSkins here, not to the SkinsRestorer project.

## License

SoulSkins is free software under the [GNU General Public License v3.0](LICENSE) or any later
version. The licences of the libraries compiled into it are in
[THIRD_PARTY_LICENSES](THIRD_PARTY_LICENSES); the `.soul` package also carries the notices of the
Rust standard library. The MegaPanel name and logo are not covered by the GPL-3.0 license.

---
Made by [MegaPanel](https://megapanel.cloud/) · Host your Soulshale server now at [megapanel.cloud](https://megapanel.cloud/)

Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.
