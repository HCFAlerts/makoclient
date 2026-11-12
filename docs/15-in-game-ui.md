# In-game UI: mod menu, HUD editor, profiles, themes

Planned 2026-11-12 from the founder's review of Lunar and Feather in-game menus. Owner: Eda, with the founder. Ideas only: no icons, art, layouts or code are copied; all assets are our own.

## Goals

- **Easy to understand and fast**, like Feather's mod menu: you see every mod, its state and its settings at a glance.
- **Customize everything on screen**, like Lunar's HUD editor.
- **Themes on top** of all in-game menus, the same themes as the launcher.

## Hub (Right Shift)

Right Shift opens the in-game quick menu. Resume returns to play, Options opens the game settings, Screenshot captures the game after the menu closes, and the HUD action toggles visibility. Use Tab or the arrow keys to navigate, and Escape or Right Shift to close.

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
