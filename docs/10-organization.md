# Organization

## Roles

| Who | Does |
| --- | --- |
| Founder | Product, decisions, code with AI, testing on Windows and Linux, TikTok |
| Friend | Graphics, cosmetics (Blockbench), videos, testing on Mac |
| AI agents | Write code, docs and tests. A human checks everything. |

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
