# Compatibility and performance

## Anticheat: behave like Java

Anticheats do not see our language. They see packets and movement.

- Movement must match vanilla of that version exactly, including Java float behaviour.
- Packets must have the same order and timing.
- We do not hide the client brand. We behave correctly instead of hiding.
- No features that give an advantage.

Note: "Grim does not flag us" is not enough. Hypixel uses Watchdog and says it does **not** guarantee any modification is safe and does not approve mods on request. One ban wave can destroy the brand. ([Hypixel Watchdog](https://support.hypixel.net/hc/en-us/articles/360019613300-About-the-Hypixel-Watchdog-System))

## Differential tests

Feed the same input to real Java and to our client. Compare the result. The best idea from Horizon.

**Math baseline (implemented):**
- Install a Java 17+ JDK and run `cargo test -p mako-difftest`. These tests also run in Linux and Windows CI; a missing JDK fails the tests.
- Our standalone Java oracle checks sine and cosine across all 65,536 lookup entries with positive and negative angles, square roots across float exponents, and floor conversion at integer boundaries and overflow. Results are compared by bits, with NaNs canonicalized for square roots.
- The oracle contains only math expressions and uses the JDK directly. It does not load Minecraft and does not validate player movement or packet timing.
- Regression found: floor conversion below `i32::MIN` must wrap the final subtraction like Java rather than panic in debug builds.

**What "1:1" means:**
- Bit for bit: movement, collisions, combat timing, knockback, packets (order, contents, timing per tick). This is what anticheats check, and the harnesses prove it.
- Same results, our own way: random numbers (same algorithm as `java.util.Random`), hit detection, inventory rules.
- Not 1:1 on purpose: rendering and frame timing. They must look right, not be pixel-identical; this is where we are faster.
- Approach (like Horizon): the real game is the oracle and the checklist. A Java oracle mod runs the real game, a Rust probe runs ours, a script compares. A behaviour ledger lists every needed behaviour as missing, done or proven. Rust code is never written from decompiled method bodies.

**1. Physics tests (movement traces):**
- A small Java program loads the 1.8.9 jar from the developer's own install (local only, never in the repo).
- It calls the player movement function with a given input (keys, rotation, nearby blocks).
- It writes every tick to JSON (position, velocity, on ground).
- A Rust test runs the same input in `mako-physics` and compares the numbers **exactly**.
- For 1.8.9 class names, use mappings with a permissive license (Legacy Fabric Yarn; check the license).
- Cases: walk, sprint, jump, sneak on edges, water, lava, ladder, cobweb, ice, snow, stairs, slabs, knockback.

**2. Packet tests (traffic recording):**
- A proxy between client and server records packets.
- Play the same scenario in vanilla 1.8.9 and in Mako.
- Compare packet order, types and contents.

**Local vanilla server (works today):**
- `tools/test-server.ps1 -AcceptEula -Background` (Windows) or `MAKO_ACCEPT_EULA=1 tools/test-server.sh` (Linux) downloads the official server jar for the version (SHA-1 checked) into `.local/` (git-ignored), offline mode, flat world, port 25570.
- Linux: the script sets `use-native-transport=false`. The old Netty epoll code in the 1.8.9 server breaks on new Java and floods the log.
- `cargo run -p mako-client -- --connect localhost:25570 --headless --seconds 12` joins it without a window.
- First result (2026-11-09, 1.8.9, debug build): 169 chunks loaded, 8,304 sections meshed in 33 ms (4 µs per section, flat world).

**3. Test server with anticheats:**
- Docker: Paper + ViaVersion/ViaBackwards/ViaRewind (for 1.8.9) + Grim.
- Offline mode, no accounts.
- Bots play scenarios (PvP, bridging, combos) and we read the flags.
- Internal testing only. We distribute none of it, so the plugins' GPL licenses do not matter.

**4. Real servers:**
- Only after steps 1–3.
- Alt accounts. Hundreds of hours, not a few games.
- Hypixel, practice servers, smaller servers with Vulcan and Polar.

Rule: never commit the Minecraft jar, decompiled code or assets.

## Performance: how to measure

Method based on Horizon (`tools/perf_bench.py`).

- Same world, same camera path, same settings for every client.
- Measure:
  - average FPS,
  - 1 % and 0.1 % lows (slowest frames),
  - startup time,
  - RAM,
  - **input lag** (click to photon): NVIDIA Reflex or a high-speed camera.
- Compare with: vanilla, vanilla + Sodium (1.21.11 and 26.x), Lunar, Dawn and Horizon. Beating plain vanilla alone proves nothing.
- Machines: founder's PC (Windows), laptop (Linux), a weak PC with integrated graphics. Later the friend's Mac.
- Linux: both X11 and Wayland.
- The benchmark runs in CI. If the client gets slower, CI fails.
- We publish the results. Anyone must be able to reproduce them.
- Every supported version gets its own published benchmark before it ships.
