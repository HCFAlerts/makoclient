# Organization

## Roles

| Who | Does |
| --- | --- |
| Founder | Product, decisions, code with AI, testing on Windows and Linux, TikTok |
| Eda (`edaontop`) | Code with AI, then media |
| Friend | Graphics, cosmetics (Blockbench), videos, testing on Mac |
| AI agents | Write code, docs and tests. A human checks everything. |

## Who owns what (from 2026-11-13)

Each area has one owner. The owner decides and merges in that area. The other person may help, but asks the owner first.

| Area | Owner | Main places |
| --- | --- | --- |
| Minecraft versions: 1.8.9, then 1.21.11, 26.3 and later. Protocol, physics, world, rendering, vanilla menus and HUD, difftests | Founder | `mako-protocol`, `mako-physics`, `mako-world`, `mako-render`, `mako-difftest`, `tools/oracle-*` |
| Launcher: UI, sign-in, versions, updates, releases | Founder | `mako-launcher`, `launcher/`, `tools/package-*`, `tools/publish-*` |
| Built-in client features that are not UI: performance, settings, the server control channel | Founder | `mako-client` (core) |
| In-game UI and custom features: mod menu, HUD mods, HUD editor, themes, cosmetics UI | Eda | `mako-mods`, `mako-client` mod and HUD files, [15-in-game-ui.md](15-in-game-ui.md) |
| Peakstone: marketplace, mod API, signing | Eda | `Jan1k1/peakstone`, [14-peakstone.md](14-peakstone.md), [peakstone-api.md](peakstone-api.md) |
| Media: videos, TikTok, YouTube, website art | Eda (after the UI work), founder helps | `web/`, social accounts |

### How we work together

- **Branches.** Each person works on their own branches: `<name>/<topic>` (for example `eda/hud-editor`). Nobody pushes unfinished work to `main`; it goes to `wip/<topic>`.
- **Pull requests.** A change in the other person's area goes through a PR, and the owner reviews it. A change only in your own area may go straight to `main` after fmt, clippy and tests pass.
- **Shared files.** `app.rs`, `main.rs`, `Cargo.toml`, `Cargo.lock` and `AGENTS.md` are touched by both. Keep changes there small, pull before you start, and merge `main` often to avoid big conflicts.
- **Contracts between areas.** The mod API, the `mako:control` channel ([16-server-mod-control.md](16-server-mod-control.md)) and the Peakstone contract ([peakstone-api.md](peakstone-api.md)) are shared. A change to them needs a PR that both people approve.
- **Releases.** Only the founder publishes launcher and client releases. Dev build first; official release after the founder tests it.
- **Daily sync.** A short message in Discord: what I did, what I do next, what blocks me.
- **AI limits.** Each person runs their own agents on their own area, so two agents never edit the same files.

## Tools

| For | Tool |
| --- | --- |
| Code | Private GitHub repo `Jan1k1/mako-client` |
| Tasks | GitHub Projects: Backlog → This week → In progress → Done |
| CI | GitHub Actions (Windows + Linux, macOS later) |
| Team chat | Private Discord channel |
| Docs | `docs/` in the repo, in English |
| Decisions | [decisions.md](decisions.md) |

## Two machines, one source of truth

The founder switches between a Windows PC and a Linux laptop every day. GitHub is the only source of truth.

- **Start of work:** `git pull --rebase`, check issues, PRs and CI.
- **End of work:** commit and push everything. Unfinished work goes to a `wip/<topic>` branch and is pushed.
- Details: [AGENTS.md](../AGENTS.md).

## Weekly rhythm

**Every Sunday, 30 minutes:**
1. What got done this week?
2. Numbers: followers, waitlist, Discord, sales.
3. Is the roadmap still right? If not, update the dates in [09-roadmap.md](09-roadmap.md).
4. Pick next week's tasks.
5. Plan next week's TikTok videos.

## Tasks

- One task = one GitHub issue, written in English.
- Small tasks: done in 1–2 days.
- Every issue has a "done when" line.

## Code quality

- Small changes. One commit or PR = one thing.
- Every change passes CI:
  - `cargo fmt`,
  - `cargo clippy` with no warnings,
  - tests,
  - `cargo deny` (licenses) and `cargo audit` (security),
  - benchmark (must not get slower).
- Game behaviour is always checked with a differential test against Java.
- Architecture and decisions are written down in `docs/`.
- A human checks every change before it lands.

## AI rules

Full rules: [AGENTS.md](../AGENTS.md) (all AI agents) and [CLAUDE.md](../CLAUDE.md) (extra for Claude). Highlights:

- Everything in the repo is in English.
- Pull at the start, commit and push at the end.
- Commits are authored by the founder only. No AI co-authors or "made by AI" anywhere. `.githooks/commit-msg` enforces it.
- No GPL code and no decompiled Mojang code.
- No Minecraft jars, assets or decompiled code in the repo.
- Physics uses Java float math (see [03-architecture.md](03-architecture.md#java-float-math)).
- Every behaviour change has a differential test.
- No tokens in logs.
- `unsafe` only with a reason.
