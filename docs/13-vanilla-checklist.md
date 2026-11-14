# Vanilla 1.8.9 checklist

Everything the client needs to feel and play like vanilla 1.8.9. Pick an item, put your name in **Who**, open a branch, tick it when merged.

Status: ✅ done · 🟡 partly · ⬜ not started. Parity column: how we prove it matches Java (oracle = `tools/oracle-189` trace, server = test server, visual = side-by-side screenshot).

Rules for everything below: no Mojang code. Textures, sounds, fonts and language files are read at runtime from the player's own 1.8.9 jar and assets; nothing from Mojang is committed.

## 1. Movement and physics

| Item | Status | Parity | Who |
| --- | --- | --- | --- |
| Walk, sprint, sneak, jump, strafe | ✅ | oracle | |
| Water, lava, ladder, web, soul sand, slime, ice | ✅ | oracle | |
| Stairs, slabs, snow, fences (step-up, collision) | ✅ | oracle | |
| Knockback (ground, air), explosions | ✅ | oracle + server | |
| Movement and sprint/sneak packets | ✅ | oracle | |
| Potion effects: speed, slowness, jump boost, blindness (no sprint) read from the effect list every tick, negative amplifiers, removal; unit tested, NOT validated against the real client (no oracle scenario) | 🟡 | oracle | |
| Potion effects on the local player (entity effect and remove packets; haste and mining fatigue used for digging) | 🟡 | oracle | |
| Flowing water push (shallow current and waterfall), climbing and sneaking on ladders and vines, stepping onto beds, collision with closed doors and both open hinge states, trapdoor halves and open panels, isolated panes and connections to stained panes, bars, glass and stone, straight and corner walls | ✅ | oracle (movement traces 501–514 and 520–522) | |
| Using an item while moving (eat, drink, bow, sword block): 0.2 input slowdown, sprint ends when use starts and restarts on release, jumping and strafing while blocking | ✅ | oracle | |
| Sprint-hit slowdown and sprint reset (W-tap) | ✅ | oracle | |
| Creative flying (double-tap jump within 6 ticks, Player Abilities both ways, landing ends flight) and spectator (noclip, forced flight, no ladders): unit tested, NOT validated; gaps: walk speed attribute modifiers from Entity Properties | 🟡 | oracle | |
| Fall distance and damage hand-off, including Jump Boost, full damage on hay bales, and slime bounce or full damage when sneaking. The server applies damage after the client's landing packet. | ✅ | oracle + integrated server health (movement traces 515–519 and 523 for landing in shallow water); gap: the water splash sound on entering water is not modelled | |
| Riding: Attach Entity, player follows the vehicle (boat, minecart, horse offsets), look and Steer Vehicle packets each tick, sneak unmounts; unit tested, NOT validated; gaps: horse jump charge, client-side boat prediction | 🟡 | oracle | |

The [movement dev scene](images/movement-blocks-189.png) shows collision boxes and marks the climbable vine face. Render it with `cargo run -p mako-client --features mako-client/dev -- --scene movement-blocks --screenshot movement.png`.

## 2. Combat

| Item | Status | Parity | Who |
| --- | --- | --- | --- |
| Pick target under crosshair (3.0 survival entity reach, up to 6.0 in creative, eye ray, hitbox border, selection outlines of plants, torches, slabs, snow layers, fences, gates, walls, panes) | 🟡 | oracle | |
| Attack packet + arm swing packet in vanilla order | ✅ | oracle | |
| Click cooldown (10-tick miss delay, reset on release) | ✅ | oracle | |
| Mobs and objects as targets: fixed-size kinds (see docs/04); gap: sizes that depend on entity metadata (baby zombies and animals, skeleton type, slime and magma cube size, guardian, armor stand, horse), item frames, paintings, leash knots, falling blocks, ender dragon parts | 🟡 | oracle | |
| Pick gaps: 3-tick smoothing of other players, mushrooms, remaining outline-only blocks, riding | ⬜ | oracle | |
| Block digging on left click (bare hand or tool, on the ground or airborne, in water or not, survival and creative; tool class and tier speeds, harvest rule, Efficiency, Haste, Mining Fatigue, Aqua Affinity, tool change, tag change and server held slot change while digging; gaps: adventure mode, blocks missing from the hardness table do not dig) | 🟡 | oracle | |
| Right click use of the held item in the air: use packet with the held stack bytes, release packet, 4-tick repeat delay, press and release rules, slot change and server stack replacement ending a use, entity interact packets before the use | ✅ | oracle | |
| Sword block, eat (apple, golden apple, steak), drink (potion, milk), bow draw and release with arrow and durability, throw (snowball, egg, ender pearl, splash potion), fishing rod cast and reel, creative differences | ✅ | oracle | |
| Block hitting: left click, swing and block digging do nothing while a use is active; a dig in progress blocks right click | ✅ | oracle | |
| Block placement on a block face: packet with position, face and cursor bytes, placement check (replaceable cell, player and entity overlap) before the packet, client-side set and count, creative, last item; plain cube blocks only | 🟡 | oracle | |
| Directional block placement: stairs and slabs by clicked face and cursor height, slab merging, log axes, torches and ladders, furnaces and pistons, double chest facing and triple-chest refusal, door hinges and both halves, server-placed standing and wall signs and both halves of a bed | ✅ | oracle | 38 scenarios prefixed `195_placement_` also cover creative count, sneak-use with empty hand and with a held block, and placing on the top or side at Y=255. Sign editor UI is pending. |
| Item use rules, unit tested, NOT validated against the real client: flint and steel (fire and wear), empty and full buckets (liquid trace, next free slot), boats (water and room); right click on doors, buttons, levers and containers is in the activation row; gaps: Unbreaking on bows, maps, books, eating effects, mob interaction results | 🟡 | oracle | |
| Hurt animation, red flash (other players done), damage tilt of the own camera | 🟡 | visual | |
| Projectiles: arrows, snowballs, eggs, rods, pearls | ⬜ | server | |
| Critical and enchanted hit particles: falling attacks, qualifying damage enchantments and Animation packets 4 and 5. Separate sprites, three waves from the target's bounds, and age 1 at spawn | 🟡 | oracle, visual | Grounded and falling player attacks with plain and Sharpness weapons, plus both packet animations, were recorded. Spawn randomness is approximate. |

## 3. World and blocks

| Item | Status | Parity | Who |
| --- | --- | --- | --- |
| Chunk loading, block changes, explosions | ✅ | server | |
| Block rendering (cubes, cutout, translucent) | ✅ | visual | |
| Non-cube block models (stairs, fences, torches, plants, liquids shape) | 🟡 | visual | |
| Smooth lighting and ambient occlusion, sky and block light: sky and block light stored per section from Chunk Data and Map Chunk Bulk, local relight on block changes and explosions (flood fill, 1.8.9 emission and opacity), flat and smooth per-vertex light, ambient occlusion 0.2 per solid cell, 1.8.9 lightmap with warm torch tint and 0.05 ambient floor, sun brightness from the time of day, so night is dark ([screenshot](images/lighting.png)); the Smooth Lighting option cycles Off/Minimum/Maximum and remeshes the loaded sections; gaps: no torch flicker, no End lightmap tweak, entities and held items are not lit (#19) | 🟡 | visual | |
| Biome colours (grass, leaves, water) | 🟡 | visual | |
| Sky colour from the biome temperature (plains) and the daylight factor, sun and moon (30 and 20 block quads at 100 blocks, additive, moon phase by day mod 8, textures read from the player's jar), about 1500 stars from our own seeded field, sunrise and sunset glow, sky plane and dark void plane, linear distance fog from 75 % to 100 % of the render distance on terrain, entities and boxes, frame clear colour equal to the fog colour, day/night cycle from the Time Update packet (negative value = stopped clock, advances 1 per tick with the partial tick; demo world fixed at noon), Nether red fog without sky objects, End dark fog ([screenshot](images/sky.png)); clouds: 256x256 `clouds.png` alpha mask read from the player's jar, 12 block cells at height 128 (Overworld only), drift toward +X at 0.03 blocks per tick, fast (one flat layer) and fancy (4 block slabs with side faces, top 1.0, sides 0.9 and 0.8, bottom 0.7), colour from the daylight (dark grey-blue at night, orange tint at sunrise and sunset), fade with the fog, mesh built only when the cell under the camera or the options change, the Clouds option cycles Off/Fast/Fancy and Graphics Fast downgrades Fancy clouds to Fast ([screenshot](images/clouds-fancy.png); `--scene clouds-fast`, `clouds-fancy`, `clouds-sunset`, `clouds-night`, `clouds-above`); gaps: exact vanilla cloud colour and offset not compared side by side, underwater and lava fog, per-biome sky colour (plains is used everywhere), terrain is not dimmed at night (lighting is separate) | 🟡 | visual | |
| Weather (rain, snow, lightning): Change Game State reasons 1, 2, 7 and 8 (begin and end raining ease by 0.2 per second, equal to 0.01 per tick; strengths set directly and clamped), spawn global entity lightning bolts (jagged white bolt with a pale blue halo, about 0.35 s with flicker, sky and world flash to full brightness), rain and snow streaks in a square column grid of radius 10 around the camera drawn in one instanced call (streak top is the highest block that stops movement or holds water or lava, light from that spot, fade by distance, textures `rain.png` and `snow.png` read from the player's jar), rain or snow per column from a 1.8.9 biome table (snow below temperature 0.15 after the 0.05 per 30 blocks cooling above y 64, nothing in desert, savanna and mesa biomes), sun brightness scaled by (1 - rain 5/16) and (1 - thunder 5/16), sky colour desaturated and darkened by rain and thunder, fog dimmed, sun, moon and stars fade out with rain, off in the Nether and End ([rain](images/weather-rain.png), [snow](images/weather-snow.png), [thunder](images/weather-thunder.png)); gaps: no splash particles or rain sounds, no thunder sound, no rain on water ripples, strikes do not set fire, bolt is not split into layered quads like vanilla, no fast graphics radius of 5, numbers not compared with the real client | 🟡 | visual | |
| Block breaking (progress, crack overlay, dig packets): the own dig shows crack stage floor(progress x 10) - 1 (0 to 9, nothing below 0.1) every tick and drops it when the dig finishes or aborts; other players come from the Block Break Animation packet (0x25, one entry per entity id, a stage outside 0 to 9 removes it, entries expire after 400 ticks, the own id is ignored); `destroy_stage_0..9` are read from the player's jar and drawn over the block's selection box with the multiply blend (source colour x destination colour twice), alpha cut-off, depth bias, depth test on and depth write off, before translucent blocks ([screenshot](images/break-crack.png)); gap: non-cube shapes use their selection box, not their model | 🟡 | oracle | |
| Block placing (use packet, face, cursor position); packet bytes pinned by the oracle only for plain cubes | 🟡 | oracle | |
| Block outline under crosshair: 2 px black lines at 40 % opacity, drawn from the interpolated eye. Oracle covers stairs (full outline with stepped ray targets), doors, trapdoors, rails, ladders, vines, switches, signs, double plants and crops | 🟡 | oracle, visual | 224 recorded states. Hidden with F1, in free fly, adventure and spectator mode, with the eye in water and when an entity is targeted. |
| Signs, banners, skulls, chests, beacons (tile entities): the Update Block Entity (0x35), Update Sign (0x33) and Block Action (0x24) packets and a bounded NBT reader; a per-world index of tile blocks (rebuilt only when it changes); single and double chests, trapped and ender chests with the lid animation from Block Action (0.1 per tick, vanilla ease), standing and wall signs with their text, skulls (skeleton, wither, zombie, player, creeper; the player skin of the owner is not fetched), banners with base colour and up to 16 patterns, beacon beams with stained glass tint, enchanting table with the floating book, end portal surface ([screenshot](images/tile-entities.png)); mob spawner cage with a spinning mob box (flat colour until the mob models land, [screenshot](images/tile-spawner-portal.png)); chest, trapped chest, ender chest, the five skulls and banners (base colour only) as items in the GUI and in hand ([screenshot](images/tile-items.png)); gaps: banner patterns on the item, item frames (not drawn at all yet), the beacon beam only shows with levels above 0, signs and chests are not lit by flicker | 🟡 | visual | |
| Particles (break, walk, crit, potion, smoke): Particle packet (count 0 and gaussian spread, long distance, Decreased and Minimal option), block break (64 pieces) and dig hit, sprint dust, crits, explosions, World Effect 2000 smoke, 2001 break, 2002 potion swirls, 2004 spawner, 2005 bone meal, ambient torch, fire, lava, redstone ore, portal and enchanting table particles in a 16 block cube, one batched draw with 4000 particle cap, per-tick rules bit-exact against the real client ([screenshot](images/particles.png)); gaps: spawn parameters (lifetime, size, colour, speed) are fitted to the recorded ranges and are not bit-exact, water wake and item crack particles, swim and walk splashes, ambient potion swirls on entities, rain splashes, footsteps, explosion emitter children, dig hit every 4 ticks instead of every tick, break pieces ignore block meta | 🟡 | oracle (ticks), visual (spawns) | |
| Animated textures: every `.mcmeta` animation of the player's 1.8.9 jar (water still and flowing, lava still and flowing, fire layers, portal, sea lantern, rough prismarine; frame time, explicit frame order and per-frame time, interpolation, frames scaled to the atlas tile size), advanced once per game tick, only the changed tiles are uploaded to the atlas ([screenshot](images/animated-textures.png)); gaps: item and GUI textures are not animated (compass, clock), no mipmaps, animation stops while no world is loaded | 🟡 | visual | |
 
## 4. Entities

| Item | Status | Parity | Who |
| --- | --- | --- | --- |
| Track spawn, move, look, teleport, destroy | ✅ | server | |
| Interpolated movement (vanilla 3-step lerp): players done; mobs and objects still drawn as smoothed boxes | 🟡 | visual | |
| Player model: classic and slim, outer layers shown per the skin parts byte (entity metadata 10; the own player shows all parts), default Steve/Alex picked from the UUID and read from the player's jar, head yaw/pitch, body yaw, walk, sneak, invisible players hidden, own player not lowered while sneaking ([screenshots](images/players-walking.png)); arm pose while holding, blocking and aiming; gaps: world lighting on entities, death animation | 🟡 | visual | |
| Skins and capes: URLs and the slim flag from the player list `textures` property; the own player falls back to the public session server profile when the list has none for its UUID (like vanilla); offline servers and players without textures keep the default skin by UUID; the slim model is used only once the skin has loaded (like vanilla). PNGs are fetched only over https from `textures.minecraft.net` (hash checked, 256 KB limit) by three worker threads, decoded and checked off the render thread (64x64, or legacy 64x32 converted with mirrored left limbs and the vanilla alpha fixes; capes 64x32), cached on disk as `<cache>/skins/<hash>.png`, and uploaded into 248 slots of the entity sheet (least recently used slot reused). Capes follow the vanilla cape swing (chasing position, walk bob, sneak lift) and need the cape skin part. Gap: tab list heads still show the default face | ✅ | visual | |
| Name tags (see-through, sneaking ones faint and hidden behind walls, 64/32 block range, [screenshot](images/players-name-tag-through-wall.png)); scoreboard team prefix, suffix and colours, team name tag visibility rules, below-name objective line within 10 blocks and not while sneaking, hidden with F1 ([screenshot](images/view-third-person-back.png)); gap: translucent friendly invisible players | 🟡 | visual | |
| Player list packet (add, remove, gamemode, ping, display name, textures property parsed), tab list header and footer, tab list rendering ([screenshot](images/server-ui-tab-list.png)) | ✅ | server | |
| Held item and armour on players: the Entity Equipment packet (0x04) and the spawn packet item are stored per entity (item, damage, leather dye from NBT `display.color`, enchanted flag); the own player reads the held hotbar slot and armour slots 5 to 8. Armour boxes (inflate 1.0, leggings 0.5, mirrored left limbs) use `models/armor/<material>_layer_1/2.png` (leather tinted, plus the overlay layer) read from the player jar; held items use the `thirdperson` display transform of the item model JSON: blocks as 3D models, flat items as 1/16 thick extruded sprites; the right arm lifts when holding, turns in when blocking with a sword and aims with a bow ([screenshot](images/players-armour.png)). Gaps: enchantment glint, bow draw frames of other players (the first pull frame is shown), sneaking item offset, banners, skulls, chests and other entity-rendered items | 🟡 | visual | |
| First person hand: empty right arm with the own skin and sleeve, held blocks and flat items with the `firstperson` display transform, swing, equip lower and raise (0.4 per tick), walk bob, sword block pose, eat and drink shake, bow draw (pull frames and stretch), drawn in an own pass with FOV 70 and cleared depth, hidden with F1 and in third person ([screenshot](images/first-person-hand.png)). Gaps: arm sway that lags behind the view, maps in hand, enchantment glint, world lighting on the hand | 🟡 | visual | |
| Mob models: box models with texture layouts read from the player's jar for zombie, giant, zombie pigman, skeleton and wither skeleton, creeper (swell, flash), spider, cave spider, enderman, pig, cow, mooshroom, sheep (wool colour, sheared), chicken, villager (professions), witch, wolf (tame, angry, collar colour), slime and magma cube (size), iron golem, squid, bat, blaze, ghast, silverfish, endermite, ocelot, rabbit, guardian, snow golem, wither, ender dragon (body only), horse; baby size, vanilla 3-step lerp, head and body yaw, walk swing, hurt flash, death fall, lit by world light at the mob ([hostile](images/mobs-hostile.png), [small](images/mobs-small.png), [slimes](images/mobs-slimes.png), [farm](images/mobs-farm.png), [pets](images/mobs-pets.png), [misc](images/mobs-misc.png), [big](images/mobs-big.png)); creeper charge, enderman block and eyes, wolf shake, guardian spikes, wither armour, dragon jaw and wing tips, horse variants, markings and armour ([horses](images/mobs-horses.png), [layers](images/mobs-layers.png)); gaps: charge and wither armour do not scroll, no saddle or horse rearing, guardian beam, spider eyes | 🟡 | visual | |
| Objects: dropped items (spin, bob, stack of 1 to 5 copies by count, enchant glint), XP orbs (11 icons by value, colour pulse), falling blocks, primed TNT (swell and white flash by fuse), paintings (all 26 motives), item frames (item and rotation), boats and minecarts (hit wobble, rail tilt from the entity pitch, block by type or metadata), armor stands (pose, arms, base plate, small, glinting armour, held item), leash knots and leashes between mobs and holders, arrows, snowballs, eggs, ender pearls, eyes of ender, potions, XP bottles, fire charges, wither skulls, fishing bobbers with their line, burning overlay on all entities; all lit by world light ([items](images/objects-items.png), [hanging](images/objects-hanging.png), [vehicles](images/objects-vehicles.png), [stands](images/objects-stands.png), [fire](images/objects-fire.png), [projectiles](images/objects-projectiles.png), [glint](images/objects-glint.png)); gaps: inventory glint animation uses one scroll layer, hit wobble timing is client-side from metadata | ✅ | visual | |
| Entity metadata: all entries parsed into per-entity slots (flags, health, baby age, mob variants, item stacks, rotation, stand poses); burning flag drives the fire overlay, health drives the tame wolf tail; held items and players are lit by world light ([light](images/objects-light.png)) | ✅ | server | |
| Arm swing (animation packet, [screenshot](images/players-arm-swing.png)) and hurt red flash (entity status 2, animation 1, [screenshot](images/players-sneak-and-hurt.png)) on other players; checked on a local server with the `swing` bot scenario | ✅ | visual | |

## 5. Inventory and items

| Item | Status | Parity | Who |
| --- | --- | --- | --- |
| Slot and NBT decoding (window items, set slot, open window, window property, close window; enchantments kept, whole tag hashed and its bytes kept for resending, size and depth limits) | ✅ | server | |
| Hotbar selection (scroll, 1–9), held item change packet (sent before the tick's clicks, echoed after a server change) | ✅ | oracle | |
| Item rendering in GUI (block items 3D, flat items, durability bar, count; hotbar [screenshot](images/hotbar-items.png), inventory and container windows [screenshot](images/inventory-screen.png); gaps: enchantment glint, dyed leather, spawn egg and firework colours, chests, skulls and banners, pickup pop, animated compass and clock) | 🟡 | visual | |
| Player inventory screen (E): armor, 2x2 crafting, main inventory, hotbar, cursor stack, close; clicks; own player model in the preview, turned toward the mouse, with skin, layers and cape ([screenshot](images/inventory-screen.png), [player model](images/inventory-player-model.png)) | ✅ | oracle | |
| Containers: chest (single and double), ender chest, hopper, dispenser, dropper, furnace, crafting table, anvil, enchanting table, brewing stand: layout, slot rules, shift-click, clicks, rejected clicks, close ([screenshot](images/inventory-chest-tooltip.png); live check: `cargo run -p mako-client --example window_fixture`) | ✅ | oracle | |
| Click modes: pick up and place (left, right), shift-click, number keys, drop (Q, Ctrl+Q, outside), drag (left and right paint), double click, middle click; action counter, clicked item, client prediction, Confirm Transaction and the answer to a rejected click (94 scenarios, byte for byte) | ✅ | oracle | |
| Client-side crafting recipes and anvil result prediction (result slots are refreshed by the server only) | ⬜ | oracle | |
| Furnace flame and arrow, brewing arrow and bubbles, anvil cost text, enchanting level rows with the Enchant Item click (scenes `furnace-progress`, `brewing-progress`, `anvil-cost`, `enchant-levels`); gaps: enchanting book and glyph hints, anvil name field | 🟡 | visual | |
| Item tooltips (name from the language file, enchantment names with numerals, custom name, lore, colour codes, [screenshot](images/inventory-chest-tooltip.png)); gaps: potion and spawn egg names, banners | 🟡 | visual | |
| Creative inventory | ⬜ | server | |

## 6. HUD (in game)

| Item | Status | Parity | Who |
| --- | --- | --- | --- |
| Crosshair | ✅ | visual | |
| Hotbar with selected slot (1–9, scroll, held item packet) | ✅ | visual | |
| Hearts and hunger | ✅ | visual | |
| Survival HUD extras: armour bar above the hearts (points from the worn armour items), air bubbles with popping bubble while the eye is in water (player metadata 1), poison and wither hearts, hardcore hearts, absorption rows (metadata 17) with shrinking row height, low-health shake, regeneration lift, heart blink after damage (20 ticks) and healing (10 ticks), hunger-effect food icons and hunger shake at zero saturation; all timing on a 20 Hz tick ([screenshot](images/hud-vitals.png); `--scene hud-vitals`); gaps: max health fixed at 20 hearts, mount health, not compared with the real client side by side yet | 🟡 | visual | |
| XP bar and level | ✅ | visual | |
| Chat (vanilla font, colours, fade, input line) | ✅ | visual | |
| Chat: wrapping at 320 px, scroll (wheel 7 lines, shift 1, Page Up and Down), click events (open URL only after a confirmation screen, run and suggest command) and hover text ([screenshot](images/server-ui-chat.png)); gap: unicode font, show_item hover | 🟡 | visual | |
| Debug screen F3 (basic left/right text) | 🟡 | visual | |
| Titles and action bar (measured): title, subtitle, times, clear, reset, fade in, stay, fade out, 4x and 2x scale, action bar above the hotbar with fade ([screenshot](images/server-ui-hud.png)) | ✅ | visual | |
| Boss bar from a nearby wither or ender dragon (custom name, health, 100-frame linger after leaving view); gap: max health from the entity properties packet | 🟡 | visual | |
| Scoreboard sidebar (measured): objectives, scores, display slots, teams; sorted score descending then name, 15 lines, red scores, team prefix and suffix, team colour slots ([screenshot](images/server-ui-hud.png)) | ✅ | visual | |
| Tab list (measured): columns of 20 rows, 80 players, ping bars, default skin heads (code ready, off like vanilla on unencrypted connections; measured), spectators faded, team and name sort, list objective values and hearts ([screenshot](images/server-ui-tab-list.png)) | ✅ | visual | |
| Potion effect icons (inventory): effect list left of the player inventory (moved GUI when effects are active, names with levels, durations counting down, `**:**` for infinite) ([screenshot](images/inventory-effects.png)) | ✅ | visual | |
| Mako HUD mods (keystrokes, CPS, FPS, armor and potion status, coordinates, toggle sprint status) drawn on top of the vanilla HUD, off by default, hidden with F1 and F3; see [15-in-game-ui.md](15-in-game-ui.md#status-2026-11-12) | ✅ | visual | |
| Toggle sprint presses the vanilla sprint input; freelook turns only the camera ([16-server-mod-control.md](16-server-mod-control.md#tests)) | ✅ | oracle (every sprint scenario through toggle sprint, every scenario with freelook turning) | |
| F1 hide HUD and name tags, F2 screenshot (PNG in `screenshots/` of the install, UTC time in the name), F5 first person, third person back and front with wall clipping and the own player model ([screenshot](images/view-third-person-front.png)) | ✅ | | |

## 7. Screens and menus

| Item | Status | Parity | Who |
| --- | --- | --- | --- |
| Pause menu (Esc): Back to Game, Options..., Disconnect (Save and Quit to Title in singleplayer, with a disabled Open to LAN); Achievements (scrollable, draggable map of the 1.8.9 achievement graph, locked, available and unlocked states, data from the Statistics packet, toast "Achievement get!" on a new unlock, [map](images/pause-achievements.png), [toast](images/pause-achievement-toast.png)), Statistics (General, Blocks, Items, Mobs tabs, sortable columns, scrollable lists, Client Status request on open, [general](images/pause-statistics.png), [blocks](images/pause-statistics-blocks.png), [items](images/pause-statistics-items.png), [mobs](images/pause-statistics-mobs.png)), Open to LAN (Game Mode and Allow Cheats, [screen](images/pause-open-to-lan.png)); unit tested, NOT validated against a running official client | 🟡 | | |
| Title screen (Singleplayer, Multiplayer, Options..., Quit Game; Demo World in dev builds only) | ✅ | | |
| Singleplayer through the official 1.8.9 server: world list (name, folder, last played in UTC, mode), Create New World (name, seed, game mode, world type, structures, cheats), rename, delete with confirmation, EULA screen with the official link, server and Java downloaded from Mojang at runtime and hash checked, local server on 127.0.0.1 with a free port, stop with save, pause freezes the server process ([worlds](images/sp-worlds.png), [create](images/sp-create.png), [EULA](images/sp-eula.png)); Open to LAN publishes a separate listener on a free port for the life of the world and announces it on 224.0.2.60:4445 in the vanilla format (the official server stays on loopback; game mode and cheats applied through the server console; the host name cannot be taken by a guest; the end-to-end test in `crates/mako-local/tests/official_lan.rs` needs a 1.8.9 server jar and is ignored by default); gaps: Re-Create, per-world difficulty, the real end-to-end run is not verified yet | 🟡 | | |
| Title screen panorama background | ⬜ | visual | |
| Multiplayer server list: ping, MOTD colours, players, latency bars, version warning, add/edit/delete, refresh, double-click join, saved to `servers.json` | ✅ | server | |
| Server icons (favicon), drag to reorder, LAN discovery (the listing is not built; the announce side exists, see singleplayer) | ⬜ | visual | |
| Direct connect | ✅ | | |
| Connecting / disconnected / kicked screens (back to the server list instead of closing) | ✅ | | |
| Death screen: opens when health reaches 0 and no other screen is open (also after closing chat, pause or a container), red gradient, "You died!" at 2x, score from player metadata 18 in yellow, Respawn and Title screen buttons enabled after 1 s, Esc ignored; Respawn sends Client Status 0 and the screen stays until the server's Respawn packet; Title screen asks "Are you sure you want to quit?" (Esc there reopens the death screen); hardcore shows "Game over!" and Leave server ([screenshot](images/death-screen.png); `--scene death`, `death-hardcore`, `death-quit`); gap: not compared with the real client side by side yet | ✅ | server | |
| Options screen (title and pause menu): FOV slider (30 to 110, Normal at 70, Quake Pro at 110), Music & Sounds, Video Settings, Controls, Skin Customization, Language, Chat Settings, Done; Resource Packs opens the pack selection screen; Super Secret Settings, Broadcast and Snooper shown disabled; Difficulty shown disabled in game with the value from Join Game. Done goes back one screen, Esc closes all and resumes | 🟡 | visual | |
| Options: Video Settings as a scrolling list in the vanilla order. Wired: render distance 2 to 32 like the real 64-bit client (chunks drawn around the camera and the view distance in Client Settings), Max Framerate 10 to 260 (frame limiter, Unlimited at 260), Use VSync (present mode at runtime), GUI Scale Auto/Small/Normal/Large, Fullscreen (borderless), Brightness (the lightmap gamma, Moody to Bright), Graphics Fancy/Fast (leaf and tile detail, clouds and shadows downgrade), Smooth Lighting Off/Minimum/Maximum (remesh), View Bobbing (camera and hand bob), Clouds Off/Fast/Fancy, Mipmap Levels 0 to 4 (atlas sampler rebuild), Alternate Blocks (rotated grass/dirt/sand/red sand top faces), Entity Shadows (only with Graphics Fancy), Reduced Debug Info (hides the F3 coordinates, combined with the server Join Game flag). Particles All/Decreased/Minimal. Shown disabled: 3D Anaglyph, Use VBOs. Comparison scenes `--scene video-fancy` ([screenshot](images/video-fancy.png)) and `video-fast` ([screenshot](images/video-fast.png)) | 🟡 | visual | |
| Options: Skin Customization: Cape, Jacket, Left/Right Sleeve, Left/Right Pants Leg, Hat toggles; the own player model in third person and the inventory preview use the selected parts, and the skin parts byte is sent in Client Settings on join and on change (`--scene options-skin`, [screenshot](images/options-skin.png); checked against the vanilla 1.8.9 server: hat and cape off sent `0x3e` with locale `cs_CZ`, chat mode 1 and colors off, no kick) | 🟡 | visual | |
| Options: Chat Settings: Chat Shown/Commands Only/Hidden, Colors, Web Links, Prompt on Links, Opacity, Scale, Width, Focused/Unfocused Height; applied live to the chat view, hidden chat refuses typed messages with the translated red `chat.cannotSend` line, Prompt on Links off opens links without the confirmation screen; chat mode and colors are sent in Client Settings (`--scene options-chat`, [screenshot](images/options-chat.png)) | 🟡 | visual | |
| Options: Language: lists the languages from the player's 1.8.9 asset index, selecting one reloads the translations live (chat, tooltips, screens that use the language file) and sends the locale in Client Settings; the options menu labels themselves stay English (menus are not translated yet); Force Unicode Font is stored only (the bitmap font has no unicode path) (`--scene options-language`, [screenshot](images/options-language.png)) | 🟡 | visual | |
| Options: Controls: Invert Mouse, Sensitivity (vanilla mapping, *yawn* to HYPERSPEED!!!, 100% default), Touchscreen shown disabled; key bind list sorted like vanilla (category, then name), click a bind and press a key or mouse button, Esc unbinds, conflicts in red, Reset per bind and Reset Keys; Right Shift cannot be bound (reserved for the Mako menu). Wired: movement, sprint, sneak, jump, attack, use, inventory, drop and hotbar keys in containers, chat, command, player list, perspective, screenshot, fullscreen, hotbar. Stored only: pick block, drop outside containers, cinematic camera, stream keys, spectator outlines | 🟡 | visual | |
| Options: sound volumes per category (Music & Sound Options screen, opened from Options; the shared slider now has the vanilla 8 px knob and text colours) | ✅ | | |
| Resource Packs screen from title or pause Options. Discover ZIP and folder packs, show descriptions and icons, move packs between scrollable lists, reorder above Default, open the packs folder and save with Done ([screenshot](images/resource-packs.png)). | 🟡 | dev scene, unit tests | |
| Packs override terrain and GUI textures, item models, supported entity and sky textures, sound files and definitions, and en_US.lang. Sound events append or replace and translation keys merge across layers. Gaps: current renderer and English locale coverage, animated terrain frames and custom namespaces. | 🟡 | unit tests | |
| Settings saved to disk: `settings.json` (sound volumes) and `options.txt` (video, skin parts, chat, language, controls, key binds; vanilla-style keys, unknown lines kept, broken values fall back to defaults); see [03-architecture.md](03-architecture.md#options-and-key-binds) | ✅ | unit tests | |

## 8. Sound

| Item | Status | Parity | Who |
| --- | --- | --- | --- |
| Sound engine (`mako-audio`: cpal, lewton, own mixer with 32 voices, pitch 0.5 to 2.0, nine volume categories, silent without a device) | ✅ | unit tests | |
| Sounds from the player's asset index (`indexes/1.8.json`, `sounds.json` events, variants, weights, volume and pitch per variant, decoded once and cached) | ✅ | unit tests + real install | |
| Own player: steps by block sound type and distance walked (silent while sneaking on the ground, snow layer override, ladders, fences), landing after a fall over 3 blocks (hurt sound and soft step), swim and splash, dig hit every 4 ticks, break, eating and drinking every 4 ticks near the end, player hurt and death, explosion, UI click | 🟡 | oracle (26 scenarios `4xx_sound_*`, client-played sounds only, all match) | |
| Block place sound: the real client plays none itself (oracle), the server's Sound Effect packet carries it; only the offline demo plays it locally | ✅ | oracle + server | |
| Positional audio (linear falloff to zero at 16 blocks, longer for volume above 1, equal power pan from camera yaw) and server Sound Effect packet (name, position times 8, volume, pitch over 63) | ✅ | server | |
| World Effect packet: block break (2001); click and fail click (1000, 1001), bow (1002), door (1003), fizz (1004), music discs (1005, streamed from the jukebox position with a 64 block range, stopped by data 0), ghast, zombie door, wither, bat, infection, dragon death and anvil sounds (1007 to 1022), splash potion (2002); volumes and pitch rolls from the 1.8 client source behaviour described in public docs. Block Action sounds: note block (instrument and pitch), piston out and in; chest and ender chest open at the first lid tick and close when the lid angle passes 0.5, one sound per double chest. A repeat of a chest, note or piston sound within 150 ms and 1.6 blocks is dropped, so a server Sound Effect packet and the local sound never double up. Thunder (10000 volume plus the explosion) on each lightning spawn, the rain loop (vanilla sample count, counter, quiet variant under a roof, rain biomes only) and the portal hum (1000 samples per tick, 1 in 100) run on the client. Mob hurt and ambient sounds, and the cave ambient sound (server side in 1.8), come from the Named Sound Effect packet. Gaps: tool break and bow draw timing (the oracle shows the client plays none; the server sends them); the real client was not run to confirm the local block event sounds | 🟡 | server | |
| Music: streamed from the asset index with vanilla waiting times; menu, survival and creative tracks; nether and end tracks by dimension, the end boss track while a boss bar shows, the credits track after Change Game State 4 (no credits screen yet), jukebox records through World Effect 1005 | ✅ | unit tests | |

## 9. Network and protocol

| Item | Status | Parity | Who |
| --- | --- | --- | --- |
| Offline login, compression, keep-alive | ✅ | server | |
| Online mode: Microsoft login, encryption, session join | ⬜ | | |
| All remaining play packets (≈70 left in 1.8.9) | 🟡 | server | |
| Server Resource Pack Send (0x48) and Resource Pack Status (0x19). Prompt for consent, echo the request hash, and report acceptance, decline, success or failure. Accepted HTTP(S) packs download in the background with a 50 MiB limit and SHA-1 verification for full hex digests. Clear the server layer on disconnect ([screenshot](images/server-resource-pack.png)). Gaps: server preference persistence and local-world level:// URLs. | 🟡 | Java packet bodies, loopback protocol and HTTP tests, dev scene | |
| Plugin channels (`MC|Brand`, BungeeCord) | 🟡 | server | |
| Mako server control channel `mako:control` (silent until the server registers or uses it; [16-server-mod-control.md](16-server-mod-control.md)) | ✅ | unit tests | |
| Respawn, dimension change (nether, end) | 🟡 | server | |

## 10. Client basics

| Item | Status | Parity | Who |
| --- | --- | --- | --- |
| Fullscreen (borderless, Video Settings and F11), window resize, GUI scale setting; gap: vanilla uses exclusive fullscreen | 🟡 | | |
| Mouse: raw input, sensitivity setting and invert mouse with the vanilla formula; gap: cinematic camera | 🟡 | oracle | |
| FPS limit (Max Framerate) and VSync from the options; gap: vanilla caps menus without a world to 30 FPS | 🟡 | | |
| Screenshots (F2 in game saves a PNG; offscreen `--screenshot` of the demo scene) | ✅ | | |
| Crash handler and log file | ⬜ | | |
| Release build profile benchmarked against vanilla and Lunar | 🟡 | bench (vanilla 1.8.9 done, Lunar not yet) | |

## How to work on an item

1. Branch `feature/<item>`.
2. Behaviour change → add an oracle scenario or server test first, then code until it matches.
3. Visual item → side-by-side screenshot with vanilla in the PR.
4. `cargo fmt --all`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, then PR.

## Checking server UIs by hand

`python3 tools/ui-fixture-server.py 25577` (add `--plain` for players only, `--measure` for the 22-score scoreboard with ties and timed events `--title-at S`, `--bar-at S`, `--boss-away-at S`) is an offline server that sends a scoreboard, teams, tab header and footer, a title, an action bar, a wither boss bar and chat events. Join it with `mako-client --connect 127.0.0.1:25577`. For screenshots without touching the desktop: `--capture out.png [--capture-after FRAMES] [--capture-tab] [--capture-chat] [--capture-view back|front]` saves one frame and exits.

The real 1.8.9 client (`tools/oracle-189`) joins the same server: `tools/oracle-ui-shots.sh OUT_DIR <server args> -- -PshotDir=OUT_DIR -PshotStart=MS [-PshotTab=true]` saves screenshots, and `-PprobeOut=FILE -PprobeX0 -PprobeX1 -PprobeY` logs one pixel row per frame with a timestamp. It needs `useNativeTransport:false` in `tools/oracle-189/run/options.txt` because the netty epoll transport fails on Java 25. Our screenshot of the same scene was compared with the real one at 1280x720 (GUI scale 3).

### Measured against the real client (2026-11-11)

| Item | Result |
| --- | --- |
| Sidebar order and limit | Score descending, then name ascending ignoring case. The 15 line limit skips by the count *before* hidden `#` names are removed, so 22 scores with one `#` name show 14 lines (fixed: we kept 15). Rectangle edges, text and score columns match to the pixel. |
| Tab list | Order (spectators last, team name, name), 2 columns of 17, header and footer, ping bars, list objective values and text positions match to the pixel. Header and footer backgrounds span the full list width (fixed). No heads on an unencrypted connection (fixed: heads are now off; our client has no online mode yet). Gap: spectator names are italic. |
| Title | Fade in 10 ticks, stay 70, fade out 20, linear alpha, gone after about 5.05 s (measured from a probe row). Scale 4 and 2 and centring match to the pixel after using integer centres (fixed). |
| Action bar | No shadow, 3 s, linear fade over the last second, position matches to the pixel. |
| Boss bar | Position, fill and name match to the pixel. It disappears 103 frames (1.7 s at 60 fps) after the wither is destroyed, so the linger is counted in frames. |
| Chat | Bottom of the chat is 28 px above the screen bottom (we had 48, fixed), text starts 2 px from the left (we had 4, fixed), wrapped lines are indented by one space and wrap earlier because of it (fixed). Wrapping, line positions and rectangles match to the pixel. |
| Font | A space advances 4 px, not 5 (fixed; this also changed chat and name tag widths). |

Side by side: tab list ([vanilla](images/vanilla-tab-list.png), [ours](images/ours-tab-list.png)), title, subtitle, action bar and sidebar ([vanilla](images/vanilla-title-action-bar.png), [ours](images/ours-title-action-bar.png)), chat ([vanilla](images/vanilla-chat.png), [ours](images/ours-chat.png)). Our tab list screenshot was taken before the header and footer width fix was re-shot; sky and lighting differ because we have no sky or lighting yet.

Still unverified against the real client: scroll step sizes (7 lines per wheel notch, 1 with shift, Page Up and Down), hover tooltip look, click handling, F1 and F5 behaviour, the below-name line (compared by eye only), the boss bar choice when several withers are in view, team colour sidebar slots, hearts in the list objective, bold and italic styles (we draw them plain), the heart glyph in the below-name line (needs the unicode font).

### Options screens measured against the real client (2026-11-12)

The real 1.8.9 client joined `mako-bench serve` and opened each screen through `tools/oracle-189` (`-PshotScreen=options|video|controls`; `-PshotScroll=N` scrolls the list by N pixels after each shot). Ours: `mako-client --screenshot out.png --scene options|options-title|options-sound|options-video|options-controls [--cursor X,Y]`. Both at 1280x720, GUI scale 3.

| Item | Result |
| --- | --- |
| Options | Every button position, size and label and the FOV slider knob match to the pixel. Differences on purpose: unsupported buttons are greyed out (vanilla: enabled), Difficulty shows the server value. |
| Video Settings | Order, row height 25, list top and bottom, bands, shadows and scrollbar match. The real 64-bit client allows render distance 2 to 32, not 2 to 16 (fixed). Mipmap Levels is a slider (fixed). Unsupported options are greyed out. |
| Controls | Option buttons, list rows, label column, category headers, Reset buttons, scrollbar and bottom buttons match, and so does the whole list order. Drop Item belongs to Gameplay, not Inventory (fixed). Push To Talk and Show Stream Commercials default to NONE, Start/Stop Stream to F6, Pause/Unpause to F7 (fixed). |
| Buttons | Vanilla centres text on `x + width / 2` in whole pixels and draws an odd-width button as two halves of `width / 2`, so a 75 px button is 74 px wide (fixed for all buttons). |

Side by side: Options ([vanilla](images/vanilla-options.png), [ours](images/ours-options.png)), Video Settings ([vanilla](images/vanilla-video-settings.png), [ours](images/ours-video-settings.png)), Controls ([vanilla](images/vanilla-controls.png), [ours](images/ours-controls.png)). The world behind the Options screen differs (another scene, no lighting in ours).

Still unverified: the title-screen version of the screens (the oracle shots need a world), the Music & Sound Options screen, key bind capture timing.

Resource pack dev scenes at 1280×720 (pictures: [packs](images/resource-packs.png), [prompt](images/server-resource-pack.png)):

    cargo run -p mako-client --features mako-client/dev -- --scene resource-packs --cursor 20,52 --screenshot resource-packs.png
    cargo run -p mako-client --features mako-client/dev -- --scene server-resource-pack --screenshot server-resource-pack.png

The resource pack wire test runs with the 1.8.9 installation path in MAKO_MINECRAFT_DIR. It invokes the installed Java packet serializers and compares packet bodies against the Rust encoders.

    cargo test -p mako-difftest --test resource_packs_189 -- --ignored

Run the interaction scene with `cargo run -p mako-client --features mako-client/dev -- --scene interaction-189 --screenshot interaction-189.png`. It exercises placement through the click handler, targets an open trapdoor, and shows both hit particle effects.
