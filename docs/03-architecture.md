# Architecture

A proposal. It will change once we write code.

## Overview

```
launcher (Tauri)
   account, updates, version picker, mod store, friends
   |
   | starts
   v
client (mako-client)
   ├─ game core: world, entities, inventory (shared by all versions)
   ├─ version adapters: 1.8.9 → later 1.21.11, 26.x
   │    protocol + version behaviour (movement, combat, hitboxes)
   ├─ renderer (wgpu)
   ├─ in-game UI (wgpu)
   ├─ audio
   ├─ mods (WASM sandbox)
   └─ social layer
         |
         | websocket
         v
backend (mako-backend)
   accounts, friends, online status, parties, cosmetics, purchases, waitlist
```

## Crates

One Cargo workspace. One job per crate.

| Crate | Job |
| --- | --- |
| `mako-protocol` | Packet encode/decode. One module per version (`v47` = 1.8.9). |
| `mako-net` | Server connection: TCP (tokio), AES/CFB8 encryption, zlib compression, login. (Today in `mako-protocol`: `client` and `crypto`.) |
| `mako-auth` | Login: Microsoft browser sign-in with PKCE or device code → Xbox Live → XSTS → Minecraft token → ownership → profile, and the Mojang session join. Blocking `reqwest` with the platform TLS. The keychain store lives in the launcher (`keychain.rs`). |
| `mako-world` | World state: chunks, blocks, entities, later inventory. Version-independent. (Planned name was `mako-core`.) |
| `mako-physics` | Movement and collision. Rules per version. Java float math. |
| `mako-particles` | Particle simulation (motion, collision, lifetime, colour, sprite) and the render batch fill. Tick rules are fitted from oracle recordings and checked by `mako-difftest/tests/particles_189.rs`. |
| `mako-version-1_8` | 1.8.9 adapter: packets → core events + 1.8.9 behaviour. |
| `mako-assets` | Load textures, models and sounds from the player's install. |
| `mako-render` | wgpu rendering: chunks, entities, particles, sky. |
| `mako-ui` | In-game UI: menus, HUD, HUD editor, PvP modules. |
| `mako-sysmem` | Process and total memory on Windows through `windows-sys`; the only crate with `unsafe` (two calls, SAFETY notes). |
| `mako-audio` | Sound: sound list parser, Ogg decoding, mixer, music streaming and cpal output. |
| `mako-integrated-server` | In-memory server for singleplayer and tests. `overworld` generates hills, water, trees, ores and caves chunk by chunk from a fixed seed; `chunk` and `blocks` hold the section format (same id-and-meta packing as `mako-world`); the practice arena (`arena`, `server`, `combat`, `physics`, `kits`, `messages`) runs as a thread behind crossbeam channels with an LZ4 + rkyv world template and copy-on-write reset. `overworld::Terrain` is built from a world seed. `save` is the own save format (`world.json` plus `chunks.bin`, atomic temp-file writes, validated reads, no Anvil). `mako-client::sandbox` calls the generator directly in the client process and streams chunks around the player with no world border (columns beyond view + 2 unload; edited columns go back to the chunk store and travel with their job to the terrain thread when they reload; every unloaded column is also handed to a terrain thread, which packs its blocks with LZ4 into `chunk_ram::RamStore`, an in-memory store capped by the `makoChunkCacheMiB` option (default 512 MiB, at most an eighth of the machine's RAM, 0 turns it off) that drops the columns the player left longest ago first; a column that comes back takes its packed copy from the store on a terrain thread and is lit alone like a generated one, and a column that is not in the store, or whose copy is older than its last unload, falls back to the chunk store or the generator, so edits never depend on the store): one pool of cores-1 terrain threads takes columns nearest-first (Chebyshev distance) from a shared job board, which the client re-ranks when the player crosses a chunk border and from which it drops columns that left the view; each thread generates (or reads the saved chunk) and lights the column alone, and the client stitches the light seams with `World::insert_lit_column` for every column that arrived, with no per-frame cap. Saved chunks replace generated ones. `world_start` logs at INFO when every column within 8 and 12 chunks of the player is meshed and uploaded, and `--benchmark` prints and saves the same times. `mako-client::saves` converts columns, finds changed chunks through `World::take_edited_columns` and writes them on a background thread; `world_screen` is the world list. `mako-client::block_ticks` is the singleplayer world clock for blocks: a scheduled tick queue and random ticks, with `liquid`, `falling`, `leaves` and `growth` rules; it reads edits through `World::track_changes` and writes through `World::set_block_lit`. `mako-client::mobs` is the singleplayer mob system: spawn rules (`spawn`), species data and drops (`species`), movement physics and steering (`walk`), melee and weapon numbers (`combat`) and creeper blasts (`explosion`). It writes plain entities into `World::entities` for the existing renderer and animator, hurts the player through `survival`, and saves into the optional `mobs` part of `player.json`. Nothing leaves the process. |
| `mako-mods` | Mods. Today: the built-in mod list, per-player mod settings, the server control channel `mako:control` ([16-server-mod-control.md](16-server-mod-control.md)), toggle sprint, freelook and the click counter. Later: the mod API and WASM sandbox. |
| `mako-social` | Client for our backend. |
| `mako-client` | Main binary: window, input, game loop. Ties everything together. |
| `mako-launcher` | Tauri app. |
| `mako-backend` | Our server. |
| `mako-difftest` | Differential tests against real Java. See [04-compatibility-and-performance.md](04-compatibility-and-performance.md). |
| `mako-bench` | Performance benchmarks. |

`mako-difftest` checks math helpers against a standalone Java oracle and replays movement and packet traces recorded from the real 1.8.9 client. The committed traces cover 22 scenarios.

## Launcher foundation

`crates/mako-launcher` contains the Tauri 2 binary and command handlers. `launcher/` contains its embedded HTML, CSS, JavaScript, local fonts and original artwork. No frontend build step or network access is needed for the launcher UI.

The launcher starts the sibling `mako-client` executable directly, with validated arguments; the game always opens at its own main menu and has its own server list. Game versions (`versions.rs`, a `GameVersion` list with id, name, protocol and an available flag) and mods (`mods.rs`, a `Mod` list with id, name, category, source and an available flag) are data in Rust that the UI renders. The chosen version is saved and passed as `--game-version`; only available versions pass validation. Enabled mods are saved as source plus id and must name an available mod, so none can be enabled yet. A Rust-owned child-process handle prevents duplicate launches within the launcher, tracks exit status and supports stopping a session. Closing the launcher leaves the client running.

Preferences are validated and atomically replaced in the per-user application config directory. Only the main local window has permission to read launcher state, save preferences, launch/stop the client and read a bounded tail of the client log. The window is frameless with our own title bar, so it may also drag, minimize, maximize and close itself. There is no general shell, filesystem or remote command access.

Signed updates use `tauri-plugin-updater` (module `update.rs`; see [Updates](launcher.md#updates-2026-11-10)). The update request is made in Rust, so the webview CSP stays closed to the network; the webview only gets two small commands of our own (`check_for_updates`, `install_update`), never the plugin's permissions. Microsoft sign-in, downloads, mods and cosmetics are later milestones. See [launcher instructions](../launcher/README.md) and [implementation plan](launcher.md).

## Existing open-source libraries

We do not rewrite what exists. Licenses must allow closed source (MIT, Apache, Zlib).

| Purpose | Library | License |
| --- | --- | --- |
| Graphics | `wgpu` (Vulkan, DX12, Metal, OpenGL; Windows tries DX12 first, see [benchmarks](benchmarks.md#windows-fps-ceiling-2026-11-12)) | Apache-2.0 / MIT |
| Window and input | `winit` (X11 and Wayland) | Apache-2.0 / MIT |
| Networking | `tokio` | MIT |
| Encryption | `aes` + `cfb8` (RustCrypto) | Apache-2.0 / MIT |
| Compression | `flate2` | Apache-2.0 / MIT |
| UI text | `glyphon` | to check |
| UI layout (flexbox) | `taffy` | MIT |
| Audio | `kira` | Apache-2.0 |
| Token storage | `keyring` | Apache-2.0 |
| Mod sandbox | `wasmtime` | Apache-2.0 |
| Launcher | `tauri` | Apache-2.0 / MIT |
| Backend web | `axum` | MIT |
| Database | `sqlx` + PostgreSQL | Apache-2.0 / MIT |

**Azalea** (MIT, Rust library for Minecraft bots) has protocol and physics for the latest version (26.2 today). Good reference or base for the 26.x adapter later. Do not use `azalea-viaversion`: it uses ViaProxy (GPL).

`cargo-deny` in CI blocks GPL and other forbidden licenses.

## Version adapters

Every version implements the same trait:

- **protocol:** version packets ↔ core events (for example "block changed", "entity moved"),
- **movement:** physics rules of that version,
- **combat:** 1.8.9 has no attack cooldown, 1.9+ has one,
- **block hitboxes:** differ between versions (ladders, lily pads).

The core does not know which version runs. A new version is a new adapter.

## Patch layer

Two layers, never mixed:

1. **Vanilla core:** behaves exactly like the Java version. Proven by differential tests. No improvements here.
2. **Patches:** our fixes and improvements on top, each one a separate, named switch.

| Kind | Examples | Default | Server can disable |
| --- | --- | --- | --- |
| Performance | faster meshing, fewer allocations, multithreading | always on | no (invisible to the server) |
| Visual / client-only | HUD, zoom, better animations | on | yes |
| Input feel | raw mouse input, lower input lag | on | yes |
| Gameplay-visible (changes packets or timing) | none yet | off | yes, and only when the server allows it |

Rules:
- A patch must never change what the server sees unless the server allows it (server API). Otherwise it is a ban risk.
- Every patch has a test that the vanilla core still matches Java with the patch switched off.
- In code: the core is the version ruleset (`V189`); a patch wraps or extends it and never edits the core's numbers.

## Assets

- Loaded from the player's install. **Never distributed.**
- 1.8.9: textures, models and language files are inside `versions/1.8.9/1.8.9.jar`. Sounds are in `assets/`, listed in `assets/indexes/1.8.json`.
- The client scans the Minecraft resourcepacks folder for folders and ZIPs with pack metadata. From low to high priority, the readers layer the installed 1.8.9 jar and indexed files, selected packs, then the active server pack. Terrain swaps its texture binding and tile table while retaining resident meshes. The GUI, models, skins, supported sky textures and English translations reload together. Audio restarts with the same volume settings and a fresh cache.
- Protocol 47 server packs are session-scoped. Consent starts a bounded background HTTP(S) download. Valid SHA-1 hashes also key the download cache. The client reports success after applying the pack and restores its local stack on disconnect.
- If the player does not have 1.8.9, the launcher downloads it from Mojang for their account (like Horizon).
- Entity models in 1.8.9 are Java code, not data files. We have to build them ourselves. One of the harder parts.
- Players today: `mako-render::player_model` holds the box geometry, UV layout and pose math (written from the public skin layout, not from Mojang code). `mako-render::entities` batches textured entity quads in four depth layers (models, see-through labels, depth-tested labels, label text) on one 1024 wide entity sheet (layout in the next bullet): Steve and Alex from `textures/entity/` in the player's jar, the font page, and 248 slots for downloaded skins and capes. A second stream with an orthographic projection draws the inventory player model in its own pass between the two halves of the UI batch. `mako-client::animation` ticks other players at 20 Hz (3-step position lerp, body yaw, limb swing, arm swing, hurt time) and samples them with the partial tick. `mako-client::skins` resolves skin and cape URLs from the player list `textures` property, downloads them on three worker threads (https `textures.minecraft.net` only, through `mako-auth`), decodes and converts them with `mako-assets::player_skin` and `player_cape`, caches the PNGs on disk by hash and uploads a few per frame into free or least recently used slots.
- Visibility rule: every culling decision (frustum, face direction, occlusion) is computed from the camera that is passed to `Renderer::render`, never from the player position, so detached cameras (freecam, freelook, spectator, replay) stay correct when far from the player, inside a block or outside the loaded chunks. Occlusion culling falls back to frustum-only for a frame when the camera section is solid or outside the loaded sections, and can be switched off at runtime with `Renderer::set_occlusion_culling(false)`. Resident sections are grouped into regions of 8 by 8 chunks with a bounding box; a frame first tests regions against the render distance and the frustum and only walks the sections of regions that pass, so a camera turn at 64 chunks does not test every loaded section.
- Present pacing: `mako-render::gpu::choose_present_mode` picks the present mode itself (vsync off: Immediate, then Mailbox, then Fifo; vsync on: FifoRelaxed, then Fifo; the same order as wgpu's automatic modes) and logs it with the modes the surface offers. With vsync off and Mailbox chosen (a compositor without a tearing mode, for example GNOME on Wayland), `mako-render::pacing` limits presents to four per monitor refresh (never closer than 2 ms): the other frames are drawn into an off-screen texture and at most three frames stay in flight (`Device::poll` on the submission three frames back). Every frame is still drawn, but the frames between two presents are drawn off screen and never shown, so the frame log and the FPS counter count rendered frames, not displayed ones (as with plain Mailbox). Measurements and the reason are in [benchmarks.md](benchmarks.md#native-wayland-frame-time-lows-2026-11-11).
- Frame submission: the main thread records the frame's render passes and hands the unfinished command encoder to the mako-encode thread, which calls inish(); the mako-render thread then applies the frame's buffer and texture writes, submits and presents. queue_gate::GatedQueue queues every write made while these threads run and sends the queue with the next frame, so writes for a frame always land after the previous submit. At most two frames wait in this pipeline; acquiring a new swapchain image waits only until the previous present is done. Release builds turn off wgpu's indirect draw validation on every backend (`mako_render::instance_flags`): terrain sections and far terrain tiles read their slot from a per-instance vertex buffer (`world_renderer::instance_ids`), which every backend fetches at the draw's `first_instance`, so no shader depends on `instance_index`. The device asks for 4 to 32 MiB suballocation blocks (`MemoryHints::Manual`), so each 48 MiB chunk vertex page gets its own small heap instead of a 256 MiB heap every fifth page. Numbers in [benchmarks.md](benchmarks.md#windows-fps-and-world-start-2026-11-15-issue-169).
- World draw: the mesher orders each pass by face direction; a section only draws the directions that can face the camera. A per-section 6x6 face connectivity (computed at mesh time from non-occluding cells) lets `occlusion::Occlusion` flood from the camera section through sections along monotone paths, so sections behind solid rock or hills are skipped. The flood queues each section once for all entry faces that reached it, reads connectivity from a dense grid, and when only uploads changed the graph it reuses the last result for up to 200 ms; a camera that enters another section floods at once. Up to 262,144 sections stay resident (render distance 64); tint palettes live in one shared arena sized by the colours each section uses. Mesh jobs carry `Arc` handles to the 27 sections around the target and the mesh workers fill the padded block and light arrays, so the main thread only clones handles. Section vertices live in 48 MiB pages (3 MiB on integrated GPUs); when less than half a page is free, a `vertex page` thread creates the next page so the upload never waits for it. Draw commands stay in a persistent GPU buffer, visible sections are grouped by page with a counting sort, and the cutout pass also skips face directions that cannot face the camera.
- Load order (visible first): singleplayer terrain jobs (`sandbox::Practice`) and the mesh queue both work on what the camera can see before the rest. Terrain columns within 13 chunks of the player (radius 12 plus the neighbour ring the mesher needs) and columns whose footprint lies in the horizontal view cone (`sandbox::Look`, half the horizontal FOV plus 0.15 rad) come first, nearest first; the rest follows by distance. When the camera turns more than 15 degrees the waiting jobs are re-sorted (at most every 100 ms). The mesh queue keeps a distance heap; a section that is neither within 12 chunks nor seen by `WorldRenderer::sees` (in the last frame's frustum and not known hidden by the cave flood, where unmeshed sections count as open) is pushed back once to a later tier when it is popped (at most 2048 such moves per pop), and the heap is rebuilt when the eye section changes or the renderer reports a turn of more than 15 degrees (`view_turns`). Light is computed with the column on the terrain threads, so it follows the same order. The world start timer also records "front view ready": every column in the view cone is loaded and every section the renderer sees is meshed and uploaded.
- Block models: `mako-assets::block_models` parses `blockstates/*.json` and `models/block/*.json` from the player's jar (variants with their first weighted entry, parent chains, texture variables, elements, element rotation with rescale, face uv and rotation, cullface, tintindex, shade, model x and y rotation, uvlock) and bakes a variant into quads (4 corners in block units, uv in 16 unit texture space, texture name, cull face, nearest axis normal). `mako-world::model_state` is the only place that knows 1.8.9 data values: `model_state(state, code)` returns the blockstate file and variant key, `code(kind, state, neighbour)` computes the neighbour part (stairs shape, fence, pane and wall connections, wall post, gate in wall, both door halves, vine roof). `mako-render::block_models::ModelSet` bakes every state and code once (`install_from_jar`, first call wins, about 1800 variants and 23,000 quads), quantises corners to 1/128 block with a one block bias and uv to quarter pixels, and puts model textures that terrain does not know after the base texture names (`tile_table` and the atlas read them from the same set). The mesher takes the model path only for blocks whose render kind is Unsupported and which have a baked variant, culls quads whose cull face looks at an occluding neighbour, lights boundary quads with the smooth lighting of the face they look at (flat light of their own cell otherwise) and writes face 7 vertices (`PackedVertex::pack_model`) into slot 6 of the cutout pass, or the translucent pass for stained glass panes. Liquids stay hand meshed; the top corner heights come from the level and the four cells around each corner (source and falling cells weigh ten). The sides use the flowing texture; a top face with a flow vector (`mako-world::flow`, from the level differences of the four neighbours and a drop beside open air) is written as model vertices (face 7) with the flowing texture, sampled through a square rotated by the flow angle. Redstone wire, tripwire, stems, fire, repeaters (lock), portals and flower pots map to variant keys in `model_state`; the keys that need more than the metadata (wire connections, stem bend, fire sides and variant, pot contents) use the neighbour code, and `ModelSet::resolve` is the one place that turns state, position, neighbours and pot contents into a model (mesher and crack overlay share it). Wire and stem tints use the dynamic tint kind, which the mesher fills with a colour computed from the metadata. Flower pot contents come from `TileData::FlowerPot`, which `SectionSnapshot` copies into the section so the mesher needs no world access. `mako-client --screenshot out.png --scene models-light` (also `models-stairs`, `models-fences`, `models-walls`, `models-doors`, `models-flat`, `models-misc`, `models-liquids`) shows the groups. Gap: model JSON from resource packs before a restart. The end portal is a tile entity surface.
- World lighting: `mako-world::Section` keeps a block light and a sky light array (`LightData`: one level for the whole section, or 2048 packed nibbles; empty or uniform sections allocate nothing, and a missing section reads as sky 15 / block 0, or 0 / 0 in the Nether and End). `mako-protocol::chunk` reads and writes both arrays from Chunk Data and Map Chunk Bulk. `mako-world::light` holds the 1.8.9 light emission and opacity tables, `World::set_block_lit` (used for Block Change, Multi Block Change and explosions) relights the changed cell with a bounded remove-and-refill flood (block light -1 per step, sky light 15 straight down, -1 per step sideways, opacity per block) and returns every section whose mesh or border cells changed, and `World::compute_light` lights a whole world from scratch (demo, bench, tests; a test checks that random edits equal a full relight). The mesher copies a 18x18x18 block and light neighbourhood including edges and corners, samples the 4 cells around each face corner like vanilla "Smooth Lighting: Maximum" (a dark cell takes the centre cell's light, two solid sides hide the corner, each solid cell counts 0.2 ambient occlusion), and packs sky and block light (quarter levels, 8 bits each) and the occluder count into a third vertex word (`PackedVertex` is 12 bytes). The vertex shader turns them into the 1.8.9 lightmap colour (brightness curve, sun brightness uniform for the sky part, warm torch tint, 0.05 ambient floor, gamma from the Brightness option, Nether ambient 0.1) and multiplies the old face shade and the occlusion. Setters: `Renderer::set_sun_brightness` (time of day will feed it), `set_brightness`, `set_ambient_light`. `mako-client --screenshot out.png --scene lighting` (or `lighting-night`) shows a trench, a cave, a torch and a bridge shadow. Gaps: the End lightmap tweak, torch flicker, entities and held items are not lit yet.
- Sky and fog: `mako-render::daylight` holds the pure maths (celestial angle, daylight factor, sky and fog colours, horizon glow, star brightness, moon phase, `DayClock`, `FogUniform`). `mako-render::sky` draws first in the world pass without depth: a 16 block high sky plane and a dark void plane fogged by radial distance, the horizon glow fan, our own deterministic star field (one static vertex buffer), and the sun and moon quads (additive blend, textures from the player's jar). The celestial matrix is one uniform; only the glow and the moon quad are rewritten per frame, so the frame does not allocate. Terrain, entity and box shaders share a small `Fog` uniform (colour, eye, start, end) and mix toward the fog colour at the end of the fragment function; the GUI entity stream keeps fog disabled. The client feeds `SkyState` (time, dimension) from Time Update, Join Game and Respawn. `mako-client --screenshot out.png --scene sky-noon|sky-sunset|sky-night` shows it.
- Biome colours: `mako-render::biome_colors` reads `colormap/grass.png` and `foliage.png` from the jar once (`install_from_jar`) and builds a 256 entry table per kind (grass, foliage, water) from the biome climate table in `mako-world::biome`; swamp, roofed forest and mesa have the fixed colours of 1.8.9, water is untinted except in swamps. The mesher snapshot carries the 18 x 18 biome ids around a section; the mesher averages the 3 x 3 neighbourhood of each column (integer mean per channel) and interns the result in a palette of 128 colours per section (`SectionMesh::tints`, slot 0 is white; an open addressing lookup of 512 bytes keeps interning constant time). The vertex tint field is a 7 bit palette slot (bits 24-27 or 26-29 and 30-31 of the second word, bit 31 of the third); `shader.wgsl` reads the palettes from a storage buffer indexed by the section slot. Without colour maps (checker atlas) the old fixed plains colours are used.
- Fog media: `SkyState` also carries the biome temperature at the camera, the medium at the eye (air, water, lava), the Respiration level, Water Breathing and the Blindness ticks left. `daylight::Environment` turns them into a `FogShape`: distance fog (default), exponential fog for water (density 0.1, minus 0.03 per Respiration level, 0.01 with Water Breathing) and lava (density 2.0), and linear fog for Blindness (5 blocks, fading back in the last second). `FogUniform` marks exponential fog with a negative start; every fog shader checks it. In a fluid or under Blindness the sky colour equals the fog colour and sun, moon, stars and glow are hidden. The torch flicker (`TorchFlicker`, a random walk every tick) feeds the world frame uniform; the End lightmap lift is a flag in the same uniform and in `Lighting`.
- Weather: `mako-render::weather` holds `WeatherState` (rain and thunder strength, lightning bolts, ease and expiry) and `WeatherRenderer` (one instanced draw for all rain and snow streaks from a column buffer, one buffer of bolt ribbons that is rewritten only when a bolt appears or expires). `mako-client::weather` collects the columns around the camera from the world (`mako-world::biome` has the 1.8.9 climate table and the precipitation height) and caches them. `Environment::with_weather` dims sky, fog and sun brightness. `--scene weather-rain|weather-snow|weather-thunder` shows it.
- Block outline: `mako-physics::outline_box` gives the union of the target block's selection boxes (collision boxes when it has none). The client picks the target again every frame from the interpolated eye, and `mako-render::outline` draws the 12 edges of the grown box as 2 px screen-space quads built in the vertex shader (no vertex buffer), clipped at the near plane. `mako-client --screenshot out.png --scene outline` shows it.
- Maps and world border: `mako-world::Maps` keeps a 128x128 colour buffer and icons per map id (Map packet patches are bounds checked, at most 256 maps) and `mako-world::Border` keeps centre, diameter, the timed lerp and warning values. The entity sheet ends with a map area: 8 map slots of 128x128, the map background and icons from the player's jar, and the 256x256 `forcefield.png` that the `fs_border` fragment entry repeats with `fract`. `map_view::MapSlots` gives maps an LRU slot and re-uploads when the revision changes. `mako-client --screenshot out.png --scene hand-map|world-border|players-sleeping|sign-editor` shows them.
- Block cracks: `mako-world::BlockBreaks` (on `World`) keeps one entry per breaking entity id from the Block Break Animation packet (expiry 400 ticks, ticked with the physics tick), and `mako-physics::Clicker::crack` gives the own dig stage. `mako-client::app::collect_cracks` turns both into selection boxes (plus the baked model of the block when it has one), and `mako-render::crack` draws them over the box, or over the model quads, with the `destroy_stage_N` tiles cropped from the block atlas into a 10-layer texture, using the destination-times-source blend, depth bias, depth test and no depth write, between the solid world and translucent blocks. `--scene break-crack` shows it.
- Offscreen render: `Renderer::offscreen` renders without a window and `Renderer::capture` reads the frame back as RGBA. `mako-client --screenshot out.png [--size 1280x720]` saves the demo scene with the HUD as a PNG; use it for docs screenshots and visual checks instead of opening a window.
- In-game menu blur: `mako-render::blur` filters the world and hand through a half-resolution intermediate before compositing the GUI. `Renderer::set_background_blur` enables the extra passes while the pause screen, options or Mods menu is open and blur is on.
- GUI atlas (1024×1024): the GUI sheets (widgets, icons, font, background, player inventory) plus every `textures/items` and `textures/blocks` image as a padded 16×16 icon.
- Server icons: the UI pipeline has one more texture besides the GUI atlas and the wallpaper, a 512x576 RGBA sheet of 72 slots of 64x64 (`Ui::icon` draws a slot, `Renderer::set_server_icon` writes one 16 KiB slot). `mako-client::favicon` accepts only `data:image/png;base64,` payloads up to 64 KiB of base64 and only 64x64 PNGs, and box filters the jar's 128x128 `textures/misc/unknown_server.png` into the same slot size for rows without an icon. `mako-client::menu` keeps the data URL per server in `servers.json`, resolves it to a slot only when it changes and uploads pending slots once before the frame is rendered.
- GUI item glint: the UI pipeline blends premultiplied (`One`, `OneMinusSrcAlpha`), so every normal shape returns `rgb * a` and the glint shape (`Ui::glint_sprite`, `Ui::glint_quad`) returns `rgb` with alpha 0, which adds light without a second pipeline and keeps draw order. The glint shape samples the item atlas alpha as a mask and the 64x64 `misc/enchanted_item_glint.png` (own texture, repeat sampler, `Renderer::set_glint_texture`) twice at 30 and -60 degrees with scroll times 3 and 4.873 seconds, tinted purple and squared per layer. `Ui::set_glint_time` feeds the scroll time through the screen uniform. `ItemStack::glints` adds golden apple meta 1, potions with effects, experience bottles, nether stars and enchanted books to the `ench` list. Compass and clock frames are placed as extra atlas icons (`items/compass#N`, `items/clock#N`, `mako_assets::frame_key`) and `mako-client::needles` runs the needle springs per tick (Spawn Position packet, celestial angle); `ItemIcons::set_needles` publishes the turns through atomics so the shared `Arc<ItemIcons>` stays immutable. The hotbar pop uses `Inventory::start_pop` (set by Set Slot on a bigger hotbar stack, 5 ticks) and `Ui::scale_since`.
- LAN discovery: `mako-protocol::lan` parses the `[MOTD]`/`[AD]` announcement text (1024 byte packet cap, 64 character MOTD cap, malformed packets ignored). `mako-client::lan` owns a UDP multicast listener on 224.0.2.60:4445 with address reuse, joined on the default interface and loopback, on a background thread with a 200 ms read timeout; it sends games over a channel keyed by sender IP plus AD port, expires them after 5 s and stops when the server list page closes, so the render thread never blocks on a socket.
- Held items and armour: the entity sheet is 1024x2112. Rows 0 to 1023 are skins, capes and the font as before, rows 1024 to 1087 hold the twelve 64x32 armour textures (five materials with two layers, plus the two leather overlays) read from `models/armor/` in the player's jar, and rows 1088 and down hold a copy of the GUI atlas, so held items sample the same item icons as the inventory. `mako-assets::items` bakes every item model a second time as `HeldModel`: blocks as unrotated 3D quads in unit block space, generated items as a front and back sprite plus one 1/16 deep edge quad per exposed opaque pixel, together with the `thirdperson` and `firstperson` display transforms of the model JSON. `mako-render::player_model` holds the armour boxes, the arm poses (holding, blocking, bow) and the hand and display matrices; `mako-render::first_person` holds the first person hand pose math (swing, equip, bob, eat, block, bow) and the fixed FOV 70 projection. `EntityMesh::player_held` adds armour and the held item to a player, `EntityMesh::hand_arm` and `held_item` build the first person hand, which is drawn into a third stream in its own pass after the world with the depth cleared. `mako-client::hand` keeps the equip animation (20 Hz, 0.4 per tick) and picks the use pose from `Clicker::use_ticks`; `mako-client::gear` maps equipment slots to armour pieces and arm poses.
- Projectiles: `mako-world::Entity` keeps the spawn and Entity Velocity value of every entity (`velocity`) and counts velocity, move, look and teleport updates (`velocity_updates`, `moves`, `looks`, `teleports`). `mako-physics::Projectile` is the 20 Hz client simulation of arrows, snowballs, eggs, ender pearls, splash potions, bottles o' enchanting and fishing bobbers, checked against the real client by `mako-difftest/tests/projectiles_189.rs`: velocity packets replace the motion, move and teleport packets set the position (teleports closer than 1/32 block horizontally and 1/64 vertically only change the rotation), bobbers glide 3 ticks to each update, arrows stop on the first block with a collision box (the crosshair block raytrace in its solid mode). `mako-client::projectiles` feeds it from the entity counters and samples it with its own partial tick. `App::push_objects` draws these entities once, with the regular object models of `mako-render::objects`, at the simulated position (arrows also with the simulated yaw and pitch plus the hit shake) and lit by world light like every other object.
- Item icons: `mako-world::item_data` maps item id and damage to the 1.8.9 item model name and durability. Models come from `models/item/*.json` (parents followed). Block items are baked once into 2D quads with the vanilla GUI tilt (30° and 225°) and the two GUI lights; generated items draw their texture layers with tints (grass, leaves, default leather, potions). Chests, skulls and banners use built-in entity renderers in vanilla and are not drawn yet.

## Audio

- `mako-assets::AssetStore` reads `assets/indexes/1.8.json` from the same Minecraft directory as the jar and returns files from `assets/objects` by hash (hash format, sizes and entry count are validated).
- `mako-audio` parses `minecraft/sounds.json` (events, categories, variants with weight, volume, pitch, stream flag and event redirects). A worker thread owns the cpal stream, picks a variant, decodes the Ogg file once and caches it (96M samples cap), then hands a voice to the audio callback through a lock-free queue. The callback only mixes: up to 32 voices, linear resampling for pitch (clamped 0.5 to 2.0) and device rate, per-category volume (master, music, records, weather, blocks, hostile, neutral, players, ambient) read from atomics, short gain ramps against clicks, and clipping. It never blocks, locks or reads files.
- Positional sounds fade linearly to zero at 16 blocks (16 times the volume when a server sends a volume above 1) and pan with equal power from the listener yaw. The listener is the camera. Stereo files are attenuated but not panned.
- Music is streamed: the worker decodes Ogg packets into a ring of stereo frames that the mixer plays; a scheduler picks tracks with the vanilla waiting times (menu 1 to 30 s, survival 10 to 20 min, creative and nether 1 to 3 min).
- Without a sound list or an output device the client runs silently. `--smoke` never opens an output device.
- Client hooks live in `mako-client::sound` (footsteps, landing, swimming, dig and break sounds, eating and drinking, UI click, server sound packets) and the volume sliders in `mako-client::options`; volumes are stored in `settings.json` in the config directory next to `servers.json`. Block sound types per block are in `mako-world::sound_type`.

## Options and key binds

- Screens: `mako-client::options_menu` holds the vanilla 1.8.9 Options, Video Settings and Controls screens and hosts the Music & Sounds screen (`mako-client::options`). Shared widgets (vanilla slider with an 8 px knob, scrolling list with the dark list background, top and bottom bands and scrollbar) are in `mako-client::widgets`. Options open from the title screen and the pause menu. Done goes back one screen; Esc closes all of them and resumes the game.
- Values: `mako-client::game_options::GameOptions` (FOV, render distance, max framerate, VSync, GUI scale, fullscreen, brightness, mouse sensitivity, invert mouse, key binds). Slider mapping follows vanilla: value = min + (max - min) × position, snapped to the step and clamped.
- Key binds: `mako-client::keybinds` (actions in vanilla registration order, LWJGL 2 key codes, mouse buttons as -100 + button, display names like vanilla). When two actions share a key, both show red and the last one in registration order gets the key, as in vanilla. Right Shift is reserved for the Mako mod menu: it cannot be bound, a file line that binds it falls back to the default.
- Wiring: FOV → camera; render distance → `WorldRenderer::set_render_distance` (square of chunks around the camera) and the view distance in Client Settings (sent at join and again when options are saved in game, like vanilla); max framerate → `mako-client::limiter` (the event loop waits until the next frame time, 260 = unlimited, ignored in `frame-log` builds); VSync → `Renderer::set_vsync` (reconfigures the present mode at runtime; `--no-vsync` still forces it off); GUI scale → `hud::scale_for` (Auto keeps our cap of 4); fullscreen → borderless fullscreen through winit (F11 toggles it); sensitivity and invert → the vanilla mouse formula in `mako-physics::Player::turn`; binds → movement, attack and use, inventory, drop and hotbar keys in containers, chat, command, player list, perspective, screenshot, fullscreen. Brightness → the lightmap gamma (`Renderer::set_brightness`, see World lighting below).
- File: `options.txt` in the config directory (next to `settings.json`, never the player's `.minecraft/options.txt`). One `key:value` per line, keys named like vanilla: `fov`, `renderDistance`, `maxFps`, `enableVsync`, `guiScale`, `fullscreen`, `gamma`, `mouseSensitivity`, `invertYMouse` and `key_<id>` with an LWJGL 2 code (for example `key_key.forward:17`, `key_key.attack:-100`). Unlike vanilla, values are plain units (`fov:90`, not vanilla's -1 to 1 encoding). Unknown lines are kept on save. Missing, broken, out-of-range, non-finite and oversized (over 1 MiB) values fall back to defaults or are clamped; loading never fails.

## Java float math

Physics must produce the same numbers as Java, or anticheats flag the player.

- Use `f32` and `f64` exactly where Java does.
- Same operation order. No `mul_add` (FMA changes results).
- 1.8.9 computes sine from a 65,536-entry table, not exactly. Match it.
- Verify every rule with a differential test.

## Far LOD terrain (singleplayer)

Real chunks cannot reach a render distance of 10,000 chunks, so singleplayer can draw simplified terrain beyond the loaded chunks. The code lives in `mako-render` (`lod_layout`, `lod_mesh`, `lod_cache`, `lod`, `lod.wgsl`); the client only supplies a `SurfaceSource` and two numbers.

**Sampling API.** `SurfaceSource::sample(x, z)` returns the top of one block column: height of the highest solid block, its block id and data, the biome and the water surface level if the column is under water. `Terrain::surface` in the integrated server answers it from the generator without generating a chunk. The client wraps it and overlays the columns of saved chunks, so edits that were saved show up in the distance. Generator version 1 answers exactly; version 2 uses a cheap approximation (unblended biome shape height, no trees) so far terrain can differ slightly from the real chunks at the border.

**Rings.** Tiles are 24 by 24 cells. Ring `r` uses cells of `2^r` blocks, so a tile of ring `r` is `24 * 2^r` blocks wide. Each ring is a square of 6 by 6 tiles (`RING_HALF_TILES` = 3 on each side) around the camera, snapped to the tile grid of that ring, minus the area that the finer ring inside it already covers. Every ring therefore has at most 36 tiles, whatever its size, and the ring count grows with the logarithm of the distance (10,000 chunks = 160,000 blocks need 13 rings, about 360 tiles). A tile is dropped when it lies completely beyond the far distance. The rings have a hole at the centre of the loaded chunks (`near_chunks`, kept one tile smaller than the loaded area so a moving camera never exposes it). In singleplayer `near_chunks` is the radius of the square of chunks that is fully loaded around the player (at least 3): it grows to the render distance once loading settles and shrinks by the distance moved when the player crosses chunks, so LOD is not drawn under the full-detail world. A tile can be cut by the hole and by the finer ring (two cut rectangles): cells inside either are left out, so rings never overlap and cannot z-fight. The coarse ring's boundary is exactly the fine ring's outer edge.

**Tiles.** A tile is a heightfield of 25 by 25 vertices. A vertex averages 1 to 16 samples around it (more for coarser cells, to avoid aliasing the noise into spikes), giving height and colour from the top block and the biome tint; water is flat with a depth shade. Vertices are 8 bytes (cell index, quantised height, colour, skirt flag). Along every edge that has no neighbour cell (tile edge, cut edge) a skirt hangs down from duplicated edge vertices, which hides the cracks between rings of different resolution. Complete tiles share one index buffer. Shading comes from screen-space derivatives of the position, so no normals are stored.

**Building and caching.** Worker threads (`LodWorkers`) build tiles from the sampler. The camera is turned into a plan of tile keys (`ring, x, z, cuts`) only when it crosses a tile boundary of ring 0 (every 32 blocks). Missing keys go to the workers (a new plan replaces the old queue, nearest rings first). Once every tile of the new plan is built, the drawn set is swapped in one step, so a moving camera never sees holes or overlaps; on a cold start tiles are drawn as they arrive. Tiles that are in neither set are freed, so at most two plans are resident. The main thread uploads at most a few tiles per frame.

**GPU memory.** GPU buffers are created only while far distance is on and dropped when it is turned off. All tiles live in one vertex buffer of fixed slots (925 vertices each, room for every cut layout) and one index buffer: the shared full-tile indices first, then a free list for the indices of cut tiles. Each slot also has 16 bytes of tile data (integer origin, cell size, skirt drop), written once at upload. The buffers are sized for two plans of 36 tiles per ring (720 slots, about 8 MB at 1024 chunks). The camera is sent each frame as an integer block plus a fraction, so the shader subtracts origins in integers and nothing per tile is rewritten.

**Drawing.** When far distance is on, the frame has an extra pass first: it clears colour to the fog colour and depth to 0, draws the sky and the LOD tiles, then the normal world pass loads the colour, clears depth to 1 and draws everything else as before. Real chunks therefore always paint over LOD (no z-fighting and no cut-out needed for correctness; the ring 0 hole only saves overdraw). The depth reset reuses the full-screen depth-reset pipeline of the hand rendering, so no extra render pass is needed. The LOD projection is reversed-Z with an infinite far plane and a near plane of 2 blocks on the 32-bit float depth buffer, which keeps one-block depth steps resolvable at 160,000 blocks. Each frame the tiles are frustum-culled on the CPU and the visible ones go into one `multi_draw_indexed_indirect` call (`first_instance` is the slot); without multi-draw support each visible tile is one `draw_indexed` with no buffer rebinding. The indirect buffer is rewritten only when the visible list changes. A single pass without the depth reset would need every world pipeline on the same reversed-Z projection, so the reset stays. LOD uses the same fog uniform and sun light as the world; while far distance is on, the fog distance follows the far distance instead of the render distance.

**Scope.** Off by default; only active while a singleplayer world is open. Multiplayer can later fill a `SurfaceSource` from a cache of chunks the player has already received; nothing in the renderer depends on the generator.

## Login

1. Launcher: Microsoft authorization code with PKCE and a loopback callback, or the device code flow via link. Both use our Azure client ID (`consumers` tenant, scope `XboxLive.signin offline_access`).
2. Xbox Live → XSTS token (relying party `rp://api.minecraftservices.com/`).
3. Minecraft token (`login_with_xbox`) + check that the account owns the game (`entitlements/mcstore`) + profile.
4. Refresh token in the OS keychain. Minecraft token only in memory.
5. The launcher starts the game only for an owner (the owner gate) and passes name, UUID and Minecraft token on the game's stdin (`--session-from-stdin`), never on the command line.
6. Online-mode servers: the game answers the Encryption Request (RSA PKCS#1 v1.5 with the server key, Minecraft's signed SHA-1 server hash), joins through `sessionserver.mojang.com/session/minecraft/join` and switches both directions to AES-128/CFB8.
7. Our backend **never** receives Microsoft tokens. See [05-security.md](05-security.md#login-to-our-backend).

## Backend

- Rust (`axum`) + PostgreSQL. Websocket for online status and parties.
- Hosted in the EU (for example Hetzner). Fits the "EU" message.
- One server at launch. For a viral wave: waitlist + load tests + ability to add servers.
- Payments through Stripe webhooks.

## Repository layout

```
mako-client/
  Cargo.toml          workspace
  crates/             all crates
  launcher/           Tauri (Rust + web UI)
  backend/
  web/                website
  docs/               these docs
  tools/              scripts: benchmark, difftest, release
  .github/workflows/  CI
  .githooks/          git hooks
  AGENTS.md           rules for AI agents
  CLAUDE.md           extra rules for Claude
  MODS_PERMISSIONS.md permissions from mod authors
```

Private GitHub repo: `Jan1k1/mako-client`.
