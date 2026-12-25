# SoulSkins guide

## Which skin a player gets

In this order:

1. The skin the player chose, or that an operator chose for them.
2. The skin the player logs in with (online mode, proxy forwarding), unless `skins.always-apply`
   is set.
3. The skin of the Minecraft account with the player's name. With `skins.default-for-premium` the
   default skin comes before it.
4. A default skin, if `skins.default-enabled` is set. With several defaults a player always gets the
   same one.

`/skin clear` removes the choice and goes back to steps 2 to 4.

## When Mojang is slow or down

- A joining player waits at most `mojang.login-timeout-ms` (3 seconds). The login is never refused.
- A skin that was looked up before is used, even if it is older than `skins.expire-minutes`.
- After a failed request, joining players do not wait at all for the next 30 seconds. Commands still
  try.
- For a player who joined without a skin the plugin tries again once that pause is over, up to five
  times. After that `/skin update` fetches it.
- When Mojang answers with a rate limit, no request is sent until the pause is over (at most 10
  minutes, whatever the answer says); players are told how long to wait.
- `/skin clear` takes the chosen skin off at once. The player's own skin follows when it can be
  looked up.
- A name without an account is remembered for 10 minutes.
- At most 30 names without a cached skin are looked up by themselves (logins and the later tries)
  per minute. The others wait their turn; this does not count as one of the five tries.

When the server stops, no further player of a running change is looked up, and the plugin waits at
most two seconds for requests that are still running. What was not looked up is fetched at the
next join.

Lookups for commands run on two threads for account names and two for images, so a hanging MineSkin
does not hold back names. When too many are waiting, players are told to try again later. A skin
that `/skin` or the menu picks and that is still fresh in the cache is applied without waiting.

## Image URLs

See [Image URLs](../README.md#image-urls) for the MineSkin key.

- `/skin url <url> classic` or `slim` picks the arm width; without it MineSkin decides.
- The image should be a 64x64 PNG that MineSkin can download from the internet.
- The plugin never downloads the image itself.
- The skin of an image is generated once and then taken from the cache. Change the URL to replace it.
- At most two images are generated at the same time.

## Data

`plugins/soulskins/data.json` holds, by player UUID, the chosen skin and the last nine skins the
player chose, and the signed textures of looked-up skins. Image URLs that players entered are stored
there as they typed them.

The file is written every 30 seconds when something changed, and at shutdown; a crash can lose the
last half minute. At most 4000 textures are kept: unused ones go first, chosen ones last. Cached
textures that no player uses are also dropped at the next start once they are 30 days old.

A damaged file is renamed to `data.json.broken` (with a number after it if that name is taken) and a
new one is started. If the file cannot be read or renamed, the plugin logs an error and does not
write it until the server restarts, so nothing is lost.

Requests to Mojang contain the looked-up account name; on join that is the player's name. Requests
to MineSkin contain the image URL and the API key.

When `config.toml` has a mistake, the log names the line but does not quote it, so that the API key
does not end up in the log.

## Coming from SkinsRestorer

The permission nodes and the main commands are the same. SoulSkins does not read the data or the
config of SkinsRestorer.

Not ported: the `/sr` admin commands, custom skins stored by name, `/skin search`, `undo`,
`history`, `favourite` and `random`, per-player and per-permission skin and cooldown rules, MySQL,
the API for other plugins and proxy support (BungeeCord, Velocity).

## Translating

Every player reads chat messages and the menu in the language of their game. English and German
come with the plugin; German is used for every `de_*` language. The console is always English.

For another language, or your own wording, the server reads the texts from the `lang/` folder of
the package: a `.soul` file is a zip archive, an unpacked plugin a folder. Copy `lang/en_us.json`
to `lang/<locale>.json` (for example `fr_fr.json`) and translate the values. A new release brings
its own `en_us.json` and `de_de.json`, so keep a copy of changed ones.

A language file from an older version keeps working: texts it does not have yet are shown in the
built-in German or English.
