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

- Top bar: logo left; tabs **Play · Mods · Cosmetics · Servers** in the middle; account chip (head + name), settings, window buttons on the right.
- Play: big Play button, version picker (1.8.9 first), news card.
- Mods: list of installed mods as cards with icon, name, author, toggle, delete; **Browse mods** button.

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
