# Server mod control (`mako:control`)

Version 1, 2026-11-12. Servers use this plugin message channel to turn off Mako mods for their players (AGENTS.md hard rule 5). Code: `crates/mako-mods/src/control.rs` (parser and rules), `crates/mako-client/src/mods.rs` (client glue).

## Rules

- The client sends nothing extra to a server that never mentions `mako:control`. A vanilla or plain Spigot server sees exactly the vanilla 1.8.9 packets (plus the `MC|Brand` value `mako` that the client already sent).
- A server opts in by listing `mako:control` in its own `REGISTER` plugin message (Bukkit and Spigot do this on join for every channel a plugin registers as incoming), or by sending any message on `mako:control`.
- Only then the client answers, once per connection, with:
  1. `REGISTER` with the payload `mako:control` (so `Player#sendPluginMessage` works on Bukkit), and
  2. a `hello` message on `mako:control` (below).
- Rules last for one connection. Disconnecting, a kick or joining another server clears them.
- A mod a server turned off is never hidden. The mod menu shows it as "Disabled by server" with a lock and the server's reason. The player's own choice (enabled or disabled) is kept and comes back on the next server.

## Message format

Every message is one plugin message on the channel `mako:control`. The payload is UTF-8 JSON, with no length prefix, at most 32 KiB.

| Field | Type | Meaning |
| --- | --- | --- |
| `v` | integer | Protocol version. Must be `1`. Other values are ignored. |
| `type` | string | `disable`, `allow`, `reset` (server to client) or `hello` (client to server). |
| `mods` | array | Mod rules (see below). Required for `disable` and `allow`. At most 256 entries. |

A mod id is 1 to 64 characters from `a-z`, `0-9` and `_`, or `*` for every mod (including mods the client does not know yet). A message with any invalid part is ignored as a whole and logged.

### Server to client

Turn mods off, with an optional reason (at most 200 characters; colour codes and control characters are removed; the default is "Disabled by this server."):

```json
{"v":1,"type":"disable","mods":[{"id":"freelook","reason":"Freelook is not allowed in ranked games."},"coordinates"]}
```

Turn every mod off, then allow some again:

```json
{"v":1,"type":"disable","mods":[{"id":"*","reason":"Tournament mode."}]}
{"v":1,"type":"allow","mods":["fps","cps"]}
```

`allow` removes ids from the disabled list. `allow` with `*` clears every rule, like `reset`:

```json
{"v":1,"type":"reset"}
```

### Client to server

Sent once, right after the client's `REGISTER`:

```json
{"v":1,"type":"hello","client":"mako","mods":["keystrokes","cps","fps","armor_status","potion_status","coordinates","toggle_sprint","freelook","ping","direction","custom_crosshair","zoom","item_counter","playtime","toggle_sneak","hurt_cam","block_outline","fov_changer","hit_colour","reconnect"]}
```

`mods` lists the ids the client knows, not which ones the player turned on.

## Built-in mod ids

| Id | Mod | Changes packets? |
| --- | --- | --- |
| `keystrokes` | Keystrokes | No |
| `cps` | CPS counter | No |
| `fps` | FPS counter | No |
| `ping` | Ping | No |
| `direction` | Direction | No |
| `armor_status` | Armor status | No |
| `potion_status` | Potion status | No |
| `coordinates` | Coordinates | No |
| `toggle_sprint` | Toggle sprint | No. It presses the same sprint input vanilla's sprint key does, so movement and packets are those of a player holding the key (checked against the real client, see below). |
| `toggle_sneak` | Toggle sneak | No. It holds the same sneak input vanilla's sneak key does, so movement and packets are those of a player holding shift (checked against the real client, see below). It is released when a screen opens, the window loses focus, a server turns it off, the player dies or leaves, and it is never latched while flying. |
| `freelook` | Freelook | No. It turns only the camera; the player's yaw and pitch, and so every rotation packet, stay as they were. Snap mode only changes which perspective is drawn. |
| `custom_crosshair` | Custom crosshair | No |
| `zoom` | Zoom | No. It changes the rendered field of view and can use the wheel for magnification while held. |
| `item_counter` | Item counter | No |
| `playtime` | Playtime | No |
| `combo_counter` | Combo counter | No. It reads the hurt status the server already sends for entities. |
| `health_indicator` | Health indicator | No. It reads the health the server already sends for players and mobs in entity metadata (index 6). It uses reported max health, player absorption and poison or wither when the server sends those values. Nothing is shown until the server sends health. |
| `fullbright` | Fullbright | No. It brightens the drawn light levels like the night vision effect. A server that wants dark caves can turn it off. |
| `cooldowns` | Cooldowns | No. It starts a local timer when you use an ender pearl or golden apple. It sends nothing and reads no server state. |
| `clock` | Clock | No |
| `server_address` | Server address | No |
| `memory` | Memory | No |
| `hurt_cam` | Hurt cam | No. It scales the camera roll the client already shows when the player is hurt. |
| `block_outline` | Block outline | No. It changes the colour, thickness and fill of the block selection outline. |
| `fov_changer` | FOV changer | No. It stops the sprint and speed or slowness effects from changing the field of view. Movement is unchanged. |
| `hit_colour` | Hit colour | No. It changes the colour and strength of the red flash on hurt entities. |
| `nick_hider` | Nick hider | No. It changes only the name and skin the client draws for the player. |
| `glint_color` | Glint color | No. It only changes the color of the drawn enchantment glint and, with "Shiny potions", draws it on potions. |
| `motion_blur` | Motion blur | No. It blends the drawn frames. Off by default. |
| `fly_boost` | Creative fly boost | No. It makes creative and spectator flight faster while sprinting. Works on servers unless the server disables it. |
| `old_animations` | 1.7 animations | No. It changes how the hand, held items, eating and armor tint are drawn. The "swing while blocking" toggle starts only the local swing animation: it sends no swing or attack packet that vanilla would not send. |

`cosmetics` is not a mod menu entry either. Disabling it hides Mako cosmetics (capes) on that connection: other players' and the local player's. The client also stops asking the Mako backend which cosmetics the players on that server wear. The player's pick stays saved.

`reconnect` is not a mod menu entry. It switches the Reconnect button on the disconnect screens (Connection Lost and Failed to connect) off for the player. The client lists it in `hello` like the ids above. Only the server turns it off or on; the player has no setting for it.

## Example: Bukkit or Spigot plugin

A complete MIT-licensed example plugin for Spigot and Paper 1.8.8 lives in `tools/mako-control-plugin/`.

Build the plugin jar with Maven:

```sh
mvn -f tools/mako-control-plugin/pom.xml package
```

Drop `tools/mako-control-plugin/target/mako-control-plugin-1.0.0.jar` into your server's `plugins/` folder and start the server once to generate `plugins/MakoControl/config.yml`:

- **`config.yml`**: set `default-reason` and `disabled` (plain mod ids like `freelook`, objects with `id` and `reason`, or `*` to disable every mod). Use `allowed` to keep specific mods enabled when `*` is active.
- **Commands** (requires `makocontrol.admin`, default `op`):
  - `/makocontrol disable <id|*> [reason]` — disables a mod (or `*`) with an optional reason, updates `config.yml`, and pushes the rule to online Mako players.
  - `/makocontrol enable <id|*>` — re-allows a mod (or resets all rules when `*` is passed), updates `config.yml`, and notifies online Mako players.
  - `/makocontrol list` — prints active rules, allowed exceptions, and online Mako players with their reported mod count.
- **Join & reply handling**: the plugin registers `mako:control` as both an incoming and outgoing plugin channel, sends the configured disable rules once the client registers `mako:control` (`PlayerRegisterChannelEvent`), and logs each player's `hello` payload (client name and mod id list).

Minimal inline sketch of the Bukkit calls:

```java
getServer().getMessenger().registerIncomingPluginChannel(this, "mako:control", (channel, player, data) -> {});
getServer().getMessenger().registerOutgoingPluginChannel(this, "mako:control");
// later, after the client registered mako:control (PlayerRegisterChannelEvent):
byte[] rule = "{\"v\":1,\"type\":\"disable\",\"mods\":[{\"id\":\"freelook\",\"reason\":\"No freelook here.\"}]}"
        .getBytes(java.nio.charset.StandardCharsets.UTF_8);
player.sendPluginMessage(this, "mako:control", rule);
```

Registering the incoming channel makes Bukkit list `mako:control` in its `REGISTER` message, which lets the client answer. Send rules after the client's `REGISTER` arrived (`PlayerRegisterChannelEvent` for `mako:control`), or send the message through a packet library at any time.

## Tests

- `tools/mako-control-plugin` Maven tests (`mvn -f tools/mako-control-plugin/pom.xml test`): rule serialization/validation, `hello` parsing, `config.yml` round-trip, join/channel-register delivery, and `/makocontrol disable|enable|list`.
- `mako-mods` unit tests: parsing every message type, rejected messages, reason cleaning, rule order, and that nothing is sent before the server speaks.
- `mako-client` `mods`, `mod_menu`, `net`, and `app` tests: every built-in mod plus `reconnect` and `cosmetics` can be disabled individually or with `*` and restored on disconnect; `ModMenu` keeps locked mods visible with `Locked` and the server's reason; real-TCP 1.8.9 handshake tests verify silent vanilla servers, `REGISTER`/`hello` reply, same-tick `nick_hider` un-masking, same-poll `disable` + `Disconnect`, and rule reset on leave.
- `mako-difftest`: `toggle_sprint_matches_vanilla_held_sprint_key` replays every recorded scenario that holds the sprint key through toggle sprint and compares movement and packets with the real 1.8.9 client; `toggle_sneak_matches_vanilla_held_sneak_key` does the same for the sneak key (23 scenarios); `freelook_never_changes_movement_or_packets` replays every scenario while freelook turns the camera. The toggle replays press on every change of the held key, as the sprint replay does, so they check that the latched input matches the held key; the press-once rule itself is covered by the `mako-mods` and `mako-client` unit tests.
