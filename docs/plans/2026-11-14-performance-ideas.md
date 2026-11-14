# Performance ideas from other clients (2026-11-14)

Research note. Gains are estimates, not measurements. Licence column: "ideas only" means we never copy code from that project (GPL, LGPL, PolyForm or custom licence).

## Ideas we do not have yet

| # | Idea | Seen in (licence) | Expected gain | Effort | Parity risk |
| --- | --- | --- | --- | --- | --- |
| 1 | Greedy meshing that merges only quads with equal AO and light | Exile write-up, Sodium (PolyForm, ideas only) | 2 to 3 times fewer quads, maybe +10 to 30 % FPS on the iGPU | M to L | Medium: per-vertex smooth light must stay equal, check with a visual diff |
| 2 | wgpu pipeline cache on disk | wgpu (MIT/Apache) | 150 to 200 ms off cold start (434 ms cold vs 240 ms warm) | S | None. Check backend support (Vulkan first) |
| 3 | Disk cache of the baked atlas and block models, keyed on the jar hash | general | Faster start every time | S to M | None |
| 4 | Async ray-based entity occlusion on spare threads | Entity Culling (custom licence, ideas only) | Fewer entity draws in crowded PvP | M | None: only hides what the player cannot see |
| 5 | Compute culling and indirect draw with a GPU count buffer | Nvidium (LGPL, ideas only) | Unknown. Our last MDI test showed no gain on the iGPU; retest on a discrete GPU first | L | None |
| 6 | Region grouping of sections | Sodium (ideas only) | Small; we are not draw-call bound (794 draws) | M | None. Do with #5 |
| 7 | Async light propagation and chunk-load pipeline | C2ME (no licence found, ideas only) | Fewer stalls on chunk bursts | M | None if light values stay equal |
| 8 | GPU timestamp scopes per pass | Veloren uses wgpu-profiler (check licence) | Better 1 % low analysis | S | None |
| 9 | Translucency quad sort only when a section changes | Sodium (ideas only) | Small, water and glass | S to M | Low |
| 10 | Block-compressed atlas (BC1/BC7) | general | Less VRAM and bandwidth | M | Visual: compression artefacts differ from vanilla. Low priority |

## Already on par

Frustum test per section, face culling and cached flood-fill occlusion graph, 8-byte packed vertices, sub-allocated vertex pages, budgeted nearest-first mesh queue, rayon meshing, mimalloc and per-frame arena, present pacing, atlas mip chains, one batched UI pass, batched entity quads, benchmark with 1 % and 0.1 % lows and startup time.

## Suggested order

2 and 3 first (small, safe, faster start). Then 1 with a benchmark before and after (`mako-bench`). 4 helps crowded PvP. 5 and 6 only after a discrete GPU test shows draw cost matters.
