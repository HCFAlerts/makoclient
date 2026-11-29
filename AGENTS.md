# Mako Client: rules for AI agents

Mako Client is a free, open-source (GPL-3.0) Minecraft: Java Edition PvP client written in Rust. Own engine. Multiplayer, plus singleplayer in an in-memory Rust world inside the client (no Java, no official server). First target: 1.8.9 (protocol 47). Windows and Linux from day one. A small website lives in `web/`.

Read `docs/README.md` before larger work. Architecture: `docs/03-architecture.md`. Decisions: `docs/decisions.md`. Contributors: also read `CONTRIBUTING.md`.

**Maintainer sections.** "Start of every session", "End of every task" steps 4 to 7 and "Updates to the founder" apply only when you work for the maintainer on their own machines, that is when `git config user.email` is `205965768+Jan1k1@users.noreply.github.com`. Everyone else skips them: work on a branch in your fork and open a pull request.

## Language

- Write everything in the repo in **English**: code, docs, plans, issues, commit messages, PR descriptions.
- Talk to the person you work for in the language they use (the maintainer usually uses Czech).

## Build environment

- Rust stable (`rust-toolchain.toml`). Workspace: `crates/*`.
- Tests require a Java 17+ JDK on `PATH` for `mako-difftest` math comparisons.
- Windows: run cargo from PowerShell, not Git Bash (Git Bash ships a coreutils `link` that breaks the MSVC linker). Without Visual Studio Build Tools, use the GNU toolchain locally: `rustup override set stable-x86_64-pc-windows-gnu`. The launcher needs the WebView2 runtime.
- Linux: needs `libxkbcommon-dev`, `libwayland-dev` and `libasound2-dev` (`alsa-lib-devel` on Fedora) to build. Sound runs through cpal's ALSA backend, which also works with PipeWire and PulseAudio.
- Launcher: Tauri 2 also needs GTK 3, WebKitGTK 4.1 and OpenSSL development packages (`gtk3-devel webkit2gtk4.1-devel openssl-devel` on Fedora). The updater uses the system TLS stack (OpenSSL on Linux, Schannel on Windows). Build with `cargo build -p mako-client -p mako-launcher`, then `cargo run -p mako-launcher`.
- GNOME app installation: `python tools/install-launcher.py`. Installs both current binaries to `~/.local/lib/mako-client` and registers Mako Launcher in the user applications menu. Re-run it after source updates. `--dev` installs the Dev build (offline play without sign-in) as a separate app, `--release` builds optimized binaries. Use `--minecraft-dir /path/to/install` if 1.8.9 assets are in a separate installation.
- Local preview of the website: `node tools/serve.mjs web 4321`.

## Start of every session

The founder works on two machines (Windows PC and Linux laptop) and switches every day. GitHub is the only source of truth.

1. `git config core.hooksPath .githooks` (once per clone).
2. `git status`. If there are uncommitted changes you did not make, stop and ask.
3. `git pull --rebase`.
4. Check GitHub: open issues, open PRs and the last CI run (`gh issue list`, `gh pr list`, `gh run list --limit 5`). Mention anything failing or blocking.

## End of every task

1. Everyday checks (when there is code), only for the crates the task changed, to keep the founder's laptop usable:
   - `cargo fmt --all`
   - `cargo clippy -p <crate> --all-targets -- -D warnings`
   - `cargo test -p <crate>`
   Fix failures. Never commit broken code to `main`.
2. Full checks only before a release, a Dev build, or a large merge to `main` (protocol, physics, inventory, renderer core, or many crates at once): `cargo clippy --all-targets -- -D warnings` and `cargo test --workspace`, including `mako-difftest`. Do not run the full workspace suite after every small change.
3. If the task touched the client, renderer, world or integrated server, run the verify skill (`tools/verify.ps1` / `tools/verify.sh`) and paste its summary into the PR. Details: `.claude/skills/verify/SKILL.md`.
4. Commit **everything** the task changed. Clear message in English, imperative mood ("Add chunk mesher").
5. `git push`. Nothing stays only on one machine.
6. Unfinished work at the end of a session: commit it to a branch `wip/<topic>` and push it. Never leave uncommitted work behind.
7. Send the founder a status update on Discord (see "Updates to the founder").

For launcher and client releases, update the Dev build first. Publish an official release only after the founder confirms that Dev build.

## Updates to the founder

The main session (not every subagent) posts a status update to the founder's Discord webhook at the end of every session and after every larger batch of work (merges, Dev builds, blockers).

- The webhook URL is a secret. It lives only in `~/.config/mako/discord-webhook` on each machine (Windows: `%USERPROFILE%\.config\mako\discord-webhook`). Never commit, log, print or paste it anywhere. If the file is missing, skip the update.
- Post one message with one embed (`POST <url>?wait=true`, JSON, UTF-8). Write it in simple Czech, short lines, no secrets or tokens.
  - `username`: `Mako Dev`. `title`: one line, what happened. `color`: green `5763719` all good, yellow `16705372` waiting or partly done, red `15548997` blocked or broken. `timestamp`: now, ISO 8601. `footer.text`: machine and branch.
  - `fields` (each `inline: false`): **Hotovo** (merged or finished, with PR links), **Běží / rozdělané** (open PRs and their state), **Čeká na tebe** (founder decisions or tests, or "nic"), **Prompt na pokračování** (a code block with the exact prompt the founder pastes into the next session, for example ```pokračuj podle #313```).
  - Field values have a 1024 character limit. Link GitHub items instead of describing them at length.
- The handoff for the next session still goes into a GitHub issue; the Discord message links to it.

## Authorship

- Use the git identity already configured on the machine. Never change `user.name` or `user.email`.
- AI tools are welcome. Every pull request says how AI was used, in its "AI use" section (see `.github/pull_request_template.md`): which tool and what it did, or "none".
- Whoever opens the pull request has read every changed line and ran the checks it lists. Report real results, including failures and what was not run.
- A commit message may name the AI tool in its text, but never add `Co-authored-by` or `Generated with` lines for AI tools. The full disclosure lives in the pull request.
- `.githooks/commit-msg` rejects such commit messages. Do not bypass it (`--no-verify` is forbidden).

## Hard rules (never break)

1. **No copied code with an incompatible license.** Never copy, translate or closely paraphrase code from GPL, LGPL, AGPL, PolyForm, ARR or unlicensed projects. This includes ViaVersion, ViaFabricPlus, ViaProxy, Iris, Sodium, Horizon (LGPL since 2026-11-15), OpenJDK and Minecraft mods. Ideas and features are fine; write the code from a description.
2. **No Mojang code or assets.** Never copy or translate decompiled Minecraft code. Never commit Minecraft jars, textures, sounds, models, language files or decompiled sources. Assets are loaded at runtime from the player's own install. The website uses only our own art.
3. **MIT/Apache code** (for example Azalea) may be reused only with its license notice kept. Record it in `THIRD_PARTY_NOTICES.md`.
4. **No secrets in the repo or logs.** Never log, print, commit or send Microsoft, Xbox or Minecraft tokens. Tokens live only in the OS keychain (refresh token) or memory (access token). Our backend never receives Microsoft or Minecraft tokens.
5. **No unfair-advantage features.** No reach, aim assist, autoclicker, X-ray, ESP or anything a server would call cheating. Every feature must be disableable by servers through the server API.
6. **Dependencies must be compatible with GPL-3.0** (MIT, Apache-2.0, BSD, Zlib, ISC, Unicode, MPL-2.0). `cargo deny` enforces this.
7. **No third-party trackers** on the website or in the client. Privacy is a core promise.

## Behaving exactly like vanilla

Anticheats see packets and movement, not our language. Small differences get players banned.

- Physics and combat must match the vanilla version bit for bit.
- Use `f32`/`f64` exactly where Java does. Keep Java's operation order. Never use `mul_add` or other FMA in game logic.
- 1.8.9 uses a 65,536-entry sine table, not exact `sin`. Match it.
- Packet order and timing must match vanilla.
- Every behaviour change needs a differential test against real Java (`mako-difftest`). No test, no merge.

## Code quality

- Rust stable, edition 2024. `cargo fmt`. `cargo clippy -- -D warnings` must pass.
- No comments or docstrings unless asked or the code is truly non-obvious.
- Follow existing code and naming in the crate you touch.
- Prefer existing open-source crates over writing our own (check the license first).
- `unsafe` only in small modules, with a one-line `// SAFETY:` reason.
- Errors: `thiserror` in libraries, `anyhow` only in binaries and tools.
- No `unwrap()`/`expect()` on data from the network or disk. Validate sizes and depths of all packet and NBT data.
- Hot paths (render, meshing, packet decode): no allocation per frame or per packet where avoidable. Check with the benchmark.
- Never weaken a test, a lint or a CI check to make it pass. Fix the cause.
- No dead code, no commented-out code, no TODOs without an issue.

## Work process

- Small changes. One commit or PR = one thing.
- Before you say "done": build, test, lint, commit, push. Report real results, including failures.
- Plans for multi-step work go in English, in the GitHub issue or in `docs/`.
- New decision → add a row to `docs/decisions.md`. Architecture change → update `docs/03-architecture.md`.
- Performance-sensitive change → run `mako-bench` and report before/after.
- Platform code must work on Windows and Linux (X11 and Wayland). Do not break macOS builds.
- Never force-push `main`.
