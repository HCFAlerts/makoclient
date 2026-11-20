# Minecraft 1.21.11 plan

Status: 2026-11-13. Slice 1 (connection up to the configuration state) is written. Nothing renders yet.

Tracker: GitHub issue 21 (what is missing for 1.21.11) and issue 22 (rules for every version). This file is the technical plan behind them.

## Rules that stay the same

Everything in `AGENTS.md` applies. For this version in particular:

- Packet ids and field layouts come from public protocol documentation only (the Minecraft Wiki protocol pages and the PrismarineJS `minecraft-data` tables, MIT). Never from decompiled code.
- No Mojang code or assets in the repo. 1.21.11 assets are read at runtime from the player's own install or a launcher download.
- No code from ViaVersion, ViaFabricPlus, ViaProxy or other GPL projects. Azalea (MIT) may be used as a reference. Code taken from it needs a notice in `THIRD_PARTY_NOTICES.md`.
- Behaviour that a server can see (movement, combat, packet order) needs a `mako-difftest` test against real Java before merge.

## Facts checked

| Item | Value | Source |
| --- | --- | --- |
| Protocol number of 1.21.11 | 774 (1.21.9 and 1.21.10 are 773) | Minecraft Wiki protocol version numbers, `minecraft-data` `pc/1.21.11/version.json` |
| Next versions | 26.1 = 775, 26.2 = 776, 26.3 = 777 | same |
| Packet id tables | `minecraft-data` `pc/1.21.11/protocol.json`. The Minecraft Wiki packet page documents 26.3 (777) and has extra packets (for example Post Effects) that shift configuration ids, so it must not be used for 774 ids. | both |

## What 1.21.11 needs next to 1.8.9

### Connection

| Topic | 1.8.9 (47) | 1.21.11 (774) |
| --- | --- | --- |
| States | handshake, status, login, play | handshake, status, login, **configuration**, play |
| Handshake | next state 1 or 2 | same layout; next state 3 (transfer) also exists |
| Status | request, response, ping, pong | same packets and ids |
| Login Start | name | name + player UUID (binary) |
| Encryption Request | server id, key, token | plus a "should authenticate" flag |
| Login Success | UUID as string, name | UUID as 16 bytes, name, properties array (name, value, optional signature) |
| After Login Success | play starts | client sends **Login Acknowledged**, then both sides switch to configuration |
| Login extras | none | Login Plugin Request/Response, Cookie Request/Response |
| Compression and encryption | zlib above the threshold, AES/CFB8 | no change found in the public docs; packet length stays a VarInt of at most 3 bytes (2,097,151) |
| Disconnect text | JSON string | login: JSON string. Configuration and play: NBT text component |

### Configuration state

Clientbound ids (774): 0x00 cookie request, 0x01 plugin message, 0x02 disconnect, 0x03 finish configuration, 0x04 keep alive, 0x05 ping, 0x06 reset chat, 0x07 registry data, 0x08 remove resource pack, 0x09 add resource pack, 0x0A store cookie, 0x0B transfer, 0x0C feature flags, 0x0D update tags, 0x0E known packs, 0x0F custom report details, 0x10 server links, 0x11 clear dialog, 0x12 show dialog, 0x13 code of conduct.

Serverbound ids (774): 0x00 client information, 0x01 cookie response, 0x02 plugin message, 0x03 acknowledge finish configuration, 0x04 keep alive, 0x05 pong, 0x06 resource pack response, 0x07 known packs, 0x08 custom click action, 0x09 accept code of conduct.

The client sends its brand (`minecraft:brand`), its client information and its known packs, answers keep alive and ping, and acknowledges Finish Configuration. Then the play state starts.

### Registries and data-component sync

- Registry Data carries one registry per packet (dimension types, biomes, damage types, painting variants, wolf variants and so on) as network NBT (nameless root compound). Entries may have no data when the client says it knows the pack.
- Known Packs: the client tells the server which data packs it already has. Slice 1 sends an empty list, so the server sends all data. Later we can send `minecraft:core` and read the data from the player's install to save bandwidth at join.
- Update Tags sends tag sets per registry (ids as VarInts into the registry order, so registries must be kept in order).
- Item stacks use data components instead of NBT (count, item id, components added and removed). This replaces `mako-protocol::slot` and the item parts of `mako-world::inventory` for this version.

### World and chunks

- Block states are flattened ids, not `id << 4 | meta`. The state list comes from the player's own 1.21.11 install (block state report) at runtime. We never commit it.
- Chunks are 16 x 16 columns with a variable number of sections. The height comes from the dimension type (overworld y -64 to 319, 24 sections). 1.8.9 code assumes 16 sections and y 0 to 255.
- Each section is two paletted containers: blocks (4096 cells) and biomes (64 cells, 4 x 4 x 4). Palette kinds: single value, indirect, direct. Bits per entry and long packing differ from 1.8.9. Entries do not span longs since 1.16.
- Chunk Data also carries heightmaps (NBT), block entities and the light arrays (the separate light packet is gone). Chunks arrive in batches (Chunk Batch Start/Finished), and the client answers with its wanted chunks per tick.
- Block hitboxes and models: JSON block models and block states from the player's install, instead of the hand-written 1.8.9 tables.

### Play state

All play ids and most layouts differ. Big ones: Login (Join Game) with a long list of fields, game profile and chat signing (secure chat, chat session, signed messages, system and player chat packets, command packets), entity metadata with serializer ids, entity spawn packet, entity position sync, attributes, effects, player info (bit set actions), set cursor item and container click with hashed components, bundle delimiter, chunk batch, ticking state, and the offhand and attack cooldown.

### Physics and combat

- Movement: input-based since 1.21.2 (player input packet), new step height and sprint rules, swimming and crawling pose, elytra, riptide, bubble columns, honey and powder snow, sneaking height 1.5, 0.6 x 1.8 box, and attribute-driven speed.
- Combat: 1.9 attack cooldown, sweep, critical hit rules, shields, off hand and swap, mace, spears, end crystals.
- All of it must match vanilla bit for bit (Java float order, no FMA). A 1.21.11 oracle (a dev-only tool that records the real game, as for 1.8.9) is needed first.

### Assets and launcher

- The launcher lists 1.21.11 with `available: false` and protocol 774. `--game-version` is passed to the game but the game ignores it today.
- The launcher must download the 1.21.11 client jar and its asset index for the player's own account, the same way as for 1.8.9, and the game reads textures, sounds, language files and the block and item model data from it.
- Entity models: 1.21.11 has entity models as code too. We build them from the public layouts.

## How versions are separated in the code

Decision (2026-11-13, see `decisions.md`):

1. **Shared core, thin version modules.** Pure transport stays shared: `codec` (VarInt, strings, UUID), `frame` (compression), `crypto` (AES/CFB8, session hash), `status` parsing. Each version has its own module for packet types: today the 1.8.9 types sit at the crate top level (`packet`, `play`), and 1.21.11 lives in `mako_protocol::v774`. The 1.8.9 files move into `v47` later, when it is cheap, not now.
2. **`ProtocolVersion`** (`version.rs`) maps a game version id (`1.8.9`, `1.21.11`) to its protocol number. The launcher's `--game-version` and the server list ping use it.
3. **Events are the border.** A version module turns its packets into the same kind of events the game core consumes (`ServerEvent` today). The game core does not know the version.
4. **`mako-world` and `mako-physics` need a decision before slice 3.** `BlockState(u16)` with `id << 4 | meta`, `WORLD_HEIGHT = 256` and 16 sections are 1.8.9 facts. See "Open decision" below.

## Slices

1. **Connection (done):** `ProtocolVersion`, server list ping with a version, `v774` handshake, login (with encryption and compression), login acknowledged, configuration state up to Finish Configuration, registries and tags stored. Tests against a fake server; passed against the real 1.21.11 server on 2026-11-20 (`examples/configure.rs`).
2. **Play entry (done):** `v774::play` and `PlaySession`: Login (Join Game), Synchronize Player Position with Confirm Teleport, keep alive, ping/pong, disconnect, system chat as plain text, the chunk batch handshake (Chunk Batch Received with a fixed 10 chunks per tick) and Player Loaded after the first batch that follows the first position. Start Configuration is acknowledged and the configuration state runs again (registries and tags are replaced). Other play packets are skipped by id. `examples/play.rs` stayed connected to the real 1.21.11 server for 40 s (two keep alives answered, 117 chunks) on 2026-11-20. Player chat (signed) is not decoded yet.
3. **World model:** paletted chunk reading, dimension height, block state ids from the player's install. Protocol part done (2026-11-20): `v774::chunk` reads Chunk Data (heightmaps, sections with single, indirect and direct palettes, block entities, light masks and arrays) and Unload Chunk with size limits; the section count comes from the `dimension_type` registry height (`ConfiguredSession::dimension_sections`). Since 1.21.5 a paletted container no longer sends its data length; it follows from the bits per entry. On the real 1.21.11 server the spawn chunk of a flat world read as 24 sections with bedrock, dirt, dirt, grass. Still open: the version-neutral world model (decision below) and block state names from the install.
4. **Rendering of 1.21.11 terrain:** block models and textures from the install, lighting from the chunk packet.
5. **Entities, items and inventory:** metadata, data components, container click.
6. **Movement, then combat:** oracle, difftests, then the rules.
7. **Launcher:** download the 1.21.11 jar, set the entry to available, game reads `--game-version`.
8. **Secure chat and online servers** (signing keys come from the Minecraft API).

## Open decision (needed before slice 3)

How `mako-world` handles two block state models.

- **A. Version-neutral world (recommended).** `BlockState` becomes an opaque `u32` state id. Each version has a state table (properties, light, opacity, collision, model) loaded for its version. `WORLD_HEIGHT` and the section count become per-dimension values. Costs one refactor of `mako-world`, `mako-physics` and the mesher, with the 1.8.9 difftests as the safety net, and keeps one renderer and one physics driver.
- **B. A second world crate for 1.21.11.** No change to 1.8.9 code. Costs a second mesher and a second physics driver, and every shared feature (HUD, mods, entities) has to read two world types.

Recommendation: A. The refactor is mechanical and the existing difftests catch regressions; option B doubles the work for every later feature.

## Not verified yet

- Packet order at the start of the configuration state (brand, client information, known packs) is written from public descriptions. It must be compared with a real client capture, ideally in the oracle, before it counts as vanilla.
- Everything in this plan about play packets is from general knowledge and must be checked against the public tables when each slice starts.
