# Mako Client: rules for AI agents

Mako Client is a closed-source Minecraft: Java Edition PvP client written in Rust. Own engine, multiplayer only. First target: 1.8.9 (protocol 47). Windows and Linux from day one.

Read `docs/README.md` before larger work. Architecture: `docs/03-architektura.md`. Decisions: `docs/rozhodnuti.md`. Docs are in Czech.

## Hard rules (never break)

1. **No copied code with an incompatible license.** Never copy, translate or closely paraphrase code from GPL, LGPL, AGPL, PolyForm, ARR or unlicensed projects. This includes ViaVersion, ViaFabricPlus, ViaProxy, Iris, Sodium, OpenJDK and Minecraft mods. Ideas and features are fine; write the code from a description.
2. **No Mojang code or assets.** Never copy or translate decompiled Minecraft code. Never commit Minecraft jars, textures, sounds, models, language files or decompiled sources. Assets are loaded at runtime from the player's own install.
3. **MIT/Apache code** (for example Horizon, Azalea) may be reused only with its license notice kept. Record it in `THIRD_PARTY_NOTICES.md`.
4. **No secrets in the repo or logs.** Never log, print, commit or send Microsoft, Xbox or Minecraft tokens. Tokens live only in the OS keychain (refresh token) or memory (access token). Our backend never receives Microsoft or Minecraft tokens.
5. **No unfair-advantage features.** No reach, aim assist, autoclicker, X-ray, ESP or anything a server would call cheating. Every feature must be disableable by servers through the server API.
6. **Dependencies must allow closed source** (MIT, Apache-2.0, BSD, Zlib, ISC, Unicode). `cargo deny` enforces this.

## Behaving exactly like vanilla

Anticheats see packets and movement, not our language. Small differences get players banned.

- Physics and combat must match the vanilla version bit for bit.
- Use `f32`/`f64` exactly where Java does. Keep Java's operation order. Never use `mul_add` or other FMA in game logic.
- 1.8.9 uses a 65,536-entry sine table, not exact `sin`. Match it.
- Packet order and timing must match vanilla.
- Every behaviour change needs a differential test against real Java (`mako-difftest`). No test, no merge.

## Code style

- Rust stable, edition 2024. `cargo fmt`. `cargo clippy -- -D warnings` must pass.
- No comments or docstrings unless asked or the code is truly non-obvious.
- Follow existing code and naming in the crate you touch.
- Prefer existing open-source crates over writing our own (check the license first).
- `unsafe` only in small modules, with a one-line `// SAFETY:` reason.
- Errors: `thiserror` in libraries, `anyhow` only in binaries and tools.
- No `unwrap()`/`expect()` on data from the network or disk. Validate sizes and depths of all packet and NBT data.
- Hot paths (render, meshing, packet decode): no allocation per frame or per packet where avoidable. Check with the benchmark.

## Work process

- Small changes. One pull request = one thing.
- Before you say "done": build, run tests, run clippy. Report real results, including failures.
- Never weaken a test, a lint or a CI check to make it pass. Fix the cause.
- Do not commit or push unless asked. Never force-push `main`.
- New decision → add a row to `docs/rozhodnuti.md`. Architecture change → update `docs/03-architektura.md`.
- Performance-sensitive change → run `mako-bench` and report before/after.
- Platform code must work on Windows and Linux (X11 and Wayland). Do not break macOS builds.
