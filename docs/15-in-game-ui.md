# In-game UI: mod menu, HUD editor, profiles, themes

Planned 2026-11-12 from the founder's review of Lunar and Feather in-game menus. Owner: Eda, with the founder. Ideas only: no icons, art, layouts or code are copied; all assets are our own.

## Goals

- **Easy to understand and fast**, like Feather's mod menu: you see every mod, its state and its settings at a glance.
- **Customize everything on screen**, like Lunar's HUD editor.
- **Themes** for the client menus, with a preview before selecting a preset. For now there are two: Default and Sakura.

## Mod menu

The brand looks the same as in the launcher everywhere the name appears: the shark mark from `launcher/assets/mark.svg` next to MAKO CLIENT in Tektur (weight 650, 0.16 em letter spacing, CLIENT in `#5aa2ff`). The title screen shows it large and centred with a soft drop shadow so it stays readable on bright wallpapers, and the mod window shows it at the top left. The brand follows the theme: Default uses a white shark with blue shading and a blue CLIENT, Sakura a pale pink shark with rose shading and a pink CLIENT. The middle of the HUD editor shows the shark mark alone. Code: `crates/mako-client/src/brand.rs`.

Right Shift opens the HUD editor. Its middle shows the large shark mark (no name), centred above a round dark glass Mods button with a cart (shop) icon on its left and a shirt (cosmetics) icon on its right. The side icons have no box; hovering shows a round glass behind them, and hovering Mods shows a thin accent edge. Shop and cosmetics say "Coming soon". Losing window focus (alt-tab) while this screen or Options is open only releases the cursor; it does not open the pause menu under it. There is no bar at the top. Choose Mods to open the mod window: a compact centred glass window (translucent panel and cards over the blurred game) with the brand at the top left, the Mods, Settings and Themes tabs and a close button. A sidebar lists the categories (All, Favorites, HUD, Visual, Server) with a count and ends with Edit HUD. The grid shows one card per mod: the name at the top left, a heart button at the top right, the mod's own line icon in the middle, and at the bottom an Enabled or Disabled bar with a settings gear on its right. A card's edge shows only at its top-left and bottom-right corners and fades along the sides (accent when enabled, grey when disabled); hovering shows the whole edge and the one-line description. A favourite shows a filled red heart. Favourite mods come first in the grid and have their own category. Mods disabled by a server stay listed with a Locked bar and the server's reason.

## Profiles

- Named profiles (for example Default, PvP, UHC, Skyblock) with different mods, settings and HUD layouts.
- Save as a new profile, rename, and share or import a profile as a code or file.
- Later: switch the profile automatically per server.

## HUD editor

- "Edit HUD" shows the enabled Mako HUD widgets.
- Drag to move, drag a corner handle or scroll to resize and right click to reset a widget. The wheel changes the size by 1 %, or by 10 % with Shift.
- Widgets draw over the middle brand and Mods button and can go anywhere, also in the middle. While a widget is dragged, the middle stays visible but fades to 40 % in 0.16 s; it comes back when the drag ends. A click on a widget never presses a button under it.
- Blur, Guides and Snap are switches on the Settings tab. Blur softens the world behind menus. Guides appear only while dragging near a screen center or edge, or in line with another widget. Snap aligns widgets to those anchors and to the edges and centres of the other widgets (side by side with a 2-pixel gap, or lined up).

## Themes

- Open Themes from the title screen or the Mods menu. Choose Default (dark grey glass with the blue brand accent) or Sakura (translucent pink panels). On 2026-11-13 the founder cut the list to these two; a saved Graphite, Ocean, Matcha, Lavender or Ember theme loads as Default.
- The selected theme is saved per player and applies to the title screen, the Mods menu and the HUD editor.
- Every other screen keeps the vanilla 1.8.9 look: the server list, Add Server, Direct Connect, connecting, disconnected, Options, Video Settings, Controls, Music & Sound and the pause menu. They use the dirt background (a dark overlay in game), the button and slider pictures from the player's jar and the vanilla font.
- Title screen: the brand, then Multiplayer, Demo World and Themes, and Options... and Quit Game side by side, in the vanilla 1.8.9 places. The buttons are square and almost opaque (86 %) in the theme colour over the wallpaper, with a black outline, a thin light edge and the vanilla font. On hover the edge turns white and the text yellow, as in vanilla (Sakura: pink edge, pale pink text).
- Wallpapers: the 16 landscape pictures from [the wallpaper gallery](images/wallpapers/README.md) ship inside the client. The Themes tab shows a live preview of the title screen (wallpaper, brand and buttons in the chosen theme) with the Default and Sakura tiles under it, and a Wallpaper list on the right with one chip per choice: Match theme (default: each theme shows its own landscape, for example Sakura shows the blossoms), None, Panorama, or any of the 16. Panorama spins the six title panorama faces from the player's 1.8.9 jar behind the title screen and the server list (softly blurred, with a light overlay); without the jar it falls back to the theme wallpaper. The title screen shows the wallpaper in full (slightly darkened for the text); Themes opened from the title screen draws it in full behind its window so the title buttons do not show through; in game it shows behind the mod window at 60 % over the blurred world. The HUD editor never shows it. Pictures are decoded on a background thread, halved to at most 2048 pixels wide, fade in over 0.35 s and fill the screen without stretching. The choice is saved as `wallpaper` in the settings file.

## Order

1. Mod menu with the built-in PvP mods (keystrokes, CPS, FPS, armor status, potion status, coordinates, toggle sprint, freelook).
2. HUD editor.
3. Profiles.
4. Themes in game.
5. Peakstone mods appear in the same menu ([14-peakstone.md](14-peakstone.md)).

## Status (2026-11-12)

Built: the Right Shift mod menu, built-in mods, the HUD editor and the server control channel ([16-server-mod-control.md](16-server-mod-control.md)). Profiles, the grid or list switch and cosmetics are not built yet.

- **Code.** `crates/mako-mods`: the mod list (id, name, category, settings, default HUD place), the per-player settings file, the server rules, toggle sprint, freelook and the click counter. `crates/mako-client`: `mods.rs` (state and plugin messages), `hud_mods.rs` (the HUD mods), `mod_menu.rs` (menu, mod settings and HUD editor).
- **Mod menu.** The window uses the selected theme; labels on tabs and buttons are small letter-spaced capitals. The grid shows four cards per row at 16:9 (fewer in narrow windows), each with name, heart, icon, state bar and gear. Keyboard arrows or Tab move focus, Enter activates a control and Shift+Enter opens the focused mod's settings. The wheel scrolls the grid.
- **Mod settings.** The gear (or a click on the card) opens a page with the mod icon, the Enabled or Disabled state, the description, a row per setting (On/Off buttons, arrows for choices), "Reset settings", "Edit position" and a preview for HUD mods.
- **Settings tab.** HUD layout, Minecraft options, reset of the HUD layout, the server rules in plain words and the menu key.
- **HUD editor.** Every enabled HUD mod has an outline and four corner handles, with sample content for empty widgets. Drag a corner handle or use the wheel to resize (1 % steps, 10 % with Shift, 50 to 300 %, the opposite corner stays put). Escape or Right Shift return to the game. Positions are stored as fractions of the free screen space. A widget snapped to the center or an edge keeps that alignment when the window or widget changes size.
- **Settings file.** `<config dir>/mods/<uuid>.json` (or `offline-<name>.json` without a session). JSON with a version, a menu theme, editor preferences, then per mod `enabled`, `favorite` (only when true), `settings` and `hud` (`x`, `y`, `scale`). Text HUD mods and Keystrokes have a Blur behind setting (off by default): their background then shows the blurred game, which costs three extra full-screen passes per frame while any such mod is on. Loading never fails: a broken file, wrong types, unknown ids, out-of-range numbers and files over 256 KiB fall back to defaults. Saving writes a temporary file and renames it. All mods are off by default.
- **HUD mods.** Drawn with the vanilla font at GUI scale, hidden with F1 and while F3 is open. Keystrokes (W A S D, mouse buttons with optional CPS, space bar), CPS (left and right), FPS, Armor status (armor and held item with durability), Potion status (vanilla icons from the player's jar, name, level, time left from the server's duration), Coordinates (X, Y, Z and facing), Toggle sprint status text.
- **Toggle sprint.** Pressing the sprint key flips a latch; while it is on, the physics gets "sprint key down", exactly as if the key were held, and nothing while a screen is open (vanilla releases keys then). Checked against the real client: [16-server-mod-control.md](16-server-mod-control.md#tests).
- **Freelook.** Hold (or toggle) Left Alt, C, V, mouse 4 or mouse 5. Mouse movement then turns only the camera; the player keeps its yaw and pitch, so movement, attacks and rotation packets do not change. First person switches to the back view while it is held (setting). It ends when a server turns it off, when a screen opens and when the key is released.

## 1.8.9 mod additions (2026-11-13)

- **Zoom.** Hold C to zoom, then scroll up to zoom in or down to zoom out. The settings show the selected key and flag conflicts with enabled Freelook bindings. Gameplay bindings and Freelook take priority when keys are shared. Set the starting field of view from 10% to 75% (35% by default), turn off scroll adjustment to keep the wheel on the hotbar, or turn off smoothing for instant zoom. Wheel adjustments carry over between holds and reset to the starting value on disconnect, server lock, or a settings reset. Opening a screen, losing focus or a server lock ends the zoom immediately.
- **Custom crosshair.** Draw in white on a 15 × 15 grid. Left drag paints and right drag erases. Clear starts with an empty grid and Reset restores a white cross. The preview updates while drawing. Existing preset settings are used until the first edit. The drawing is saved as fifteen row masks in the mod's optional `pixels` field.
- **Ping.** Shows the latency reported in the server's player list. The label, color thresholds and background are optional. Choose whether to display `-- ms` or hide the HUD when the server has no latency value.
- **Direction.** Choose the direction name and world axis, eight compass points, or a heading in degrees clockwise from north. Both this HUD and Ping can be moved and scaled in the HUD editor.
- **Item counter.** Choose arrows, golden apples, ender pearls, potions or snowballs. The HUD shows the item's icon beside its count across the main inventory and hotbar. It combines variants of the chosen item and displays zero when none remain.
- **Playtime.** Shows time since entering the current world or joining the server, including time in menus. It starts over on the next join.

The built-in catalog, per-player settings, HUD drawing and server controls cover these native Rust mods. Third-party mods require a separate sandbox and API.

Screenshots (1280x720, GUI scale 3, `mako-client --screenshot out.png --scene <name> [--cursor X,Y]`):

| Scene | Picture |
| --- | --- |
| `title` | [title screen with the brand, the Default wallpaper and square buttons](images/title.png) |
| `title-sakura` | [title screen in Sakura](images/title-sakura.png) |
| `servers` | [vanilla server list with a favicon, the default picture and a LAN world](images/servers.png) |
| `servers-drag` | server list with a row mid-drag and the drop indicator |
| `servers-hover` | server list with the move-up and move-down arrows on a hovered icon |
| `title-panorama` | [title screen over the spinning 1.8.9 panorama](images/title-panorama.png) |
| `servers-panorama` | server list over the spinning 1.8.9 panorama |
| `pause` | [vanilla pause menu](images/pause.png) |
| `options-title` | [vanilla Options from the title screen](images/options-title.png) |
| `mods-menu` | [mod menu](images/mods-menu.png) |
| `mods-mixed` | [mod menu with some mods off and two favourites](images/mods-mixed.png) |
| `mods-general` | [Settings tab](images/mods-general.png) |
| `mods-glass` | [HUD mods with Blur behind](images/mods-glass.png) |
| `mods-sakura` | mod menu in Sakura with its wallpaper |
| `themes` | Themes tab in Default |
| `themes-sakura` | [Themes tab in Sakura with the preview and the Wallpaper list](images/themes-sakura.png) |
| `themes-title` | Themes opened from the title screen, in Sakura |
| `mods-server` | [server rules](images/mods-server.png) |
| `mods-settings` | [mod settings](images/mods-settings.png) |
| `mods-hud` | [HUD mods in game](images/mods-hud.png) |
| `hud-editor` | [HUD editor](images/mods-hud-editor.png) |
| `hub-sakura` | HUD editor in Sakura with all HUD mods |
| `hud-editor-sakura` | [HUD editor in Sakura while a widget is dragged](images/mods-hud-editor-drag.png) |
| `hud-editor-resize` | [HUD editor with FPS at 300 %](images/mods-hud-editor-resize.png) |
| `crosshair-editor` | [crosshair editor](images/mods-crosshair.png) |
