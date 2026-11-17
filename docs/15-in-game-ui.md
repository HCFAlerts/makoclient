# In-game UI: mod menu, HUD editor, profiles, themes

Planned 2026-11-12 from the founder's review of Lunar and Feather in-game menus. Owner: Eda, with the founder. Ideas only: no icons, art, layouts or code are copied; all assets are our own.

## Goals

- **Easy to understand and fast**, like Feather's mod menu: you see every mod, its state and its settings at a glance.
- **Customize everything on screen**, like Lunar's HUD editor.
- **Themes** for the client menus. There are two (Dark and Sakura); a theme only picks the wallpaper. The menu itself is always neutral dark glass with white text and one accent colour.

## Mod menu

The brand looks the same as in the launcher everywhere the name appears: the shark mark from `launcher/assets/mark.svg` next to MAKO CLIENT in Tektur (weight 650, 0.16 em letter spacing, CLIENT in `#5aa2ff`). The title screen shows it large and centred with a soft drop shadow so it stays readable on bright wallpapers, and the mod window shows it at the top left. The brand looks the same in both themes: a white shark with blue shading and a blue CLIENT. The middle of the HUD editor shows the shark mark alone. Code: `crates/mako-client/src/brand.rs`.

Right Shift opens the HUD editor. Its middle shows the large shark mark (no name), centred above a round dark glass Mods button with a cart (shop) icon on its left and a shirt (cosmetics) icon on its right. The side icons have no box; hovering shows a round glass behind them, and hovering Mods shows a thin accent edge. Shop and cosmetics say "Coming soon". Losing window focus (alt-tab) while this screen or Options is open only releases the cursor; it does not open the pause menu under it. There is no bar at the top. Choose Mods to open the mod window: a compact centred window with a larger brand at the top left, the Mods and Settings tabs and a close button. Everything except the brand is about 11 % smaller than before (the menu is laid out for a 405-unit tall screen instead of 360). The panel is transparent by default: its background is the theme wallpaper, blurred and darkened, drawn only inside the panel with rounded corners (or a dark tint when the wallpaper is off), over the blurred game. A sidebar lists the categories (All, Favorites, Enabled, HUD, Visual, Server) with a count; Enabled shows the mods you switched on, also those a server has locked. The HUD mods stay drawn behind the window with sample content, so a mod you switch on appears at once. The window has no Edit HUD button: Right Shift opens the HUD editor, and a mod page has Edit position. The grid shows one card per mod: the name at the top left, a heart button at the top right, the mod's own line icon in the middle, and at the bottom an Enabled or Disabled bar with a settings gear on its right. A card is almost invisible: no fill and a thin faint edge. Hovering fills it and draws the full edge (accent when enabled, grey when disabled) and shows the one-line description. A favourite shows a filled red heart. Favourite mods come first in the grid and have their own category. Mods disabled by a server stay listed with a Locked bar and the server's reason.

## Profiles

- Named profiles (for example Default, PvP, UHC, Skyblock) with different mods, settings and HUD layouts.
- Save as a new profile, rename, and share or import a profile as a code or file.
- Later: switch the profile automatically per server.

## HUD editor

- "Edit HUD" shows the enabled Mako HUD widgets. With no HUD mod on, one line under the hub buttons says to turn one on in the mod menu; there is no other hint text.
- Drag to move, drag a corner handle or scroll to resize and right click to reset a widget. The wheel changes the size by 1 %, or by 10 % with Shift.
- The arrow keys move the widget under the cursor by one GUI pixel, or by ten with Shift.
- Ctrl+Z undoes the last move, resize, nudge or reset, up to 64 steps back. One scroll on a widget is one step, and a click that does not move a widget is none. The history lasts while the game runs.
- Widgets draw over the middle brand and Mods button and can go anywhere, also in the middle. While a widget is dragged, the middle stays visible but fades to 40 % in 0.16 s; it comes back when the drag ends. A click on a widget never presses a button under it.
- While the cursor is over a widget, a small gear on a dark backing shows inside its bottom-right corner. The gear opens that mod's settings; Back returns to the HUD editor.
- Blur, Guides and Snap are switches on the Settings tab. Blur softens the world behind menus. Guides appear only while dragging near a screen center or edge, or in line with another widget. Snap aligns widgets to those anchors and to the edges and centres of the other widgets (side by side with a 2-pixel gap, or lined up).

## Themes

- Theme is one row in the Settings tab (Dark or Sakura). Opening Themes from the title screen shows only the Appearance part of the Settings tab. There is no Themes tab any more (2026-11-14). A saved Graphite, Ocean, Matcha, Lavender or Ember theme loads as Dark (saved as `Default`).
- No pink: both themes use the same neutral dark glass, white text and one calm accent. The accent is ocean blue-cyan `#27a9e1` by default and can be changed in Settings (eight presets or the colour picker). It is saved as `accent`.
- The selected theme, wallpaper switch, accent and panel opacity (`panel_opacity`, 0 % by default) are saved per player and apply to the title screen, the Mods menu and the HUD editor.
- Every other screen keeps the vanilla 1.8.9 look: the server list, Add Server, Direct Connect, connecting, disconnected, Options, Video Settings, Controls, Music & Sound and the pause menu. They use the dirt background (a dark overlay in game), the button and slider pictures from the player's jar and the vanilla font.
- Disconnect screens (Connection Lost and Failed to connect) on a multiplayer server show a Reconnect button directly above Back to server list. One click starts one connection attempt to the same address and port the player last joined (Join Server or Direct Connect); there is no automatic retry. Leaving the in-memory singleplayer world never shows it. A server can hide the button with the `reconnect` id in the server mod-control channel ([16-server-mod-control.md](16-server-mod-control.md)); the player cannot turn it on or off. The text block moves up 24 px while the button is shown.
- Title screen: the brand, then Singleplayer, Multiplayer and Themes (plus Demo World in dev builds), and Options... and Quit Game side by side, in the vanilla 1.8.9 places. Singleplayer opens the world list. The buttons are square and almost opaque (86 %) dark glass over the wallpaper, with a black outline, a thin light edge and the vanilla font. On hover the edge turns white and the text yellow, as in vanilla.
- World list (2026-11-14): Singleplayer opens Select World in the vanilla look: dirt background, a 305 px list with three lines per row (name, folder and last-played time, game mode; a damaged world shows its error in red and cannot be played), Play Selected World and Create New World above Rename, Delete and Cancel. Create New World has a name field (with the folder it will use), a seed field (blank is random, a number is used as is, other text is hashed like Java's `String.hashCode`) and a Survival or Creative button; it starts the world straight away. Rename and Delete (with an "Are you sure" screen) work on the selected row. Enter plays, Escape goes back, double-click plays, Up and Down select, the wheel scrolls. Screenshots: [list](images/worlds.png), [create](images/worlds-create.png), [delete](images/worlds-delete.png). Checked in screenshots and unit tests only, not compared with a real 1.8.9 screen.
- Wallpapers: two pictures ship inside the client ([gallery](images/wallpapers/README.md)): Graphite for Dark and Sakura for Sakura. The other 14 were removed on 2026-11-14; an old saved name loads as "Match theme". The Wallpaper row in Settings picks Picture, Panorama or Off. Panorama spins the six title panorama faces from the player's 1.8.9 jar behind the title screen and the server list (softly blurred, with a light overlay); without the jar it falls back to the theme picture, and in game the mod window then shows only its dark tint. The title screen shows it in full and sharp. In game it is drawn only inside the mod window: shrunk to at most 480 pixels wide and box-blurred three times on a background thread, then darkened, with rounded corners. The HUD editor never shows it. Pictures fade in over 0.35 s and fill their area without stretching. The choice is saved as `wallpaper`.

## Settings tab and mod settings (2026-11-14)

- **Settings tab.** Grouped sections with a label and a short hint on every row. Appearance: Theme (Dark or Sakura), Wallpaper (Picture, Panorama or Off), Accent color (eight presets and a swatch that opens the colour picker), Panel opacity (slider, 0 % shows only the picture). HUD editor: Blur behind menus, Alignment guides, Snap while dragging (switches) and Reset HUD layout. The Minecraft options button, the HUD layout Edit button and the Server rules line were removed on 2026-11-14; Options is on the pause menu and the title screen.
- **Controls.** Real switches (pill track with a knob), sliders that can be clicked or dragged, arrow pickers for choices, key chips and colour swatches. The colour picker is a small popover with eight presets and Hue, Saturation and Brightness sliders (plus Opacity for background and border colours). A click outside or Esc closes it.
- **Mod settings.** The page lists Options (the mod's own settings) and Style. It scrolls with the wheel when it is longer than the window. Every HUD mod has the same Style rows: Background, Blur behind, Background color, Text color, Border, Border color, Match theme and Scale (50 to 300 %, the same value the HUD editor changes). Match theme draws the labels (for example "FPS", "ms", "X") and the border in the accent colour. Colours are saved as `#rrggbbaa` strings. The preview and the Reset and Edit position buttons are on the right.
- **Free keybinds.** Freelook and Zoom keys are chips. Click the chip, then press any key or mouse button; holding one key and pressing a second makes a two-key combo (for example Left Ctrl + C, the second key triggers while the first is held). Esc cancels, Backspace or Delete clears the bind, Right Shift cannot be bound. Binds are saved as one or two LWJGL key codes (mouse buttons as -100 + button); the old names ("Left Alt", "C", "V", "Mouse 4", "Mouse 5") still load.

## Screenshot panel (2026-11-16)

- **What it does.** F2 saves the screenshot as before (same file name, same `screenshots` folder, same chat line) and shows a small dark glass panel at the top right, under the place of the achievement toast: the title, the file name and two buttons, Copy and Open. A thin accent line at the bottom runs down while the panel waits. It is built for issue #188.
- **Publish** uploads the PNG to `https://shots.makoclient.com/upload` (constant `UPLOAD_URL` in `screenshot_upload.rs`) only when the player clicks it. The request is one POST with the PNG as body and `Content-Type: image/png`: no cookies, no account data, no token, no player name. The panel shows "Uploading...", then "Link copied, valid 24 h" (the link goes to the clipboard and a chat line shows it) or a short error. A second click after success only copies the link again. The server (`services/shots-worker/`) strips metadata, keeps the picture for 24 hours, has a per-IP rate limit and a report button on the share page.
- **Copy** puts the picture on the system clipboard as an image. **Open** opens the saved file with the default app of the system (`rundll32` on Windows, `xdg-open` on Linux). A result line replaces the file name: "Copied to the clipboard", or a short error in red ("The clipboard is busy", "Cannot open the file"). A failed save shows its error in the panel too.
- **Mouse.** The panel never takes the mouse and never blocks game input. While the cursor is grabbed, clicks go to the game. The buttons work when the cursor is free: open the chat (T) or the pause menu (Esc) and click. A click on the panel is used by the panel; a click anywhere else is not. Hovering the panel keeps it open.
- **Time.** The panel shows for 6 seconds after the file is saved. Pressing a button starts the 6 seconds again.
- **Cost.** Nothing runs per frame while the panel is not shown (one check). The PNG file is written on a short-lived thread, so the frame is not stalled; the screenshot read-back from the GPU is unchanged. Copy runs on one clipboard thread that starts at the first Copy and keeps the clipboard owner alive (needed on X11 and Wayland, where the data lives in the app that set it). A second F2 while the first file is still being written replaces the panel; both files are saved.
- **Code.** `crates/mako-client/src/screenshot_panel.rs` (state, layout, drawing), `image_clipboard.rs` (clipboard thread, `arboard` with its `image-data` feature) and `links.rs` (`open_file`) and `screenshot_upload.rs` (upload request, tested against a mock server on 127.0.0.1). Snapshot: `--scene screenshot-panel [--cursor X,Y]`.
- **Checked** in unit tests (state and timeout, button rectangles, names, errors; the clipboard is replaced by a test sink) and in the offscreen picture only. Not tested in the running game; Copy and Open are not tested on Linux.

## Order

1. Mod menu with the built-in PvP mods (keystrokes, CPS, FPS, armor status, potion status, coordinates, toggle sprint, toggle sneak, freelook).
2. HUD editor.
3. Profiles.
4. Themes in game.
5. Peakstone mods appear in the same menu ([14-peakstone.md](14-peakstone.md)).

## Status (2026-11-12)

Built: the Right Shift mod menu, built-in mods, the HUD editor and the server control channel ([16-server-mod-control.md](16-server-mod-control.md)). Profiles, the grid or list switch and cosmetics are not built yet.

- **Code.** `crates/mako-mods`: the mod list (id, name, category, settings, default HUD place), the per-player settings file, the server rules, toggle sprint, toggle sneak, freelook and the click counter. `crates/mako-client`: `mods.rs` (state and plugin messages), `hud_mods.rs` (the HUD mods), `mod_menu.rs` (menu, mod settings and HUD editor).
- **Mod menu.** The window uses the selected theme; labels on tabs and buttons are small letter-spaced capitals. The grid shows four cards per row at 16:9 (fewer in narrow windows), each with name, heart, icon, state bar and gear. Keyboard arrows or Tab move focus, Enter activates a control and Shift+Enter opens the focused mod's settings. The wheel scrolls the grid.
- **Mod settings.** The gear (or a click on the card) opens a page with the mod icon, the Enabled or Disabled state, the description, a row per setting (switches, sliders, arrows for choices, key chips, colour swatches), Reset, Edit position and a preview. HUD mods preview their widget; Health indicator, Hit colour, Nick hider, Block outline, Hurt cam, Motion blur, Fullbright and Glint color draw a small scene that follows their settings (`crates/mako-client/src/mod_preview.rs`); the other mods show their icon and description. Snapshot of any mod page: `--scene mod-<id>`, for example `--scene mod-health_indicator`. See "Settings tab and mod settings" above.
- **Settings tab.** Appearance, HUD editor and Game sections; see above.
- **HUD editor.** Every enabled HUD mod has an outline and four corner handles, with sample content for empty widgets. Drag a corner handle or use the wheel to resize (1 % steps, 10 % with Shift, 50 to 300 %, the opposite corner stays put). Escape or Right Shift return to the game. Positions are stored as fractions of the free screen space. A widget snapped to the center or an edge keeps that alignment when the window or widget changes size.
- **Settings file.** `<config dir>/mods/<uuid>.json` (or `offline-<name>.json` without a session). JSON with a version, a menu theme, editor preferences, then per mod `enabled`, `favorite` (only when true), `settings` and `hud` (`x`, `y`, `scale`). Text HUD mods and Keystrokes have a Blur behind setting (off by default): their background then shows the blurred game, which costs three extra full-screen passes per frame while any such mod is on. Loading never fails: a broken file, wrong types, unknown ids, out-of-range numbers and files over 256 KiB fall back to defaults. Saving writes a temporary file and renames it. All mods are off by default.
- **HUD mods.** Drawn with the vanilla font at GUI scale, hidden with F1 and while F3 is open. Keystrokes (W A S D, mouse buttons with optional CPS, space bar), CPS (left and right), FPS, Armor status (armor and held item with durability), Potion status (vanilla icons from the player's jar, name, level, time left from the server's duration), Coordinates (X, Y, Z and facing), Toggle sprint and Toggle sneak status text.
- **Toggle sprint.** Pressing the sprint key flips a latch; while it is on, the physics gets "sprint key down", exactly as if the key were held, and nothing while a screen is open (vanilla releases keys then). Checked against the real client: [16-server-mod-control.md](16-server-mod-control.md#tests).
- **Toggle sneak.** Pressing the sneak key flips a latch that holds the vanilla sneak input, so movement and packets match a player holding shift. The status text shows "[Sneaking (Toggled)]" while it is on. It is released when a screen opens, the window loses focus, a server turns it off, the player dies or leaves, and it is never toggled while flying (the held key then works as usual). Off by default.
- **Freelook.** Hold, toggle or snap with any key, mouse button or two-key combo (Left Alt by default). Snap: one press switches to the back view and the next press returns to the perspective you had; the camera turns as in toggle mode. Mouse movement then turns only the camera; the player keeps its yaw and pitch, so movement, attacks and rotation packets do not change. First person switches to the back view while it is held (setting). It ends when a server turns it off, when a screen opens and when the key is released.

## Player mods (2026-11-14)

- **Health indicator.** Off by default. Shows the health of other players under their name tag and, with "Show above mobs" (on by default), above mobs; "Show on players" turns the player part off. Health is drawn as hearts (one heart per two points, rounded up, up to ten) or as a number (rounded up). Colour: green above 60 %, yellow above 30 %, red below, of 20 points. Only the health the server sends in entity metadata is used; without it nothing is drawn. On players it is hidden wherever the name tag is hidden and moves with it. Above a mob it sits under the mob's custom name, if one is shown, and it is hidden for invisible and ridden mobs, beyond 64 blocks and with F1. It changes no packet.
- **Fullbright.** Off by default. Lights the world as if every block had full light: brightness 10 to 100 % (default 100 %) mixes the normal light toward full light, the same way the night vision effect does, and the stronger of the two wins. Sky and fog keep their normal colour. An optional toggle key (none by default) turns the mod on and off in game. Rendering only; a server can turn it off.
- **Cooldowns.** Off by default. A HUD widget with a timer per item: an ender pearl (15 s by default) and a golden apple (off by default). Each timer starts when you right-click with the item in hand, and the widget shows the item icon and seconds left. Set a timer to 0 to hide it. The timers reset when you respawn or leave the server. Approximation: the client has no cooldown rule for these items in 1.8.9, so the timer runs from your right-click. A pearl thrown at a block, or an apple you cannot eat at full hunger, still starts the timer. No packet changes.

## F3 debug screen (2026-11-14)

- **Layout.** Follows the 1.8.9 debug screen: left side with the version line, fps and chunk updates, chunk render counts, entities, particles, chunk cache, position, block, chunk, facing, biome, light and the looked-at block; right side with memory, CPU, display, GPU and the targeted block. Lines are drawn with the vanilla font on translucent grey, and the right side is cut with "..." when it would reach the left column.
- **Honest sources.** Memory is the process resident size on Linux (Windows shows unknown). CPU and RAM come from `/proc`, or the `PROCESSOR_IDENTIFIER` variable on Windows. GPU name and backend come from wgpu.
- **Keys.** F3 toggles the screen. F3 held with B toggles hitboxes (white boxes around entities) and with G toggles chunk borders (green boxes around the loaded chunks within 4 chunks). Both are client-only and change nothing in the game.
- **Code.** `crates/mako-client/src/debug_screen.rs` (line text, sampling of the world, system readings) and `hud.rs` (drawing). The renderer adds `Boxes::wire` for the outlines.

## 1.8.9 mod additions (2026-11-13)

- **Zoom.** Hold C to zoom, then scroll up to zoom in or down to zoom out. The settings show the selected key and flag conflicts with enabled Freelook bindings. Gameplay bindings and Freelook take priority when keys are shared. Set the starting field of view from 10% to 75% (35% by default), turn off scroll adjustment to keep the wheel on the hotbar, or turn off smoothing for instant zoom. Wheel adjustments carry over between holds and reset to the starting value on disconnect, server lock, or a settings reset. Opening a screen, losing focus or a server lock ends the zoom immediately.
- **Custom crosshair.** Draw in white on a 15 × 15 grid. Left drag paints and right drag erases. Clear starts with an empty grid and Reset restores a white cross. The preview updates while drawing. Existing preset settings are used until the first edit. The drawing is saved as fifteen row masks in the mod's optional `pixels` field.
- **Ping.** Shows the latency reported in the server's player list. The label, color thresholds and background are optional. Choose whether to display `-- ms` or hide the HUD when the server has no latency value.
- **Direction.** Choose the direction name and world axis, eight compass points, or a heading in degrees clockwise from north. Both this HUD and Ping can be moved and scaled in the HUD editor.
- **Item counter.** Choose arrows, golden apples, ender pearls, potions or snowballs. The HUD shows the item's icon beside its count across the main inventory and hotbar. It combines variants of the chosen item and displays zero when none remain.
- **Playtime.** Shows time since entering the current world or joining the server, including time in menus. It starts over on the next join.
- **Combo counter.** Counts your hits on players in a row. A hit counts when the target is hurt within one second of your attack, and the count resets when you are hurt or after two seconds without a hit. It only reads the hurt animation the server already sends; no packet changes. Hide the counter at zero if you want it to appear only during a combo.
- **Clock.** Shows the local time in 24-hour or 12-hour format, with optional seconds.
- **Server address.** Shows the address you joined. It stays hidden in singleplayer unless "Show Singleplayer" is on, which shows the word "Singleplayer" instead.
- **Memory.** Shows the game process's resident memory in MB, refreshed once per second. Only Linux reads it; elsewhere it shows `--`.
- **Hurt cam.** Scales the camera roll shown when you take damage. 100% (the default) is the vanilla tilt, 0% turns it off. Off or server-locked keeps the vanilla tilt.
- **Block outline.** Sets the colour (with alpha) and line thickness of the block selection outline. Turn on fill to tint the selected faces with a second color (white at 20% by default). Off or server-locked keeps the vanilla dark translucent outline.
- **FOV changer.** Two toggles, both on by default: hide the field of view change from sprinting, and hide the change from speed and slowness effects. Only the camera changes; movement and packets are untouched. Off or server-locked keeps the vanilla field of view.
- **Hit colour.** Sets the colour and strength of the red flash on hurt entities. The default red at 30% is the vanilla flash. Off or server-locked keeps the vanilla flash.
- **Nick hider.** Replaces your own name with a custom text (default "You") in chat, titles, action bar, your name tag, tab list and scoreboard sidebar. You set the text in the mod menu; `&` plus a colour code gives a colour. Only what your screen draws changes: the name in packets and the server's view stay the same. Matching is by whole name only, so "Notchy" is not changed, and colour codes around the name do not stop a match. The "Hide skin" option shows the default Steve or Alex for you. Off by default.
- **Glint color.** Picks the color of the enchantment glint (default is the vanilla purple) and a strength from 20 % to 200 %. The color applies to every glint: inventory and hotbar items, the first person hand, held items and armor in third person, and dropped items. "Shiny potions" adds the glint to every potion, also water bottles. Rendering only; with the mod off or turned off by a server the glint is vanilla. Snapshots: `--scene item-glint-green`, `--scene hand-glint-green`.
- **Motion blur.** Off by default. Blends each frame of the 3D world (including the hand) with the result of the previous frame; strength 1 to 10 (default 5) sets how much of the old frame stays, scaled by the frame time so the trail lasts the same at 60 and 240 FPS. The blend is the last step before the HUD, so the HUD and menus stay sharp, and it adds no frame of delay: the newest frame always counts in full. While the mod is off, in menus and on the title panorama, the renderer makes no extra pass and no extra textures; the textures are made when the mod turns on and again after a resize. Snapshot: `--scene motion-blur` (two frames with a small turn between them).
- **1.7 animations.** Five separate toggles, all drawing only. No packet, swing timing, movement or game rule changes. Off means vanilla 1.8.9 for everything. The 1.7 poses are our own approximation made by eye from public videos; they were not compared side by side with a real 1.7 client.
  - Swing while blocking: a left click while you block with a sword plays the swing in first person (the sword swings while it stays in the block pose) and in third person. Vanilla 1.8.9 ignores that click while you use an item; with this toggle the click only starts the local animation, and nothing is sent to the server and no attack happens.
  - 1.7 item positions (first person): a lower, more to the right sword block pose, a bow held more to the right and flatter, and a fishing rod held a little further out. Snapshots: `--scene hand-block-new`, `hand-block-old`, `hand-bow-new`, `hand-bow-old`.
  - 1.7 held item (third person): the item in a player's hand is a bit bigger, lower and further forward.
  - Red armor when hurt: off by default. Vanilla 1.8.9 tints only the body red when a player is hurt, not the armor; with this toggle on, the armor takes the red tint together with the body like in 1.7.
  - 1.7 eating and drinking: a smaller pull toward the mouth with less turn than 1.8. Snapshots: `--scene hand-eat-new`, `hand-eat-old`.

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
| `mods-menu` | [mod menu with the HUD mods live behind it](images/mods-menu.png) ([before](images/before/mods-menu.png)) |
| `mods-mixed` | [mod menu with some mods off and two favourites](images/mods-mixed.png) |
| `mods-general` | [Settings tab](images/mods-general.png) |
| `mods-glass` | [HUD mods with Blur behind](images/mods-glass.png) |
| `mods-sakura` | [mod menu in Sakura with its blurred wallpaper in the panel](images/mods-sakura.png) |
| `mods-general-sakura` | Settings tab in Sakura |
| `themes-title` | [Themes opened from the title screen (Appearance only), in Sakura](images/mods-title-appearance.png) |
| `mods-server` | [server rules](images/mods-server.png) |
| `mods-settings` | [mod settings (Keystrokes, scrolled list)](images/mods-settings.png) |
| `mods-style` | [FPS style: text colour, border and Match theme](images/mods-style.png) |
| `mods-picker` | [colour picker](images/mods-picker.png) |
| `mods-keybind` | [Zoom key chip waiting for a key](images/mods-keybind.png) |
| `mods-hud` | [HUD mods in game](images/mods-hud.png) |
| `hud-editor` | [HUD editor with the settings gear inside the hovered widget](images/mods-hud-editor.png) |
| `hud-editor-empty` | [HUD editor with no HUD mod on](images/mods-hud-editor-empty.png) |
| `hub-sakura` | HUD editor in Sakura with all HUD mods |
| `hud-editor-sakura` | [HUD editor in Sakura while a widget is dragged](images/mods-hud-editor-drag.png) |
| `hud-editor-resize` | [HUD editor with FPS at 300 %](images/mods-hud-editor-resize.png) |
| `crosshair-editor` | [crosshair editor](images/mods-crosshair.png) |
