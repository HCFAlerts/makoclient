# UI design

Reference: OG Feather Client (2023–2024). The founder considers it the best client UI ever. We keep its clean feel and use Mako blue instead of red. We copy the **feel**, never its assets, icons or exact layouts.

## Principles

- Dark, flat, calm. The game stays the focus.
- One accent colour: Mako blue. Everything else is greys.
- Big, clear click targets. Readable in one glance during a fight.
- Rounded corners, no heavy shadows, no glossy gradients.
- Fast: the in-game UI is drawn by our own wgpu UI, no web view in game.
- No ads, no pop-ups. The store lives in the menu only.

## Tokens

| Token | Value | Use |
| --- | --- | --- |
| `bg` | `#07090d` | Launcher background |
| `panel` | `#0f1217` | Panels, cards |
| `panel-2` | `#151a21` | Inputs, tabs, disabled buttons |
| `border` | `#1e2530` | Thin borders |
| `text` | `#eef4fa` | Main text |
| `muted` | `#8a97a8` | Secondary text |
| `accent` | `#0772fe` | Active tab, primary button, enabled toggle |
| `accent-hover` | `#2b88ff` | Hover |
| `danger` | `#e5484d` | Close, delete, quit |
| `online` | `#2fbf71` | Online dot |
| Radius | 6 px (buttons), 8 px (cards, panels) | |
| Spacing | 8 px grid | |
| Font | Poppins 400 / 600 | |
| Icons | Lucide (ISC license), white line icons | |

In game, panels sit on a blurred, dimmed world.

## Screens

### Launcher (Tauri)

- Frameless window with our own top bar: Mako mark and name on the left, the tabs **Play · Servers · Settings** in the centre, the actual player name with a plain user outline (no fabricated avatar) and minimize, maximize and close buttons on the right. The bar is the drag region.
- Solid near-black window with flat dark panels. Mako blue is the action and selection colour.
- Play: a banner card with our pixel-art ocean shown unscaled. “Minecraft 1.8.9”, the large “Launch” button and the destination picker sit at its top-left, in the upper third of the window. A strip on the banner's bottom edge shows running and error states with stop and log controls. Below: actual saved-server shortcuts and a short changelog panel. No idle status slogans, development badges or welcome copy.
- Servers: a card grid with working add/edit/remove actions and a full-width “Join” button per card. Settings: panel sections with rows, a filled player-name input, switches, and a side card with the launcher and game versions. Keep copy to labels, real feedback and necessary errors.
- Future mods and cosmetics screens appear when those features are implemented.

The [Feather reference study](feather-ui-reference.md) records the launcher and mod-menu references (2023 to the 2025 launcher and its successor Dawn), the visual patterns we use, and the boundary between launcher UI and the future native in-game UI.

### Title screen (in game)

- Blurred world background, logo + "MAKO CLIENT" centered.
- Vertical buttons: **Multiplayer, Cosmetics, Screenshots, Settings**, then **Store** in accent, **Quit** in danger text.
- Left edge: favourite servers as small icons with an online dot (one click to join).
- Top right: account chip, mod menu, friends, settings.

### Mod menu (Right Shift)

- Top row: section tabs as icon buttons (Mods, Settings, HUD editor, Cosmetics, Friends, Chat), close button on the right.
- Filter chips: **All, New, HUD, PvP, Server**; search field; favourites; grid/list switch.
- Grid of cards (4 per row on 1080p): name, favourite heart, big icon or live preview, gear button, **Enabled / Disabled** button (enabled = accent fill).
- Mods a server disabled through the server API are greyed out with a lock and a tooltip.

### HUD editor

- Drag any HUD element. Snap guides to edges, centre and other elements.
- Each element: gear (settings) and remove.
- Small floating help button.

### Friends and chat

- Right sidebar: search, **Friends / Requests** tabs, **Online / Offline** groups with heads and status ("Playing on mc.hypixel.net").
- Chat window: conversation list left (heads, last seen, group chats), messages right.
- Invite to party / join server buttons on each friend.

## Better than Feather

- Mako blue accent, Poppins, Lucide icons: one consistent look.
- Keyboard navigation everywhere (Tab, arrows, Enter, Esc).
- Instant open: mod menu opens in one frame.
- No store pop-ups in game.
- Server-disabled mods are shown clearly instead of silently missing.
