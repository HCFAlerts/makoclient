# Plan: import settings and mods from other clients (#332)

Founder decision (2026-11-20): import from Lunar, Feather, Dawn and Badlion, not only vanilla. Keybinds, video settings, enabled mods mapped to Mako mods, and HUD positions.

## Rules

- Read only. Never write to another client's folders.
- Open only the exact files listed below. Never open account or token files (`accounts.json`, `account.txt`, `accounts.local.json`, `launcher_accounts*.json`, `*credentials*`, `_IAS_ACCOUNTS*`). Use an allowlist of paths, not a folder scan.
- Nothing leaves the machine. No network.
- Skip files over 1 MiB. No `unwrap()` on file data. Unknown keys and bad values are skipped, never an error.
- Imported mods still obey `mako:control`. Mods we do not allow are never turned on (reach display, hitbox changes and similar).
- Show a summary before writing. Back up our files first, so Undo is one click.

## Where each client stores settings

Checked on the founder's Windows PC on 2026-11-20. Linux paths are the same folders under `$HOME` (verify on the laptop).

### Lunar Client

- Profiles: `~/.lunarclient/settings/game/profile_manager.json`. A list of `{name, displayName, active, default}`. Import the profile with `active: true`.
- Mods: `~/.lunarclient/settings/game/<profile name>/mods.json`. Top level `version` (40 today) and one object per mod ID, for example `"FPS": {"enabled": true, "x": 70.0, "y": 46.0, "position": "topLeft"}`.
  - A missing `enabled` means Lunar's default for that mod. We treat missing as "not changed".
  - `position` is an anchor. Both spellings exist: `topLeft` and `top_left`, `middleCenter` and `middle_center`, and so on.
  - `x`, `y` are offsets from the anchor in scaled GUI pixels.
  - Child objects (`KEYSTROKE_KEY_W`, `ARMORSTATUS_HELMET_CHILD`, ...) hold sub-element positions. Use only the parent position.
  - Colours: `{"value": <signed ARGB int>, "chroma": bool}`.
  - Crosshair: `customCrosshair` is a `LCCH-<n>-<base64>` string. Decoding is a later step.
- Video settings and keys: `~/.lunarclient/profiles/1.8/options.txt` (vanilla format) and `optionsLC.txt` (one JSON object with the same keys as strings, plus Lunar mod keys such as `"key_Zoom Key"`, `"key_Freelook"`).
  - Lunar writes key names in the modern form (`key_key.forward:key.keyboard.w`) even in the 1.8 profile. We must convert these names to 1.8.9 LWJGL 2 key codes.

### Feather Client

- Launcher: `%APPDATA%\.feather\settings.json` holds `mcPath`, the game folder Feather uses (default `%APPDATA%\.minecraft`).
- Mods: `<mcPath>/feather/configuration/current.profile` holds the profile name (`default`). Settings are in `<mcPath>/feather/configuration/profiles/<name>.json`.
  - One object per mod ID (`fps`, `cps`, `keystrokes`, `toggleSprint`, ...). All values are strings: `"enabled": "true"`.
  - HUD: `hudAnchor` (`top_left`, `top_right`, ...), `hudRelativeX`, `hudRelativeY`, `hudScale`.
  - Colours: `"r/g/b/a"`, or `"chroma/r/g/b/a"` with a leading `true`/`false`.
  - Keys: numbers such as `"keyOpenGui": "74"`. Not yet known if these are LWJGL 2 or GLFW codes. Check with a 1.8.9 Feather install before mapping keys.
- Video settings: `<mcPath>/feather/mc_options_v2.txt` (vanilla format, modern key names).

### Dawn (Feather's new launcher)

- `%APPDATA%\.dawn\profiles\<id>\profile.json` lists the profile (`minecraftVersion`, `loader`).
- Each profile has its own game folder: `%APPDATA%\.dawn\profiles\<id>\.minecraft\`. Inside it are the same Feather files as above (`feather/configuration/...`, `feather/mc_options_v2.txt`, `options.txt`).
- Prefer a 1.8.9 profile. Otherwise use the newest one and import only video settings and mods, not version-specific keys.

### Badlion Client

Not installed on the founder's PC. We need a sample settings file before we write this parser. Until then the launcher lists Badlion as "not supported yet" when it finds it.

### Vanilla

- `.minecraft/options.txt`, found with `MinecraftDir::locate` from `mako-assets`. Same format as ours. A 1.8.9 file uses LWJGL 2 key codes; a newer file uses key names.

## Mod mapping

Lunar and Feather IDs on the left, Mako IDs on the right. "check" means the meaning must be confirmed before mapping.

| Mako | Lunar | Feather |
| --- | --- | --- |
| `fps` | `FPS` | `fps` |
| `cps` | `CPS` | `cps` |
| `keystrokes` | `KEYSTROKES` | `keystrokes` |
| `ping` | `PING` | `ping` |
| `direction` | `DIRECTION_HUD` | `direction` |
| `armor_status` | `ARMORSTATUS` | `armorStatus` |
| `potion_status` | `POTION_EFFECTS` | `potionEffects` |
| `coordinates` | `COORDINATES` | `coordinates` |
| `toggle_sprint` | `TOGGLE_SNEAK` (sprint part) | `toggleSprint` |
| `toggle_sneak` | `TOGGLE_SNEAK` | `toggleSprint` (sneak part, check) |
| `freelook` | `FREELOOK` | `perspective` (check) |
| `custom_crosshair` | `CROSSHAIR` | `crosshair` |
| `zoom` | `ZOOM` | `zoom` |
| `item_counter` | `ITEM_COUNTER` | `itemCounter` |
| `playtime` | `PLAYTIME` | `playtime` |
| `day_counter` | `DAY_COUNTER` | none |
| `stopwatch` | `STOPWATCH` | `stopwatch1` |
| `reconnect` | none | `reconnect` |
| `combo_counter` | `COMBO` | `comboDisplay` |
| `clock` | `CLOCK` | `time` |
| `server_address` | `SERVER_ADDRESS` | `serverAddress` |
| `memory` | `MEMORY` | `systemresources` (check) |
| `hurt_cam` | `HURT_CAM` | none |
| `block_outline` | `BLOCK_OUTLINE` | `blockOverlay` |
| `fov_changer` | `FOV` | `fovChanger` |
| `hit_colour` | `HIT_COLOR` | `hitindicator` (check) |
| `nick_hider` | `NICK_HIDER` | `nickHider` |
| `health_indicator` | none (check `NAMETAG`) | `damageIndicator` (check) |
| `cooldowns` | `COOLDOWNS` | none |
| `glint_color` | `GLINT_COLORIZER`, `SHINY_POTS` | `glint` |
| `motion_blur` | `MOTION_BLUR` | `motionBlur` |
| `old_animations` | `ONE_SEVEN_VISUALS` | `animations` |
| `fullbright` | `LIGHTING` (check) | `brightness` |
| `tnt_countdown` | `TNT_COUNTDOWN` | `tnttimer` |
| `environment` | `TIME_CHANGER`, `WEATHER_CHANGER` | `timeChanger`, `weatherchanger` |

Never imported: `REACH_DISPLAY` / `reachDisplay`, `HITBOX` / `hitbox`, `MINIMAP` radar parts, and anything a server would call cheating. Everything else is listed in the summary as "no Mako mod yet".

## HUD positions

Mako stores a `Placement` with `x`, `y` in 0..1 and `scale` in 0.5..3. Lunar and Feather store an anchor plus an offset in scaled GUI pixels. Convert on a reference scaled screen of 480 × 270 (1920 × 1080 at GUI scale 4): anchor point + offset, divided by the screen size, then `Placement::clamped`. Positions are best effort; the summary says so and the player can fix them in the HUD editor.

## Steps

1. **`mako-import` crate** (library, `thiserror`, `serde_json`, depends on `mako-mods`). Finds installs (Windows and Linux paths), reads the allowlisted files, and returns an `ImportReport`: source client and profile, option lines in 1.8.9 `options.txt` format (with key names converted to LWJGL 2 codes), mod changes (enable, placement, simple settings), and a list of items with no Mako equivalent. No writing. Unit tests with small fixtures we write ourselves (never copies of the founder's files).
2. **Apply and Undo** (done, `mako-import` plus launcher commands, no UI).
   - **Plan.** `preview(report, config_dir, player)` turns the report into an `ImportPlan`: items with stable ids (`option:fov`, `key:key.jump`, `mod:zoom`, `mod:zoom:key`, `hud:keystrokes`) in the groups Video, Controls, Mods and HUD. Every item can be switched on or off; all start on. HUD items are marked `best_effort`.
   - **Diff.** Each item has the current Mako value (read from the player's real files) and the imported value, so the UI can show "FOV 70 → 95". Items that would change nothing are marked `unchanged` and are skipped. Everything is serde-serializable for the launcher.
   - **Apply.** `apply(plan, config_dir, player, client_running)`. Options are merged into `options.txt` line by line: matching keys are replaced in place, every other line and the order stay, new keys are appended. Mod changes go through `ModConfig` into `config_dir/mods/<player file>` (`mako_mods::player_file`). Files are written to a temp file in the same folder and renamed. Applying the same plan twice changes nothing the second time and makes no second backup. Server control (`mako:control`) still decides at runtime.
   - **Backups.** Before writing, the exact files that will change are copied to `config_dir/import-backup/<UTC time>-<source>/` (for example `20261120T153012Z-lunar`) with a `manifest.json`: source, profile, time, files (and whether each existed) and the applied item ids. At most 5 backups are kept; the oldest are deleted.
   - **Undo.** `list_backups(config_dir)` (newest first) and `undo(config_dir, backup_id, client_running)`. Undo restores the saved files byte for byte, deletes files the import created, then deletes that backup. Backup ids must match the strict name pattern, and manifest paths may only be `options.txt` or `mods/<name>.json`, so nothing outside the config folder is touched.
   - **Safety.** Apply and Undo refuse to run while Mako Client runs (typed error `ClientRunning`). The config folder must be an absolute path. A broken mod settings file is not overwritten. The source client's folders are only read.
3. **Launcher UI** (done, slimmed after the first founder test: one click only). An "Import from another client" section on the Settings page and a first-start hint on the Play page. Each client with changes has "Import settings" and "Not now"; after an import there is one result line with Undo. Choosing items, the not imported list and past imports are only in the game (step 4). Before this slim-down the launcher card rendered unstyled because of a missing closing brace in `launcher/style.css`. Details: [launcher.md](../launcher.md#settings-import-ui-2026-11-20).
4. **In game** (#332 follow-up). The mod menu has an Import section (Settings, Import): each client has Import settings (one click) and Choose what to import (the full plan with groups, switches, `current → imported`, unchanged and not imported). Detect and the source reading run on a worker thread. Apply is live through `apply_live` (in-memory `options.txt` text and `ModConfig`), with the same backups, so Undo works from the launcher and the game; in game, Undo restores the files and reloads them (`undo_live`). HUD positions apply at once, and the result has Open HUD editor and Undo. The title screen shows the offer at most once, above the logo, with Import settings and Not now; it shares `import-hint.txt` with the launcher.
5. **Later.** Badlion (needs a sample file), Lunar crosshair codes, Feather key codes after the check, an import card in quick setup (#333), and all Lunar profiles once Mako has profiles ([15-in-game-ui.md](../15-in-game-ui.md)).
