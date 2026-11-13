# In-game UI: mod menu, HUD editor, profiles, themes

Planned 2026-11-12 from the founder's review of Lunar and Feather in-game menus. Owner: Eda, with the founder. Ideas only: no icons, art, layouts or code are copied; all assets are our own.

## Goals

- **Easy to understand and fast**, like Feather's mod menu: you see every mod, its state and its settings at a glance.
- **Customize everything on screen**, like Lunar's HUD editor.
- **Themes on top** of all in-game menus, the same themes as the launcher.

## Hub (Right Shift)

- Right Shift opens a small hub over the game: the Mako mark, a big "Mods" button and quick buttons (HUD editor, cosmetics, settings).
- The game stays visible behind it, softly dimmed or blurred.

## Mod menu

- Top tabs: Mods, Settings, and later Cosmetics, Friends, Waypoints.
- Category filters: All, New, HUD, PvP, Server, Performance. Search as you type. Favorites (heart) and a grid or list view.
- One card per mod: name, a live icon or preview, a settings gear and one large state button (Enabled in green or Disabled in neutral). A "New" badge on new mods.
- Mods a server turned off show as disabled with the reason, never hidden (AGENTS.md hard rule 5).
- Opens instantly, works with mouse and keyboard.

## Profiles

- Named profiles (for example Default, PvP, UHC, Skyblock) with different mods, settings and HUD layouts.
- Save as a new profile, rename, and share or import a profile as a code or file.
- Later: switch the profile automatically per server.

## HUD editor

- "Edit HUD layout" shows every HUD element: Mako mods and vanilla parts (scoreboard, boss bar, potion effects, armor, chat).
- Drag freely, scale, hide and reset. Snapping and guides are decided later, after the founder tries it.

## Themes

- Default, Mako (night ocean, default), Sakura (pink trees, falling petals), Winter (snow), and more later.
- A theme sets colors, translucency or blur, corner radius and optional art. It applies to the launcher and the in-game menus alike.

## Order

1. Hub and mod menu with the built-in PvP mods (keystrokes, CPS, FPS, armor status, potion status, coordinates, toggle sprint, freelook).
2. HUD editor.
3. Profiles.
4. Themes in game.
5. Peakstone mods appear in the same menu ([14-peakstone.md](14-peakstone.md)).

## Status (2026-11-12)

Built: the Right Shift hub, the mod menu, built-in mods, the HUD editor and the server control channel ([16-server-mod-control.md](16-server-mod-control.md)). Profiles, themes, favourites, the grid or list switch and cosmetics are not built yet.

- **Code.** `crates/mako-mods`: the mod list (id, name, category, settings, default HUD place), the per-player settings file, the server rules, toggle sprint, freelook and the click counter. `crates/mako-client`: `mods.rs` (state and plugin messages), `hud_mods.rs` (the HUD mods), `mod_menu.rs` (hub, menu, mod settings and HUD editor).
- **Hub.** Right Shift in game opens it in one frame over a dimmed game: the Mako wordmark, a large "Mods" button and three quick buttons (HUD editor, Cosmetics shown as "Soon", Settings). Right Shift closes it from any page; Esc goes back one page.
- **Mod menu.** A dark rounded panel with the wordmark, the tabs Mods and Settings (the active one is white with a soft blue glow), "Edit HUD" and close. Filters are plain text (All, New, PvP HUD, Visual, Performance, Server); typing anywhere searches. Cards show a live preview of the mod in a dark well, the name, the category, one large Enabled (Mako blue) or Disabled (neutral) button and a gear. A mod a server turned off shows a lock, the reason in red and "Disabled by server"; it stays in the grid and in the Server filter. Keyboard: arrows and Tab move the blue focus outline, Enter toggles, Shift+Enter opens the settings, Backspace deletes search text. The wheel scrolls rows.
- **Mod settings.** The gear opens a page with the state button, the description, a row per setting (On/Off buttons, arrows for choices), "Reset settings", "Edit position" and a large live preview.
- **Settings tab.** HUD layout, Minecraft options, reset of the HUD layout, the server rules in plain words and the menu key.
- **HUD editor.** Every enabled HUD mod with an outline (sample content when it is empty, for example no potions). Drag to move, wheel to resize (whole pixel steps, 50 to 200 %), right click to reset, "Done" goes back to the hub. Positions are stored as fractions of the free screen space, so an element at an edge stays at that edge in every window size.
- **Settings file.** `<config dir>/mods/<uuid>.json` (or `offline-<name>.json` without a session). JSON with a version, then per mod `enabled`, `settings` and `hud` (`x`, `y`, `scale`). Loading never fails: a broken file, wrong types, unknown ids, out-of-range numbers and files over 256 KiB fall back to defaults. Saving writes a temporary file and renames it. All mods are off by default.
- **HUD mods.** Drawn with the vanilla font at GUI scale, hidden with F1 and while F3 is open. Keystrokes (W A S D, mouse buttons with optional CPS, space bar), CPS (left and right), FPS, Armor status (armor and held item with durability), Potion status (vanilla icons from the player's jar, name, level, time left from the server's duration), Coordinates (X, Y, Z and facing), Toggle sprint status text.
- **Toggle sprint.** Pressing the sprint key flips a latch; while it is on, the physics gets "sprint key down", exactly as if the key were held, and nothing while a screen is open (vanilla releases keys then). Checked against the real client: [16-server-mod-control.md](16-server-mod-control.md#tests).
- **Freelook.** Hold (or toggle) Left Alt, C, V, mouse 4 or mouse 5. Mouse movement then turns only the camera; the player keeps its yaw and pitch, so movement, attacks and rotation packets do not change. First person switches to the back view while it is held (setting). It ends when a server turns it off, when a screen opens and when the key is released.

## 1.8.9 mod additions (2026-11-13)

- **Zoom.** Hold C to zoom, then scroll up to zoom in or down to zoom out. The settings show the selected key and flag conflicts with enabled Freelook bindings. Gameplay bindings and Freelook take priority when keys are shared. Set the starting field of view from 10% to 75% (35% by default), turn off scroll adjustment to keep the wheel on the hotbar, or turn off smoothing for instant zoom. Wheel adjustments carry over between holds and reset to the starting value on disconnect, server lock, or a settings reset. Opening a screen, losing focus or a server lock ends the zoom immediately.
- **Custom crosshair.** Choose a cross, gapped cross or dot, then set its size, color and optional black outline. Adjust line thickness for either cross and the center gap for the gapped cross. The settings page previews the result on light and dark backgrounds.
- **Ping.** Shows the latency reported in the server's player list. The label, color thresholds and background are optional. Choose whether to display `-- ms` or hide the HUD when the server has no latency value.
- **Direction.** Choose the direction name and world axis, eight compass points, or a heading in degrees clockwise from north. Both this HUD and Ping can be moved and scaled in the HUD editor.

Click a mod card to open its settings. The enable button on the card toggles the mod directly.

The built-in catalog, per-player settings, HUD drawing and server controls cover these native Rust mods. Third-party mods require a separate sandbox and API.

Screenshots (1280x720, GUI scale 3, `mako-client --screenshot out.png --scene <name> [--cursor X,Y]`):

| Scene | Picture |
| --- | --- |
| `mods-hub` | [hub](images/mods-hub.png) |
| `mods-menu` | [mod menu](images/mods-menu.png) |
| `mods-server` | [server rules](images/mods-server.png) |
| `mods-settings` | [mod settings](images/mods-settings.png) |
| `mods-hud` | [HUD mods in game](images/mods-hud.png) |
| `hud-editor` | [HUD editor](images/mods-hud-editor.png) |
