# Client validation: 2026-11-09

## Goal

Restore CI health, establish a Java differential baseline for physics math, and verify the client with the workspace checks and local smoke scenarios.

## Work

1. Remove the unused `glam` dependency from `mako-physics`, which failed the latest CI run.
2. Add `mako-difftest` with a standalone Java math oracle; require a JDK in Linux and Windows CI.
3. Reproduce and fix floor conversion overflow with Java comparisons.
4. Run formatting, lint, build, tests, dependency checks, and local client smoke scenarios.

## Scope

The math oracle verifies Java numerical semantics. Full movement traces against a local vanilla client and packet timing comparisons remain necessary before claiming vanilla compatibility.

## Local results

- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo build --workspace`, and `cargo machete` pass.
- `cargo test --workspace`: 207 passed, one existing real-jar asset test ignored because it requires local Minecraft assets.
- `cargo test -p mako-difftest --release`: all three Java comparisons pass, also verified in debug mode. Local JDK: OpenJDK 25; CI uses Temurin 17.
- The floor differential test reproduced a debug-build subtraction overflow before the fix and passes after using explicit wrapping subtraction.
- `mako-client --smoke --checker --no-vsync`: 120 frames completed under Wayland and under X11 via XWayland. The Vulkan loader skipped the unavailable `dzn` driver; rendering completed successfully.
- All eight `--headless --bot <scenario> --seconds 3` demo scenarios completed 60 ticks each (480 total). These are execution smoke checks, not vanilla compatibility assertions.

## Physics benchmark

Existing `mako-physics` Divan `walk` benchmark, release profile, Fedora laptop. Baseline: `4244b64`. Each measurement uses 1,000 samples with 10 iterations per sample, run sequentially after compilation and smoke checks.

| Case | Before median | After median |
| --- | --- | --- |
| Idle tick | 395.2 ns | 410.3 ns |
| 1,000 ticks over terrain | 516.6 us | 518.0 us |

These are single local measurements with normal scheduling and power-management noise, not evidence of a performance improvement. There is no `mako-bench` crate yet.
