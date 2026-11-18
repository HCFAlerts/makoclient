# Anticheat testing

Goal: zero Grim flags in every scenario before anyone plays on a real network.

## Setup

The setup already exists. Full description: `docs/04-compatibility-and-performance.md`, section "Anticheat test server".

- `tools/grim-server.ps1` / `.sh`: downloads Paper 1.8.8 (PaperMC API, SHA-256 checked) and GrimAC (Modrinth, SHA-512 checked) into `.local/grim-server/` (git-ignored). Offline mode, port 25571, flat world, Grim logs every flag and never kicks.
- `tools/anticheat-test.ps1` / `.sh`: runs every `--bot` scenario and prints a table.
- `tools/grim-report.ps1` / `.sh`: counts flags per check in a log range.

Why Paper 1.8.8: most big 1.8 PvP networks run a 1.8.8 server fork, and the 1.8.9 client joins it natively, with no ViaVersion between. A newer Paper with ViaVersion changes the packets the server sees. Use `-McVersion latest` for that second setup.

Java: Paper 1.8.8 runs on Java 25 (installed here) with `java.nio` and `java.lang` opened. No Java 8 needed.

EULA: the founder accepts the Minecraft EULA by running `grim-server` with `-AcceptEula` (or `MAKO_ACCEPT_EULA=1`). Agents must not accept it for the founder.

Run with an existing build, no cargo:

```
tools\grim-server.ps1 -Background -McVersion 1.8.8
$m = @(Get-Content .local\grim-server\logs\latest.log).Count
& "$env:LOCALAPPDATA\Mako Launcher Dev\mako-client.exe" --connect localhost:25571 --name Bot --headless --bot sprint-jump --seconds 20
tools\grim-report.ps1 -FromLine $m -Player Bot
tools\grim-server.ps1 -Stop
```

Do not start the Dev client with `--help`: it ignores the flag and opens a window.

## Scenarios

| Scenario | What the bot does | Needs |
| --- | --- | --- |
| idle | stands still | |
| walk | holds forward | |
| sprint | forward + sprint | |
| sprint-jump | forward + sprint + jump | |
| strafe-circle | sprints and turns 4.5 degrees per tick | |
| sneak-edge | sneaks forward | an edge (flat world has none) |
| stairs | sprints forward | stairs (flat world has none) |
| jump-spam | forward + jump | |
| swing | swings the arm every 10 ticks | a target for real combat checks |

## Results

Run on 2026-11-17: Paper 1.8.8 build 445, GrimAC 2.3.74, Dev client, 20 seconds per scenario, one player named Bot.

| Scenario | Flags | Grim check |
| --- | --- | --- |
| idle | 0 | none |
| walk | 0 | none |
| sprint | 0 | none |
| sprint-jump | 0 | none |
| strafe-circle | 0 | none |
| sneak-edge | 0 | none |
| stairs | 0 | none |
| jump-spam | 0 | none |
| swing | 0 | none |

"Clean" here means clean on a flat world. Stairs, slabs, edges, water, ladders and combat are not really exercised yet.

## Missing for full coverage

The bot only sends movement input and arm swings. These are missing, in order of value:

1. Terrain scenarios need a world with features: stairs, slabs, a ledge, water, a ladder, ice, soul sand, cobweb. Server side: a small prebuilt flat world, or a bot command that asks the server to build it. Client side: the bot needs to walk a route (a list of inputs per tick) instead of one fixed input.
2. Combat: a second bot or a server-spawned target, then the bot attacks it (use entity packet with the correct look direction). Grim checks Reach, hitbox, aim and combat packet order only with a real target.
3. Block place and break: dig, place and hotbar packets with a real held item. Needs creative or a given item.
4. Fall and damage: the bot must accept knockback and fall damage and keep moving. Needs a start height (server command or teleport).
5. Knockback: a target that hits the bot, so the client velocity handling is tested.
6. A route format for bot scenarios (file or CLI list) so new scenarios do not need a code change.

## Route scenarios (issue #214)

Run: `toolsnticheat-test.ps1` builds the world from `tools/anticheat/world.route`, then runs every scenario in `tools/anticheat/scenarios/`. `--bot-route <file>` runs one route. Route format: one line per segment, `<ticks> <tokens>`; tokens: forward back left right jump sneak sprint lhold rhold lclick[=N] rclick[=N] yaw=F pitch=F turn=F aim=player slot=N. `chat <text>` sends chat or a command. `repeat N` ... `end` loops. `# target: <name>` starts a second client (Target) from `tools/anticheat/targets/<name>.route`.

One full run on 2026-11-17 (Paper 1.8.8, GrimAC 2.3.74): 0 flags in all 23 route scenarios. An earlier hit-stand run had 2 Reach flags (3.0217 and 3.0052 blocks). It did not repeat after the bot picked targets before entity smoothing, like app.rs. Needs repeat runs.

Not done: repeat runs for Reach, GitHub issues, .sh scripts untested on Linux.
