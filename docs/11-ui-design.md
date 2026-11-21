# UI design

Reference: OG Feather Client (2023–2024). The founder considers it the best client UI ever. We keep its clean feel and use Mako blue instead of red. We copy the **feel**, never its assets, icons or exact layouts.

## Principles

- Dark, flat, calm. The game stays the focus.
- One accent colour: Mako blue. Everything else is greys.
- Big, clear click targets. Readable in one glance during a fight.
- In game: rounded panels, no heavy shadows, no glossy gradients. In the launcher: no panels at all; content sits on our art (see Launcher below).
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

**Current layout (2026-11-21), replaces the top bar, banner and Play block described below:** a left icon rail (glass, 4.75 rem): shark mark and "MAKO", then Play, Mods and Servers icons with tooltips; at the bottom the build badge, Settings and the account button (skin head or Microsoft logo, name in a tooltip, menu opens to the right). Window controls float at the top right. On Play the pixel-art ocean fills the whole area next to the rail. A glass dock at the bottom centre holds the version button (cube, "1.8.9", chevron; the list opens upward) and a pill-shaped Mako-blue PLAY in the brand font. Glass panels sit in the bottom corners: "Your servers" on the left and "What's new" on the right. Client Log and Instance Settings are quiet links at the top right; the running status sits at the top left. The same rail, dock and glass panels are the model for the in-game menus.

- The art is a banner, not the background. Our 4K pixel-art night ocean (`launcher/assets/ocean.png`, drawn by `tools/render-launcher-art.mjs`) sits behind the top of the Play page only (`--banner`, 72% of the window height, at most 1000 px), at a whole number of device pixels per art pixel, and fades into the near-black background (`#07090d`) with a mask. The rest of the launcher is near-black. No card, frame or border around the banner.
- More art, in small doses. Four more scenes from the same generator, palette and pixel grid (240x135): a mako shark breaking the water (`breach`), a floating island with a lighthouse and a waterfall (`isle`), a blue-hour sea with a setting sun (`dusk`) and lightning over a rough sea (`storm`). They appear in the “What’s new” cards, as tiles on server rows and cards (one scene per server, in turn), in the empty server list and at the top of the changelog. Servers and Settings have a thin header strip cut from the ocean. Every picture keeps whole device pixels per art pixel and is framed on a focus point (`data-focus`), never squashed.
- No underlines anywhere: the active tab is white with a soft blue glow, links and status actions change color on hover, and lists and headings have no separator lines. Keyboard focus shows a blue outline.
- Hierarchy: the brand is the largest thing in the top bar (3 rem shark mark, “MAKO CLIENT” at 1.3 rem with wide letter spacing, “CLIENT” in light Mako blue). Tabs are body size (1 rem). The title is just “Minecraft 1.8.9” with no label above it, about 70% of its old size. Section labels are small uppercase. The base size scales with the window (16–27 px). The only solid shape on Play is “Launch”: a Mako-blue block with stepped pixel corners.
- Cards: dark surfaces (`rgba(15, 18, 23, 0.86)`), a 1 px light edge at 7% and 10 px corners, like Feather. No pill buttons, no boxed or pill tabs.
- Frameless window with our own top bar: Mako mark and name, then **Play · Mods · Settings**, and on the right the update notice, the account and minimize, maximize and close. The bar is the drag region. Signed out, the account is a “Sign in with Microsoft” button with the Microsoft logo (Microsoft’s dark-theme branding). Signed in, it is the skin head (face plus hat layer, pixelated) and the Minecraft name, which opens a menu with “Sign out”. Only Dev builds show an editable player name.
- Play: the version title, then Launch and the version picker side by side at about two thirds of the banner height, then a quiet state line. Below the banner, three “What’s new” cards (art, title, one line of real changelog facts) with “Changelog” next to the heading; the moon and its reflection stay free on the right. No idle status slogans, development badges or welcome copy.
- Version picker: a dark translucent button the same height as Launch (cube icon, small “Version” label, chosen version, caret). It opens a list of versions with one short line each; unavailable versions stay in the list, dimmed, as “Coming soon”. Fully keyboard accessible.
- Game state: no status dots and no “·” separators. While the game runs, Launch becomes a calm dark “Running” block (no green, no glow), and the small text buttons “Stop game” and “Client log” sit under it.
- Mods: a flat dark panel under the storm strip. A header line says “Mods are coming soon via peakstone.app” (plain text, no link or request), then a toolbar with category filters as plain text (All · PvP HUD · Performance · Visual) and a search field, then a grid of mod cards: icon tile, name, category, one line of description, the state (“Coming soon”), a settings button and a switch. Until mods exist, filters, search, settings buttons and switches are disabled. The categories and cards come from the Rust mod list.
- Settings: a grid of cards with the launcher and game versions under “About”. Dialogs float on a blurred backdrop without a card. Keep copy to labels, real feedback and necessary errors.
- Sizes scale with the window through `clamp()`; content is never held in a narrow centred column.
- Cosmetics get a screen when they are implemented.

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
