# Grim 1.8.9 research: review and next steps (2026-11-18)

The founder asked an outside research assistant which Grim checks a 1.8.9 client can trip, with a 62-scenario bot test plan. This file keeps what was checked, what is useful, and what to do next. Grim is GPL: use it only as a description of behaviour, never copy or translate its code.

## What was checked

- Grim `v2.3.74` is the latest release (2026-10-21). Confirmed with the GitHub API.
- Cited Grim issues and their states are correct: #2903 (jump apex Simulation, closed by #2944), #2898 (flowing water, fixed in 2.3.74), #2897 (BadPacketsU, fixed in 2.3.74), #2899 (NoSlow evidence, fixed), #2902 and #2918 (item frame Simulation, still open), #746 (PacketOrderB, open), #411 (bubble column, open), #2162 (cake, open), #2618 (connecting blocks, fixed), #1942 (AimModulo360 when mounting, fixed), #2866 (vanilla 1.8.9 flags on legacy forks, open).
- The water fix commit `04ca39b` is dated 2026-10-01.
- The Mako results it quotes are real (kb-web: Simulation=7 AntiKB=2 on the #255 run).
- Caveats: the "Windows CI failed" note is the GitHub billing block, not a code problem. Numbers it marks "confirmed" from our own docs and traces (idle reminder ticks, sprint-hit packet order) are our own data, not an independent source.

## Findings that change what we do

1. **Our runner uses the latest Grim release, not the alpha.** `tools/grim-server.sh` picks the newest Modrinth `release`, so today it runs 2.3.74. The 0.03 movement threshold fix (#2944) and the NoSlow fix (#2899) are only in the 2026-11-15 alpha. Run kb-web and the full suite once against that alpha before changing any physics for #242.
2. **We only test native Paper 1.8.8.** For 1.8.x the script installs Grim alone; ViaVersion, ViaBackwards and ViaRewind are added only for newer servers. Most real servers are modern Paper with ViaRewind, so add a pinned translated run (`--mc-version` with the Via plugins) to the Anticheat workflow.
3. **Known Grim false positives that also hit the stock 1.8.9 client:** sprint-hitting item frames (#2902), PacketOrderB through Via (#746), bubble columns through ViaRewind (#411), cake state (#2162). Do not change our code for these without a stock client comparison first.

## The 62 scenarios against ours

Already covered (same idea, maybe a different route): standing hit, sprint hit and miss, W-tap, strafe hits, moving target, teleported target, falling attack (jump-crit), idle/sprint/airborne knockback, knockback entering a web, blockhit and held sword use, stairs, slab landing, sneak edges, ice, ladder, soul sand, still water, idle reminder with small turns, walking correction, bridging, dig cancel and tool switch.

Missing, in priority order for PvP:

1. Jump reset: jump on the velocity tick and one tick later.
2. Trade hits: both players hit on the same tick, then one tick apart.
3. Chase combo: three hits on a retreating target.
4. Rod into melee: cast, reel, switch to the sword, hit.
5. Bow slowdown and punch-bow knockback.
6. Food to combat: eat while walking, switch to the sword, hit.
7. Hotbar under pressure: slot changes on the click ticks.
8. Full yaw turn and pitch clamp at ±90.
9. Knockback off a ledge, and knockback into a wall.
10. Water current plus a trade hit, lava entry and exit, explosion knockback.
11. Respawn after death while sprinting, chat focus while walking, drop and reselect.

Not expressible with the current route language: frame stall versus network delay, window clicks and acknowledgements, anvil and book, vehicles, bed and spectator. These need new route commands first.
