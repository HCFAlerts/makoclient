# Peakstone: mod marketplace and the Mako ecosystem

Decided 2026-11-11. The founder owns `peakstone.app`.

## Vision

One ecosystem instead of one product:

| Part | What it is | Domain |
| --- | --- | --- |
| **Peakstone** | The marketplace for Rust Minecraft mods, Rust only (and later cosmetics) | peakstone.app |
| **Mako Client** | Launcher and game client | makoclient.com |
| **Server software** | Mako servers that understand Mako mods and settings | makomc.eu |

Each part brings players to the other two: players find mods on Peakstone, play them in Mako Client and join servers that trust them.

### Rust only, open to every Rust launcher (decided 2026-11-27)

- **Rust only.** Peakstone lists only Rust mods compiled to WebAssembly. No Java mods, plugins or SDKs. Peakstone is rebranded around this, starting with the website.
- **The go-to marketplace for Rust launchers.** The founder expects more Minecraft launchers and clients written in Rust. Peakstone wants to be the one place they all get mods from, not only Mako.
- **Open mod standard.** The interface a mod may call (HUD drawing, events, settings, server control) is published as an open standard (a WIT description for the WebAssembly component model, MIT or Apache-2.0), so any launcher can host Peakstone mods. Mako Client is the reference implementation. Mods declare the standard version they need.
- **Public API for launchers.** A documented, versioned public API (catalog, search, versions, download, signature check, and later licences for paid mods) that any launcher may use. The Mako launcher contract in [peakstone-api.md](peakstone-api.md) grows into it.
- **Java products are deleted** (founder decision 2026-11-27): the existing server plugins on Peakstone and `Jan1k1/peakstone-sdk`.
- **Open question:** Rust server plugins (for servers such as Pumpkin or FerrumC) as a later second category.

## Mods

- **Rust-based.** Mods are written in Rust against the Mako mod API (`mako-mods`, see [03-architecture.md](03-architecture.md)) and compiled to WebAssembly.
- **Sandboxed.** Mods run in the WASM sandbox (`wasmtime`). A mod cannot read the account, tokens or files. See [05-security.md](05-security.md#mods-wasm-sandbox-proposal).
- **One click.** The launcher's Mods tab installs, updates, enables and removes Peakstone mods with one click, per game version. The launcher's `Mod` descriptor already has a source field (built-in or Peakstone).
- **Fair play.** No unfair-advantage mods (CONTRIBUTING.md hard rule 5). Every mod can be disabled by a server through the server API; disabled mods are shown, not hidden.
- **Trust.** Mods on Peakstone are reviewed and signed. The launcher installs only signed packages.
- **Built-in mods first.** The PvP HUD mods (keystrokes, CPS, FPS, armor and potion status, coordinates, toggle sprint) ship inside the client first and move to the same mod API.

## Rules for what may be sold

- Minecraft's EULA and usage guidelines apply. Cosmetics may be sold; gameplay advantages may not.
- No Mojang code or assets inside mods (CONTRIBUTING.md hard rule 2).
- Creator payouts and paid mods are decided later, together with the payment provider.

## Order

1. Mako Client 1.8.9 with Microsoft sign-in and online servers.
2. Built-in PvP mods in the client.
3. Public mod API and the WASM sandbox.
4. Peakstone: browse, one-click install, signing, reviews.
5. Server software integration: servers announce allowed and required mods.

## Status

- The launcher's Mods tab shows the Peakstone mark bundled as a local asset and says mods are coming soon. It makes no requests to peakstone.app.
- 2026-11-12: Eda builds the Mako side of Peakstone in the existing `Jan1k1/peakstone` repo (Next.js marketplace for server plugins, extended with a `mako_mod` content type). The contract between Peakstone and the launcher is [peakstone-api.md](peakstone-api.md).
- 2026-11-15: the founder decided to rewrite Peakstone in Rust on Cloudflare's free tier: Workers (workers-rs) with server-rendered HTML, D1 for data, R2 for package files and images, and the cached `/snapshot.json` for the launcher. The founder's server keeps only work that may fail without breaking the site: the package scanner, the source builder and off-site backups. If it is down, uploads wait as pending review while browsing, installs and purchases keep working. The new app is built next to the old one and DNS moves only at feature parity. The name stays Peakstone; its look is aligned with the Mako ecosystem. The launcher contract does not change.
- 2026-12-02: 3D skin layers through a mod. The `player_skin_mesh` permission (interface `peakstone:mods/skin-mesh@1.0.0`, one import `add-box`, and the optional export `build-skin-mesh(skin)`) lets a mod turn a 64 x 64 skin into boxes, once per skin. `peakstone-host` calls the export only for mods that declare the permission (`Mod::build_skin_mesh`, at most `Limits::skin_boxes` = 4096 boxes and `skin_mesh_fuel` = 30 000 000 fuel per call); the mod gets the pixels and the model (classic or slim), never whose skin it is, and has no other way to learn about players. Each box shows one skin pixel (`u`, `v`), so the mesh is drawn with the skin's own texture slot. The client builds the classic and the slim mesh for every skin slot when the skin loads (two skins a frame, `App::update_skin_meshes`), and all of them again when the mesher mod changes (enabled, disabled, reloaded, or turned off by the server). `mako_render::skin_mesh::SkinMesh` drops faces two boxes share and faces that point into the part's base box; a part with boxes draws the mesh instead of its flat outer layer, players farther than 24 blocks show the flat layer, and the skin parts setting of each player still applies. Not done yet: the inventory and first-person models, and Steve and Alex (players without a downloaded skin).
