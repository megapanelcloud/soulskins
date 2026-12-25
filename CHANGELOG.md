# Changelog

All notable changes to this project are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [0.4.0] - 2026-12-25

### Added

- German texts. Every player reads menus, tooltips, messages and help in the language of their
  game: German for every `de_*` language, otherwise English (or a `lang/<locale>.json` you add).
  A change of the game's language counts for every menu opened after it.

### Changed

- The title of the `/skins` menu follows the player's language. `menu.title` now defaults to `""`;
  a `config.toml` that still says `"Choose a skin"` is translated as well, any other title stays.

### Fixed

- A value of another plugin's placeholder in `menu.title` is shown as written and can no longer
  act as formatting.

## [0.3.1] - 2026-12-25

### Fixed

- The `/skins` menu closes when the plugin is reloaded or turned off. It used to stay open and
  unguarded, so its icons could be taken as real items.

### Changed

- The Linux package also runs on older distributions (glibc 2.28 or newer instead of 2.34).

## [0.3.0] - 2026-12-24

**Needs Soulshale `0.1.0-beta.39` or newer.** Older servers skip the plugin at start.

### Changed

- The `/skins` menu leaves out players who are hidden from the viewer, for each viewer on its own,
  not only players hidden from everyone. A click on the head of a player who vanished or left while
  the menu was open shows the menu anew instead of applying the skin.
- `/skin <name|clear|update> <players>` leaves out players who are hidden from the sender.
- `menu.online-skins` is no longer needed for vanish plugins.

## [0.2.0] - 2026-12-24

### Added

- `style` and `sounds` in `config.toml`: prefix, colours and sounds. An existing file without them
  gets the defaults.
- `menu.online-skins` in `config.toml` turns off the skins of online players in the menu, for
  servers whose vanish plugin hides players from single viewers. The server does not tell plugins
  about those yet.
- Tab completion of the server's skins and the ones the player used.

### Changed

- The `/skins` menu has a frame, shows the current skin on top, marks it among the others and has
  reset, close and page buttons in fixed places. A page holds 28 skins.
- Every tooltip says what a click does, or why the skin cannot be picked.
- `/skin help` lists only the commands the sender may use; a click types the command.
- Chat messages share a prefix and colours, and errors say what to do.
- While a skin loads, a notice shows above the hotbar; `/skin update` shows it too.
- New English texts. The help lines have new keys (`soulskins.help.<command>.about`); translations of
  the old help keys are no longer used.
- `restrictions.urls-enabled` is now `true` by default, so image URLs are only accepted from the
  listed sites. A `config.toml` that already says `urls-enabled = false`, as every file written by
  0.1.x does, is left alone; set it to `true` to use the list. A file without the key now uses it.
- At most 30 names without a cached skin are looked up by themselves per minute, so logins with
  made-up names cannot use up Mojang's limit. Players beyond that get their skin shortly after
  joining; logins never wait for the limit.

### Fixed

- Stopping the server no longer waits for every player of `/skin update @a` or `/skin clear @a`.
  The loops end, and the plugin waits at most two seconds for a request that is still running
  before the server saves.

## [0.1.1] - 2026-12-24

### Changed

- Requests to Mojang and MineSkin run on the plugin's own threads with a limited queue, not on the
  server's shared background threads.
- `data.json` is written every 30 seconds and at shutdown, and keeps at most 4000 looked-up skins.
- A player who joined without a skin gets further tries after an outage or rate limit.

### Fixed

- `data.json` is never overwritten after it could not be read.
- A mistake in `config.toml` no longer puts the line, and with it the MineSkin API key, into the
  log.
- Logging in while still connected no longer loses the new session.
- `/skin clear` removes the skin at once, also when Mojang does not answer.
- A late lookup no longer replaces a skin chosen in the meantime.
- Absurd `Retry-After` values are limited.
- Hidden players no longer show up in the `/skins` menu.
- A MineSkin outage is reported as such, not as a bad image.

## [0.1.0] - 2026-12-24

### Added

- Skins by player name on offline-mode servers, applied at login without delaying or refusing it
  when Mojang does not answer.
- `/skin` to set, clear and update skins by account name or image URL, for oneself and others.
- `/skins` menu with configured, previously used and online players' skins.
- Default skins, cooldowns, blocked names, allowed image sites and permission nodes as in
  SkinsRestorer.
- Placeholders `%soulskins_skin%` and `%soulskins_source%`.
- Skins from image URLs through MineSkin, when an API key is configured.
