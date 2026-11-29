# Hills: why OneClient looked faster than Mako Client (2026-11-29)

## Summary

On the Hills scene (Ryzen 5 PRO 5650U, Radeon iGPU on RADV, 1280x720 window through XWayland, 8 chunks, vsync off, no cap), MangoHud reported Mako Client at 603 FPS and OneClient at 787 FPS. The gap was not drawing speed. Mako drew more frames than it showed:

1. **Present pacing threw frames away.** Without vsync, Mako shows a frame at most every 1 ms in a window and draws the frames in between off screen. A frame that started less than 1 ms after the last present was drawn and thrown away, so at 0.8-1.2 ms per frame a large share of the drawn frames never reached the screen. MangoHud counts presents, so it saw only the shown ones.
2. **GPU occlusion culling costs about 0.3 ms per frame on this iGPU.** The two-phase Hi-Z chain (two compute passes with about 18 small dispatches, a split world pass and a depth pyramid) costs more than it saves at 8-12 chunks on an integrated GPU.
3. **The 1 ms window minimum was too high on Linux.** It was measured for DXGI on Windows. On XWayland and on native Wayland (Mutter), 0.5 ms did not make presents block.

Fixed in two pull requests: the pacer (hold a frame instead of drawing it off screen when it would delay the next present, 0.5 ms window minimum outside Windows) and CPU culling on integrated GPUs up to 12 chunks. Result on the same machine and display path as OneClient (XWayland): **628 → 1037 shown FPS, 1 % low 340 → 660**. OneClient's earlier runs on that path: 787 FPS, 1 % low 386; the founder's retest after the merge with the HUD hidden: Mako 1162 / 619, OneClient 998 / 356.

## Method

- Our own benchmark server `mako-bench serve --scene hills --view 8` on loopback; the client joins with `--connect 127.0.0.1:25611 --no-vsync`, the frame-log feature (`MAKO_BENCH_WARMUP=15`, `MAKO_BENCH_SECONDS=60`) and a copy of the founder's options (`MAKO_CONFIG_DIR`, `renderDistance:12`, Low Latency Mode on, the default).
- MangoHud 0.8.3-rc1 as a Vulkan layer, overlay hidden, 30 s log started 35 s after launch with a key press (`toggle_logging=Scroll_Lock`, sent with xdotool). `autostart_log` did not start logging in this MangoHud build. Right Shift must not be used: it opens Mako's mod menu, which caps the frame rate at 120.
- "Shown" = MangoHud (presents). "Drawn" = Mako's own frame log (every rendered frame).
- Each table row is the median of 3 runs; the variants of a table ran interleaved (A, B, C, A, B, C, ...), each run in a new process. CPU frequency limit checked before every run (4.29 GHz), AC power, balanced profile; a run stops when the CPU passes 90 °C. Start temperatures 72-84 °C.
- Scripts and raw results: `.local/hills-test/` (not committed): `run-one.sh`, `run-one-view.sh`, `stats.py`, `summary.py`, `results.jsonl`, `runs/<tag>/`.

## Results

### Existing runs (before this work)

From the video folder `HILLS.md` (medians of 3 x 30 s, same machine, MangoHud overlay on):

| Client | Shown FPS | 1 % low | GPU load | CPU load | GPU clock |
|---|---:|---:|---:|---:|---:|
| Mako Client | 603 | 336 | 97.2 % | 17.0 % | 1230 MHz |
| OneClient | 787 | 386 | 96.9 % | 14.6 % | 1155 MHz |
| Lunar Client | 551 | 213 | 95.0 % | 18.7 % | 1109 MHz |

All three are GPU-bound on this iGPU (GPU load 95-97 %, CPU load 15-19 % of 12 threads). Mako's own frame log on the same day drew 1213-1271 FPS on Hills (`tools/bench-vanilla.sh`, 14:45-14:52, quieter machine).

### Pacer versions (XWayland, GPU culling on)

Session s5:

| Build | Shown FPS (runs) | Shown 1 % low | Drawn FPS |
|---|---:|---:|---:|
| main | 628 (628, 626, 660) | 340 | 922 |
| hold until the present is due | 814 (821, 796, 814) | 463 | 817 |
| hold until average preparation reaches the present | 698 (694, 700, 698) | 350 | 852 |
| first version plus no hold with an FPS cap | 801 (801, 822, 787) | 443 | 806 |

Holding by the average preparation time left about half the frames short of the deadline (the preparation time varies), so it was dropped.

### GPU culling, window minimum, Low Latency Mode

Session s7 (XWayland):

| Build | GPU culling | Shown FPS | Shown 1 % low | Drawn FPS |
|---|---|---:|---:|---:|
| hold until due | on | 794 | 477 | 796 |
| early start by preparation + spin before present | on | 797 | 479 | 802 |
| hold until due | off | 902 | 392 | 1030 |
| early start by preparation + spin before present | off | 948 | 414 | 1032 |

Session s8 (XWayland, all with the copied options):

| Build | GPU culling | Low Latency | Window minimum | Shown FPS | Shown 1 % low |
|---|---|---|---|---:|---:|
| final pacer | off | on | 1 ms | 951 | 414 |
| final pacer | off | on | 0.5 ms | 987 | 564 |
| final pacer | off | off | 0.5 ms | 1009 | 586 |
| final pacer | on | off | 0.5 ms | 820 | 499 |

Low Latency Mode (1 frame in flight) costs about 2 % here; it stays the default.

### Render distance (XWayland, final pacer)

Session s9:

| Render distance | GPU culling on | GPU culling off |
|---|---:|---:|
| 12 chunks | 775 FPS, 1 % low 518 | **818, 568** |
| 16 chunks | **686, 478** | 638, 471 |

GPU culling pays for itself only above 12 chunks on this iGPU, so integrated GPUs use CPU culling up to 12 chunks.

### Final build, display paths, Caves

Session s10 (final build: both PRs, culling chosen automatically):

| Run | Shown FPS (runs) | Shown 1 % low | Drawn FPS |
|---|---:|---:|---:|
| Hills, XWayland | **1037** (1034, 1040, 1037) | **660** | 1039 |
| Hills, native Wayland | 1414 (1415, 1411, 1414) | 676 | 1421 |
| Hills, native Wayland, 1 ms minimum, GPU culling off | 881 (881, 878, 882) | 445 | 1547 |
| Caves, XWayland, automatic (CPU culling) | 1194 (1194, 1172, 1199) | 720 | 1200 |
| Caves, XWayland, GPU culling forced | 953 (966, 952, 953) | 639 | 954 |

Native Wayland presents are much cheaper than XWayland ones (1414 vs 1037 shown). The Java clients run through XWayland, so the XWayland row is the fair comparison.

### Built-in benchmark (`mako-client --benchmark --seconds 5 --warmup 3 --size 1280x720`, founder's options)

| Build | FPS | Presented per second | 1 % low |
|---|---:|---:|---:|
| main | 590, 574 | 551, 536 | 150, 152 |
| final | 612, 630 | 612, 630 | 151, 151 |

The verify skill's 1000 FPS floor is not reached on this laptop with these options on main either.

### Follow-up: where the rest of the frame goes (2026-11-29 evening)

Frame stats with GPU timing per section, Hills, 8 chunks, XWayland, main (`c5dbfcbd`): GPU work is about 0.49 ms of a 1.0 ms frame: terrain opaque 0.37 ms, translucent 0.06 ms, terrain cutout 0.02 ms, sky, hand and HUD about 0.04 ms together. The rest is the wait in swapchain acquire (0.87 ms mean): the XWayland present path, which also uses the same GPU (Xwayland and Mutter). Native Wayland showed 1414 instead of 1037 FPS for the same reason. Nothing in the client forces X11, so players on a Wayland session get the native path.

Present-path switches tried (temporary environment switches, not committed; frame stats without GPU timing, presented frames per second, medians of 3 interleaved runs; a Codex measurement ran on the same laptop for part of this batch, so treat the small differences as noise):

| Variant | Presented FPS (runs) | 1 % low |
|---|---:|---:|
| Mailbox, frame latency 2 (current) | 1073 (1102, 1073, 1024) | 620 |
| Mailbox, frame latency 3 | 1053 (1122, 1053, 1001) | 617 |
| Mailbox, frame latency 1 | 993 (522, 1071, 993) | 568 |
| Immediate, frame latency 2 | 919 (1094, 502, 919) | 398 |

Frame latency 1 and Immediate each had a run with a one-second stall. Dropping `COPY_SRC` from the swapchain usage (it lets F2 copy the frame) showed no gain either. The current present setup stays.

Terrain cutout is only 0.02 ms on Hills, so back-face culling for cutout cubes has nothing to win here; the shader changes in "Ideas not done" were measured as noise before (`benchmarks.md`). What is left at 8 chunks is the opaque terrain itself (vertex work and rasterising about 40 % more quads than with GPU occlusion culling, which costs more than it saves on this iGPU).

## Ranked causes (ms per frame at the measured rates)

1. Thrown-away frames from the 1 ms pacer: at main's 922 drawn / 628 shown, about 0.5 ms of every shown frame interval was spent on a frame nobody saw. Fixed by the hold (PR 1).
2. GPU occlusion culling on the iGPU: 1.24 ms → 0.97 ms per drawn frame at 8 chunks (809 → 1030-1102 drawn FPS), about 0.3 ms. Fixed by CPU culling on integrated GPUs up to 12 chunks (PR 2).
3. 1 ms window minimum on Linux: limited shown FPS to under 1000 once frames got faster than 1 ms; 951 → 987 shown and 414 → 564 1 % low on XWayland, 881 → 1414 on native Wayland. Fixed in PR 1.
4. Low Latency Mode: about 0.02 ms (2 %). Kept on.

## Ideas not done

From reading our renderer (estimates, not measured): one draw per section instead of up to 4 face runs; skip the overlay texture sample when a face has no overlay; back-face culling for cutout cubes; a small lightmap table instead of the per-vertex curve; a cheaper hand depth reset. With GPU culling off and frames near 1 ms, the remaining time is mostly terrain shading (opaque and cutout about 0.7 ms each in the GPU timing of the built-in benchmark).

Installed OneClient mods (names from the instance folder, descriptions from their public Modrinth pages): the only one that claims faster terrain rendering is Argentum (a 1.8.9 port of a Sodium-style terrain engine: section buffers, face-direction culling, an occlusion graph). The others are libraries, lighting (a Starlight port), memory (Sarcio), input and windowing (Pylon), text shadows (Sciophobia) and resource pack features (Cera).

### Founder's retest after the merge (2026-11-29 evening)

Isolated XWayland, 1280x720, 8 chunks, vsync and FPS caps off, game HUD and MangoHud overlay hidden, three process-cold runs per build, 12 s MangoHud sample per run (one camera revolution). The OneClient runs followed the Mako runs in a separate series, not interleaved.

| Build | Presented FPS (runs) | Presented 1 % low | Drawn FPS |
|---|---:|---:|---:|
| Mako before the pacing changes | 598 (585, 607, 598) | 378 | 1020 |
| Mako `c5dbfcbd` (both PRs) | **1162** (1137, 1166, 1162) | **619** | 1129 |
| OneClient 2.13.0 | 998 (1206, 996, 998) | 356 | |

Mako shows 16 % more frames per second than OneClient (median) and a 74 % higher 1 % low. OneClient's first run was the fastest single run; with separate series the averages can move with the laptop's temperature, the 1 % low gap is large either way.

### All clients after the merge (founder's runs, 2026-11-29 evening)

Same setup as the retest above (isolated XWayland, 1280x720, 8 chunks, vsync and caps off, each client's game HUD hidden with its own controls, one 12 s camera sweep per run, three runs per client). Each client ran in its own series on the same laptop. MangoHud logged Mako (Vulkan) and OneClient, Prism, Lunar and Dawn (OpenGL); Badlion used Mesa Gallium's per-frame frame-time log because MangoHud produced no log for it. Prism ran vanilla 1.8.9 with Temurin 8.

| Client | Median FPS | Median 1 % low | FPS by run |
|---|---:|---:|---|
| **Mako `c5dbfcbd`** | **1162** | **619** | 1137, 1166, 1162 |
| OneClient | 998 | 356 | 1206, 996, 998 |
| Vanilla 1.8.9 (Prism) | 594 | 245 | 517, 611, 594 |
| Dawn | 550 | 201 | 553, 549, 550 |
| Badlion | 539 | 230 | 539, 470, 606 |
| Lunar | 473 | 149 | 477, 473, 431 |

## Limits

- All clients were rerun by the founder after the merge (above), each in its own series, not interleaved; Badlion's frame times come from a different tool (Mesa) than the others (MangoHud).
- Sessions s2-s4 are discarded: MangoHud did not log (s2, s3), and in s4 a stray Mako test instance ran in the background.
- One iGPU only. Discrete GPUs keep GPU culling; the Windows window minimum is unchanged.

## Audit: what was looked at

- Run: Mako Client builds only. OneClient and Lunar were not started.
- Files read: `HILLS.md`, `results.json` and `frametimes/*.csv` in the video scratch folder; `~/.local/state/mako-video-benchmark/bench.py`, `resume/bench-console.log`, `resume/hills-8/*` and `resume/mango-hills/mako-config/options.txt` (our own scripts and logs); the file names in the OneClient instance `mods` folder; the MangoHud Vulkan layer manifest.
- Web: public Modrinth API project metadata for those mod IDs (no jars downloaded, no source read).
- Tools: MangoHud, `sensors`, `xdotool` (log toggle key only), `vulkaninfo` (layer check).
- Our code: `crates/mako-render`, `crates/mako-client`, `crates/mako-mods/src/paths.rs`.
- No .jar or .class file was opened, decompiled or read.
