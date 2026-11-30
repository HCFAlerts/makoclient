# Research: render speed, FPS records and far terrain (2026-11-15)

Ideas from public docs, READMEs, release notes and articles. No mod source code was read. Many of the named projects are GPL, LGPL, PolyForm or ARR: use the ideas only and write the code from a description (CONTRIBUTING.md hard rule 1).

Related: #169 (performance), #170 (far render distance in multiplayer), PR #180.

## Render speed ideas, ranked

1. Per-frame upload byte budget, a staging ring and worker meshing, to remove the spikes behind low 1% lows.
2. Region buffers with multi-draw indirect (popularised by Sodium). wgpu `MULTI_DRAW_INDIRECT` and `INDIRECT_FIRST_INSTANCE`, fallback: a loop of `draw_indexed_indirect`.
3. Packed chunk vertices. Already done: `PackedVertex` is 12 bytes and the shader looks UVs up in a tile table.
4. Frustum culling in a compute shader that writes the indirect buffer (`MULTI_DRAW_INDIRECT_COUNT`), then a section visibility graph for caves.
5. HUD batching and a HUD cached to a texture with dirty flags (ImmediatelyFast and Exordium ideas). A lower HUD rate changes the feel, so it is off by default.

Second wave: Hi-Z occlusion and mesh shaders (experimental in wgpu; at about 0.1 ms per frame the extra passes may cost more than they save), baking block entities into chunk meshes, entity occlusion. Entity culling is render-only: it must never hide a player that vanilla shows.

Measure CPU and GPU time separately (wgpu timestamp queries) and pick the next step by the bottleneck.

Sources: [Sodium](https://modrinth.com/mod/sodium), [Sodium 0.3.0 notes](https://github.com/CaffeineMC/sodium-fabric/releases/tag/mc1.17.1-0.3.0), [Nvidium](https://modrinth.com/mod/nvidium), [ImmediatelyFast](https://modrinth.com/mod/immediatelyfast), [Exordium](https://skinmc.net/project/exordium), [Enhanced Block Entities](https://www.curseforge.com/minecraft/mc-mods/enhanced-block-entities), [vkguide compute culling](https://vkguide.dev/docs/gpudriven/compute_culling/), [Aokana](https://arxiv.org/html/2505.02017v1).

## FPS records

- Current record claim: MCBYT, 116,011 FPS (video 2026-11-14). Earlier community claims: NotroDan 21,632, Guiny 15,523, MCBYT 14,346 (Lunar 1.8.9), Electric 10,076 ([hone.gg archive](https://hone.gg/fps-records/minecraft), community submitted, not verified).
- No body verifies records. Community rules (hone.gg): playable resolution, specs and methods disclosed, no mods that skip rendering blocks or entities, every frame really rendered.
- Usual levers: trivial scene, low render distance, small window, Linux with bare Xorg, overclocking, uncapped present.
- A credible attempt: rules published first, a real world with real chunk rendering, a playable window, an in-engine frame counter plus PresentMon or CapFrameX CSVs (frames presented and display updates, average, 1 % and 0.1 % lows over at least 60 s), build hash, seed, fixed camera path, full hardware and tweak disclosure, one unbroken video, and the same test run by the YouTubers on their own PCs. Say plainly that Mako is its own engine, not vanilla Minecraft.
- Windows: flip model with `DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING` and `DXGI_PRESENT_ALLOW_TEARING` at sync interval 0; independent flip needs borderless fullscreen. Do not sleep in the render loop at these rates.
- Linux: Vulkan Immediate on Wayland needs `tearing-control-v1` (KWin, Hyprland); Immediate under Xwayland is slow ([Mesa 11572](https://gitlab.freedesktop.org/mesa/mesa/-/issues/11572)).

Sources: [Hypixel thread](https://hypixel.net/threads/world-record-fps.5931271/), [PresentMon](https://github.com/GameTechDev/PresentMon), [NVIDIA swap chains](https://developer.nvidia.com/blog/advanced-api-performance-swap-chains), [DXGI flip model](https://devblogs.microsoft.com/directx/dxgi-flip-model/), [tearing-control-v1](https://wayland.app/protocols/tearing-control-v1).

## Far terrain in multiplayer (#170)

Recommended order:

1. **Phase 1, no server needed.** Keep the chunks the server already sent as LOD column tiles (Bobby idea), per server, with a RAM budget (LRU), a disk cap in MB and age-based clean-up. No X-ray risk, works on every server.
2. **Phase 2, plugin channel.** Short channel name (1.8.9 limits names to 20 characters), handshake with a version and the server's caps (maximum distance per dimension, bandwidth, 0 = off; the client uses the smaller value). The server sends surface-only tiles in a spiral, rate-limited, bundled, with re-sends of changed tiles, and yields to vanilla chunk traffic (VoxyServer and LOD Server Support ideas). Only the top surface block is stored, never ores or air pockets, so no anti-xray masking is needed.
3. **Phase 3.** A reference server plugin and a pregeneration guide.

Column format suggestion: top height `u16`, surface block id and meta, biome `u8`, light `u8`, optional water depth `u8`; tiles of 16x16 columns compressed with zstd or lz4, with a tile version and a world key. LOD levels as a quadtree, each level half the detail, updated near-first through a priority queue.

Distant Horizons Support is GPL-3.0: do not read or copy it.

Sources: [Bobby](https://modrinth.com/mod/bobby), [VoxyServer](https://github.com/poosmacker/voxyserver), [LOD Server Support](https://github.com/VoX/lod-server-support), [Distant Horizons Support](https://modrinth.com/mod/distant-horizons-support), [Paper anti-xray](https://docs.papermc.io/paper/anti-xray/), [Distant Horizons 2.3.0 notes](https://newreleases.io/project/gitlab/distant-horizons-team/distant-horizons/release/2.3.0b).

## Faster singleplayer start

1. Generate and mesh near chunks first in a spiral, let the player in once a small radius is ready (PR #180 moves start chunks to several threads and finds the spawn once).
2. Build far LOD tiles from a cheap heightmap-only pass in the background.
3. Save LOD tiles per world on disk so the second start loads them at once.
