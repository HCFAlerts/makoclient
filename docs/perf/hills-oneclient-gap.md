# Hills: why OneClient looked faster than Mako Client (2026-11-29)

## Summary

On the Hills scene (Ryzen 5 PRO 5650U, Radeon iGPU on RADV, 1280x720 window through XWayland, 8 chunks, vsync off, no cap), MangoHud reported Mako Client at 603 FPS and OneClient at 787 FPS. The gap is not in rendering. Mako **draws** about 1250 frames per second on that scene (0.80 ms per frame, own frame log, same machine, same day, `tools/bench-vanilla.sh`). It **shows** only about 600 of them, because the present pacer shows a frame at most every 1 ms in a window, and a frame that starts less than 1 ms after the last present is drawn off screen and thrown away. At 0.8 ms per frame, every second frame is thrown away, so the shown rate is about 1 / 1.6 ms = 625 FPS. MangoHud counts presents, so it saw that number.

OneClient presents every frame it draws (787 drawn, 787 shown, about 1.27 ms of GPU work per frame). Mako needs about 0.8 ms per frame for the same view.

## Data

Existing runs (method in the video folder `HILLS.md`: medians of 3 x 30 s, MangoHud 0.8.3-rc1):

| Client | Shown FPS (MangoHud) | 1 % low | Mean GPU load | Mean CPU load | Mean GPU clock |
|---|---:|---:|---:|---:|---:|
| Mako Client | 603 | 336 | 97.2 % | 17.0 % | 1230 MHz |
| OneClient | 787 | 386 | 96.9 % | 14.6 % | 1155 MHz |
| Lunar Client | 551 | 213 | 95.0 % | 18.7 % | 1109 MHz |

Mako's own frame log, Hills, same build and machine (`tools/bench-vanilla.sh --views 8`, 14:45-14:52):

| Run | Drawn FPS | 1 % low | Median frame | Present mode |
|---|---:|---:|---:|---|
| 1 | 1271 | 721 | 0.79 ms | Mailbox, paced every 1 ms |
| 2 | 1257 | 662 | 0.81 ms | Mailbox, paced every 1 ms |
| 3 | 1213 | 669 | 0.83 ms | Mailbox, paced every 1 ms |

The client log shows the cause: "no tearing mode: presenting at most every 1ms, the frames in between are drawn but not shown".

All three clients are GPU-bound on this iGPU: GPU load stays at 95-97 % and CPU load at 15-19 % (of all 12 threads). The GPU clock moves between about 1050 and 1320 MHz from run to run (power and heat), which explains most of the spread between runs of one client.

## Fix

The pacer now holds a frame instead of drawing it off screen when the frame would not finish before the next present is due. It keeps an average of the recent frame work time. If the next present is due sooner than one frame of work, the event loop polls until it is due and then draws a frame that is shown. When several frames fit before the next present (fast GPUs, small scenes), the frames in between are still drawn off screen as before, so the drawn FPS counter on fast machines does not change.

Expected effect at 0.8 ms per frame: shown FPS from about 600 to about 1000 (the 1 ms window limit), drawn FPS from about 1250 to about 1000, less GPU work per second.

The hold is used only without an FPS cap (with a cap the limiter has already reserved the slot) and only until the frame's preparation (game tick, HUD, draw building) would reach the present deadline, so the pacer measures that preparation time as well.

### Before and after (2026-11-29, founder's run)

Same laptop and method as above, MangoHud logging 30 s inside a 60 s Mako measurement window, MangoHud overlay hidden. Load average 1.7-2.4 (desktop apps open), CPU limit 4.29 GHz, CPU 74-85 °C. Medians of 3 runs. The first version of the hold (without the two refinements above) was measured.

| Build | Shown FPS (MangoHud) | Shown 1 % low | Drawn FPS | GPU load | GPU clock |
|---|---:|---:|---:|---:|---:|
| main | 635 (636, 635, 623) | 330 | 803 | 94.3 % | 1088 MHz |
| hold | 747 (742, 747, 760) | 426 | 761 | 92.9 % | 1077 MHz |

Shown FPS +18 %, shown 1 % low +29 %. Drawn FPS -5 %: the frames that were thrown away are no longer drawn. Drawn FPS was lower than in the 14:45 runs (about 800 instead of about 1250) because the GPU ran at about 1080 MHz instead of higher clocks and the machine was busier; the comparison above is between runs of the same session. OneClient was not rerun in this session.

## Other GPU ideas (smaller, not done)

From reading our renderer (estimates, not measured):

1. Two-phase GPU occlusion culling costs about 18 small dispatches behind barriers per frame; try `MAKO_GPU_CULL=0` on integrated GPUs.
2. Up to 4 indirect draws per section per kind (face runs); one draw per section may be cheaper on GCN front ends.
3. The overlay texture sample runs for every fragment; skip it when the face has no overlay.
4. Cutout terrain is drawn without back-face culling.
5. The lightmap curve runs per vertex; a small table per frame would be cheaper.

Installed OneClient mods (names from the instance folder and their public Modrinth pages): the only one that claims faster terrain rendering is Argentum (a 1.8.9 port of a Sodium-style terrain engine: section buffers, face-direction culling, occlusion graph). The rest are libraries, lighting (Starlight port), memory (Sarcio), input/windowing (Pylon), text shadows (Sciophobia) and resource-pack features (Cera).

## Audit: what was looked at

- Run: only Mako Client (one test run, stopped early). OneClient and Lunar were not started; their existing MangoHud CSVs were read.
- Files read: `HILLS.md`, `results.json` and `frametimes/*.csv` in the video scratch folder; `~/.local/state/mako-video-benchmark/bench.py`, `resume/bench-console.log` and `resume/hills-8/*` (our own scripts and logs); the file names in the OneClient instance `mods` folder.
- Web: public Modrinth API project metadata for those mod IDs (no jars downloaded, no source read).
- Our code: `crates/mako-render` and `crates/mako-client`.
- No .jar or .class file was opened, decompiled or read.
