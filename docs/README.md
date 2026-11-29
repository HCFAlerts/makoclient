# Mako Client docs

Status (2026-11-23): The 1.8.9 client is playable online. Real-account sign-in and online joins work, including Hypixel. Singleplayer is an in-memory world inside the client. The closed beta is planned for early December 2026, 1.8.9 only. 1.21.11 is paused until 1.8.9 ships. The plan is in #447. The open beta list is in #23.

## Index

| File | Topic |
| --- | --- |
| [01-vision-and-market.md](01-vision-and-market.md) | What we build, why, and the competition |
| [02-product.md](02-product.md) | Versions, platforms, PvP features, mods |
| [03-architecture.md](03-architecture.md) | Engine design, crates, libraries |
| [04-compatibility-and-performance.md](04-compatibility-and-performance.md) | Anticheat, differential tests, benchmarks |
| [anticheat-testing.md](anticheat-testing.md) | Grim test run results and missing bot scenarios |
| [packet-recorder.md](packet-recorder.md) | Record what a server sends and replay it locally (founder guide) |
| [05-security.md](05-security.md) | Tokens, updates, signing, backend, mods |
| [06-marketing.md](06-marketing.md) | TikTok, Discord, viral scenario |
| [07-money.md](07-money.md) | Early access, prices, payments, refunds |
| [08-legal.md](08-legal.md) | Licenses, Mojang, mods, GDPR, age |
| [open-source-release.md](open-source-release.md) | Audit and plan for releasing the client under GPL-3.0 |
| [09-roadmap.md](09-roadmap.md) | Phases, dates, decision points |
| [10-organization.md](10-organization.md) | How we work, roles, tools, code quality |
| [11-ui-design.md](11-ui-design.md) | UI style (Feather-like, Mako blue), screens |
| [12-tooling.md](12-tooling.md) | Modern Rust tools, faster builds, release optimization |
| [14-peakstone.md](14-peakstone.md) | Peakstone mod marketplace and the Mako ecosystem |
| [peakstone-api.md](peakstone-api.md) | Contract v1 between Peakstone and the launcher: endpoints, snapshot, `.mpk` packages, permissions, signing |
| [15-in-game-ui.md](15-in-game-ui.md) | In-game mod menu, HUD editor, profiles and themes |
| [16-server-mod-control.md](16-server-mod-control.md) | `mako:control`: how servers turn Mako mods off |
| [server-control-features.md](server-control-features.md) | Public list of every feature a server can turn off, generated from the mod registry |
| [17-cosmetics-backend.md](17-cosmetics-backend.md) | Plan: how cosmetics sync between Mako players, accounts, shop |
| [17-minecraft-1-21-11.md](17-minecraft-1-21-11.md) | Minecraft 1.21.11: what it needs, how versions are separated, slices |
| [wishlist.md](wishlist.md) | What players ask for, with sources and priority |
| [plans/2026-11-18-competitor-ideas.md](plans/2026-11-18-competitor-ideas.md) | Ideas from Horizon, Lunar and other clients (November 2026) |
| [plans/2026-11-18-store-and-beta-access.md](plans/2026-11-18-store-and-beta-access.md) | Plan: waitlist, beta access purchase, how the launcher learns about it, in-game Store |
| [plans/2026-11-20-client-importer.md](plans/2026-11-20-client-importer.md) | Plan: import settings, sounds, servers, resource packs, mods and HUD positions from Lunar, Feather, Dawn, Badlion, LabyMod and vanilla |
| [decisions.md](decisions.md) | Every decision, with date |
| [risks-and-questions.md](risks-and-questions.md) | Risks and open questions |

## Now (phase 0)

1. Done: the domain `makoclient.com` is in use by the live Workers.
2. Claim `@makoclient` on TikTok, YouTube and X. Create the Discord server.
3. Check the "Mako" trademark on [TMview](https://www.tmdn.org/tmview/).
4. Done: website with a waitlist (`web/`, #252, #279).
5. Done: Azure app and Minecraft API access approved by Mojang (confirmed 2026-11-18).
6. First TikTok video.

Details: [09-roadmap.md](09-roadmap.md).
- [13-vanilla-checklist.md](13-vanilla-checklist.md): everything needed to match vanilla 1.8.9, with status and owner
