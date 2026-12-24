# Changelog

All notable changes to this project are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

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
