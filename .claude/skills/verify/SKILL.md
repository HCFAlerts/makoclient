---
name: verify
description: Run the real client in benchmark mode and check that terrain, FPS and the screenshot are sane. Use before opening a PR that changes crates/mako-client, crates/mako-render, crates/mako-world or crates/mako-integrated-server. Unit tests do not catch a world that draws one chunk.
---

# Verify the client in a real run

Unit tests passed once while singleplayer drew only one chunk. This skill runs the game for a few seconds and checks the result.

## When to run

Run it before every PR that changes any of:

- `crates/mako-client`
- `crates/mako-render`
- `crates/mako-world`
- `crates/mako-integrated-server`

## Command

Windows (PowerShell, not Git Bash):

```powershell
.\tools\verify.ps1
```

Linux:

```sh
tools/verify.sh
```

The script:

1. Windows only: stops with `founder is gaming, run later` and exit code 2 if Valorant or Roblox has a window. Run it later. Do not bypass this.
2. Clears every `MAKO_*` variable (it reads the `MAKO_VERIFY_*` ones first).
3. Builds `cargo build --release -p mako-client --features mako-client/dev`.
4. Runs `mako-client --benchmark --seconds 5 --warmup 3 --size 1280x720` and reads the newest JSON and PNG in `<config>/benchmark/results`.
5. Prints PASS or FAIL with the numbers for each check, then a `Verified:` line.

Settings (environment variables):

- `MAKO_VERIFY_JOBS`: cargo `-j` value. Default 4. Use 2 when another build runs.
- `MAKO_VERIFY_MIN_FPS`: FPS floor. Default 1000.
- `MAKO_VERIFY_TOOLCHAIN` (Windows): for example `stable-x86_64-pc-windows-gnu`, to force a toolchain for cargo.
- Windows without Visual Studio Build Tools: if `RUSTUP_TOOLCHAIN` is not set and no MSVC linker is found, the script sets `RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-gnu` and prints one line about it.

## Checks

- Terrain sections visible >= 50.
- Terrain quads > 10,000.
- Draw calls >= 1.
- FPS >= the floor.
- A screenshot of the last frame exists, and at least 5 % of its sampled pixels differ from the top-left pixel (not one flat colour).
- The client exits with code 0. The benchmark fails loudly (exit code 1, `error` in the JSON) if it cannot create or open its world. It never measures an empty scene.

## How to read a failure

- `terrain sections visible` or `quads` too low: the world did not load or the renderer drew too little. Look at chunk loading, meshing and culling. Open the screenshot path the script prints.
- `screenshot is not one flat colour`: black or single-colour frame. The renderer or the sky or the surface is broken.
- `FPS` low: a real slowdown, or the PC is busy. Check for other builds. Do not lower the floor to pass.
- `benchmark ran` with an `error`: read the message. It names the world step that failed.
- `build` fail: fix the compile error. Same as any build.

## Rules

- Maximum 3 fix rounds. After round 3 still failing: stop and report to the founder with the failing lines.
- Never skip, sleep, retry or loosen a flaky check. Fix the cause. If a test is wrong, delete it and write why in the PR.
- Paste the final `Verified: ...` line into the PR body. Do not write one by hand.
- Do not run it while the founder is gaming (exit code 2). Say in the PR that it was not run and why.
