# Minecraft 26.1, 26.2 and 26.3 plan

Proposal for 26.x support on top of [1.21.11](17-minecraft-1-21-11.md). The same clean-room, runtime asset and vanilla verification rules apply.

| Release | Protocol | Release date | Minimum Java for vanilla | Data version | Sources |
| --- | --- | --- | --- | --- | --- |
| 1.21.11 | 774 | 2025-12-09 | Java SE 21 | 4671 | [Minecraft Wiki][release-774], [version.json][version-774] |
| 26.1 | 775 | 2026-03-24 | Java SE 25 | 4786 | [Minecraft Wiki][release-775], [version.json][version-775] |
| 26.2 | 776 | 2026-06-16 | Java SE 25 | 4903 | [Minecraft Wiki][release-776], [version.json][version-776] |
| 26.3 | 777 | 2026-09-15 | Java SE 25 | 5023 | [Minecraft Wiki][release-777], [version.json][version-777] |

The packet comparison reads the ID maps, ordered fields and referenced types from pinned MIT-licensed `minecraft-data` schemas. The 26.2 and 26.3 paths returned 404 on `master`, so the comparison uses the schemas from open upstream PRs [#1344][pr-776] and [#1348][pr-777]. The 776 and 777 ID tables were checked against the Wiki. The 26.1-era Wiki revision still has older IDs, so a full independent 775 ID check is not verified. [774 schema][schema-774], [775 schema][schema-775], [776 schema][schema-776], [777 schema][schema-777], [26.1-era Wiki][packets-775], [776 Wiki][packets-776], [777 Wiki][packets-777]

## Packet IDs versus 774

Each row shows an ID change, an addition or a removal. A dash means the packet is absent in that protocol. Names follow `minecraft-data`. `spectator_action` includes its 775 schema name `spectate_entity`. All four protocols use configuration serverbound IDs `0x00`–`0x09` with the same meanings. The handshaking, status and login ID maps match across the four versions.

### Configuration clientbound

| Packet | 774 | 775 | 776 | 777 |
| --- | --- | --- | --- | --- |
| `post_effects` | — | — | — | `0x0A` |
| `store_cookie` | `0x0A` | `0x0A` | `0x0A` | `0x0B` |
| `transfer` | `0x0B` | `0x0B` | `0x0B` | `0x0C` |
| `feature_flags` | `0x0C` | `0x0C` | `0x0C` | `0x0D` |
| `tags` | `0x0D` | `0x0D` | `0x0D` | `0x0E` |
| `select_known_packs` | `0x0E` | `0x0E` | `0x0E` | `0x0F` |
| `custom_report_details` | `0x0F` | `0x0F` | `0x0F` | `0x10` |
| `server_links` | `0x10` | `0x10` | `0x10` | `0x11` |
| `clear_dialog` | `0x11` | `0x11` | `0x11` | `0x12` |
| `show_dialog` | `0x12` | `0x12` | `0x12` | `0x13` |
| `code_of_conduct` | `0x13` | `0x13` | `0x13` | `0x14` |

### Play clientbound

| Packet | 774 | 775 | 776 | 777 |
| --- | --- | --- | --- | --- |
| `add_transient_block` | — | — | — | `0x25` |
| `unload_chunk` | `0x25` | `0x25` | `0x25` | `0x26` |
| `game_state_change` | `0x26` | `0x26` | `0x26` | `0x27` |
| `game_rule_values` | — | `0x27` | `0x27` | `0x28` |
| `game_test_highlight_pos` | `0x27` | `0x28` | `0x28` | `0x29` |
| `open_horse_window` | `0x28` | `0x29` | `0x29` | `0x2A` |
| `hurt_animation` | `0x29` | `0x2A` | `0x2A` | `0x2B` |
| `initialize_world_border` | `0x2A` | `0x2B` | `0x2B` | `0x2C` |
| `keep_alive` | `0x2B` | `0x2C` | `0x2C` | `0x2D` |
| `map_chunk` | `0x2C` | `0x2D` | `0x2D` | `0x2E` |
| `world_event` | `0x2D` | `0x2E` | `0x2E` | `0x2F` |
| `world_particles` | `0x2E` | `0x2F` | `0x2F` | `0x30` |
| `update_light` | `0x2F` | `0x30` | `0x30` | `0x31` |
| `login` | `0x30` | `0x31` | `0x31` | `0x32` |
| `low_disk_space_warning` | — | `0x32` | `0x32` | `0x33` |
| `map` | `0x31` | `0x33` | `0x33` | `0x34` |
| `trade_list` | `0x32` | `0x34` | `0x34` | `0x35` |
| `rel_entity_move` | `0x33` | `0x35` | `0x35` | `0x36` |
| `entity_move_look` | `0x34` | `0x36` | `0x36` | `0x37` |
| `move_minecart` | `0x35` | `0x37` | `0x37` | `0x38` |
| `entity_look` | `0x36` | `0x38` | `0x38` | `0x39` |
| `vehicle_move` | `0x37` | `0x39` | `0x39` | `0x3A` |
| `open_book` | `0x38` | `0x3A` | `0x3A` | `0x3B` |
| `open_window` | `0x39` | `0x3B` | `0x3B` | `0x3C` |
| `open_sign_entity` | `0x3A` | `0x3C` | `0x3C` | `0x3D` |
| `ping` | `0x3B` | `0x3D` | `0x3D` | `0x3E` |
| `ping_response` | `0x3C` | `0x3E` | `0x3E` | `0x3F` |
| `craft_recipe_response` | `0x3D` | `0x3F` | `0x3F` | `0x40` |
| `abilities` | `0x3E` | `0x40` | `0x40` | `0x41` |
| `player_chat` | `0x3F` | `0x41` | `0x41` | `0x42` |
| `end_combat_event` | `0x40` | `0x42` | `0x42` | `0x43` |
| `enter_combat_event` | `0x41` | `0x43` | `0x43` | `0x44` |
| `death_combat_event` | `0x42` | `0x44` | `0x44` | `0x45` |
| `player_remove` | `0x43` | `0x45` | `0x45` | `0x46` |
| `player_info` | `0x44` | `0x46` | `0x46` | `0x47` |
| `face_player` | `0x45` | `0x47` | `0x47` | `0x48` |
| `position` | `0x46` | `0x48` | `0x48` | `0x49` |
| `player_rotation` | `0x47` | `0x49` | `0x49` | `0x4A` |
| `recipe_book_add` | `0x48` | `0x4A` | `0x4A` | `0x4B` |
| `recipe_book_remove` | `0x49` | `0x4B` | `0x4B` | `0x4C` |
| `recipe_book_settings` | `0x4A` | `0x4C` | `0x4C` | `0x4D` |
| `entity_destroy` | `0x4B` | `0x4D` | `0x4D` | `0x4E` |
| `remove_entity_effect` | `0x4C` | `0x4E` | `0x4E` | `0x4F` |
| `reset_score` | `0x4D` | `0x4F` | `0x4F` | `0x50` |
| `remove_resource_pack` | `0x4E` | `0x50` | `0x50` | `0x51` |
| `add_resource_pack` | `0x4F` | `0x51` | `0x51` | `0x52` |
| `post_effects` | — | — | — | `0x53` |
| `respawn` | `0x50` | `0x52` | `0x52` | `0x54` |
| `entity_head_rotation` | `0x51` | `0x53` | `0x53` | `0x55` |
| `multi_block_change` | `0x52` | `0x54` | `0x54` | `0x56` |
| `select_advancement_tab` | `0x53` | `0x55` | `0x55` | `0x57` |
| `server_data` | `0x54` | `0x56` | `0x56` | `0x58` |
| `action_bar` | `0x55` | `0x57` | `0x57` | `0x59` |
| `world_border_center` | `0x56` | `0x58` | `0x58` | `0x5A` |
| `world_border_lerp_size` | `0x57` | `0x59` | `0x59` | `0x5B` |
| `world_border_size` | `0x58` | `0x5A` | `0x5A` | `0x5C` |
| `world_border_warning_delay` | `0x59` | `0x5B` | `0x5B` | `0x5D` |
| `world_border_warning_reach` | `0x5A` | `0x5C` | `0x5C` | `0x5E` |
| `camera` | `0x5B` | `0x5D` | `0x5D` | `0x5F` |
| `update_view_position` | `0x5C` | `0x5E` | `0x5E` | `0x60` |
| `update_view_distance` | `0x5D` | `0x5F` | `0x5F` | `0x61` |
| `set_cursor_item` | `0x5E` | `0x60` | `0x60` | `0x62` |
| `spawn_position` | `0x5F` | `0x61` | `0x61` | `0x63` |
| `scoreboard_display_objective` | `0x60` | `0x62` | `0x62` | `0x64` |
| `entity_metadata` | `0x61` | `0x63` | `0x63` | `0x65` |
| `attach_entity` | `0x62` | `0x64` | `0x64` | `0x66` |
| `entity_velocity` | `0x63` | `0x65` | `0x65` | `0x67` |
| `entity_equipment` | `0x64` | `0x66` | `0x66` | `0x68` |
| `experience` | `0x65` | `0x67` | `0x67` | `0x69` |
| `update_health` | `0x66` | `0x68` | `0x68` | `0x6A` |
| `held_item_slot` | `0x67` | `0x69` | `0x69` | `0x6B` |
| `scoreboard_objective` | `0x68` | `0x6A` | `0x6A` | `0x6C` |
| `set_passengers` | `0x69` | `0x6B` | `0x6B` | `0x6D` |
| `set_player_inventory` | `0x6A` | `0x6C` | `0x6C` | `0x6E` |
| `teams` | `0x6B` | `0x6D` | `0x6D` | `0x6F` |
| `scoreboard_score` | `0x6C` | `0x6E` | `0x6E` | `0x70` |
| `simulation_distance` | `0x6D` | `0x6F` | `0x6F` | `0x71` |
| `set_title_subtitle` | `0x6E` | `0x70` | `0x70` | `0x72` |
| `update_time` | `0x6F` | `0x71` | `0x71` | `0x73` |
| `set_title_text` | `0x70` | `0x72` | `0x72` | `0x74` |
| `set_title_time` | `0x71` | `0x73` | `0x73` | `0x75` |
| `entity_sound_effect` | `0x72` | `0x74` | `0x74` | `0x76` |
| `sound_effect` | `0x73` | `0x75` | `0x75` | `0x77` |
| `start_configuration` | `0x74` | `0x76` | `0x76` | `0x78` |
| `stop_sound` | `0x75` | `0x77` | `0x77` | `0x79` |
| `store_cookie` | `0x76` | `0x78` | `0x78` | `0x7A` |
| `swing_animation` | — | — | — | `0x7B` |
| `system_chat` | `0x77` | `0x79` | `0x79` | `0x7C` |
| `playerlist_header` | `0x78` | `0x7A` | `0x7A` | `0x7D` |
| `nbt_query_response` | `0x79` | `0x7B` | `0x7B` | `0x7E` |
| `collect` | `0x7A` | `0x7C` | `0x7C` | `0x7F` |
| `entity_teleport` | `0x7B` | `0x7D` | `0x7D` | `0x80` |
| `test_instance_block_status` | `0x7C` | `0x7E` | `0x7E` | `0x81` |
| `set_ticking_state` | `0x7D` | `0x7F` | `0x7F` | `0x82` |
| `step_tick` | `0x7E` | `0x80` | `0x80` | `0x83` |
| `transfer` | `0x7F` | `0x81` | `0x81` | `0x84` |
| `advancements` | `0x80` | `0x82` | `0x82` | `0x85` |
| `entity_update_attributes` | `0x81` | `0x83` | `0x83` | `0x86` |
| `entity_effect` | `0x82` | `0x84` | `0x84` | `0x87` |
| `declare_recipes` | `0x83` | `0x85` | `0x85` | `0x88` |
| `tags` | `0x84` | `0x86` | `0x86` | `0x89` |
| `set_projectile_power` | `0x85` | `0x87` | `0x87` | `0x8A` |
| `custom_report_details` | `0x86` | `0x88` | `0x88` | `0x8B` |
| `server_links` | `0x87` | `0x89` | `0x89` | `0x8C` |
| `tracked_waypoint` | `0x88` | `0x8A` | `0x8A` | `0x8D` |
| `clear_dialog` | `0x89` | `0x8B` | `0x8B` | `0x8E` |
| `show_dialog` | `0x8A` | `0x8C` | `0x8C` | `0x8F` |

### Play serverbound

| Packet | 774 | 775 | 776 | 777 |
| --- | --- | --- | --- | --- |
| `attack` | — | `0x01` | `0x01` | `0x01` |
| `query_block_nbt` | `0x01` | `0x02` | `0x02` | `0x02` |
| `select_bundle_item` | `0x02` | `0x03` | `0x03` | `0x03` |
| `set_difficulty` | `0x03` | `0x04` | `0x04` | `0x04` |
| `change_gamemode` | `0x04` | `0x05` | `0x05` | `0x05` |
| `message_acknowledgement` | `0x05` | `0x06` | `0x06` | `0x06` |
| `chat_command` | `0x06` | `0x07` | `0x07` | `0x07` |
| `chat_command_signed` | `0x07` | `0x08` | `0x08` | `0x08` |
| `chat_message` | `0x08` | `0x09` | `0x09` | `0x09` |
| `chat_session_update` | `0x09` | `0x0A` | `0x0A` | `0x0A` |
| `chunk_batch_received` | `0x0A` | `0x0B` | `0x0B` | `0x0B` |
| `client_command` | `0x0B` | `0x0C` | `0x0C` | `0x0C` |
| `tick_end` | `0x0C` | `0x0D` | `0x0D` | `0x0D` |
| `settings` | `0x0D` | `0x0E` | `0x0E` | `0x0E` |
| `tab_complete` | `0x0E` | `0x0F` | `0x0F` | `0x0F` |
| `configuration_acknowledged` | `0x0F` | `0x10` | `0x10` | `0x10` |
| `enchant_item` | `0x10` | `0x11` | `0x11` | `0x11` |
| `window_click` | `0x11` | `0x12` | `0x12` | `0x12` |
| `close_window` | `0x12` | `0x13` | `0x13` | `0x13` |
| `set_slot_state` | `0x13` | `0x14` | `0x14` | `0x14` |
| `cookie_response` | `0x14` | `0x15` | `0x15` | `0x15` |
| `custom_payload` | `0x15` | `0x16` | `0x16` | `0x16` |
| `debug_subscription_request` | `0x16` | `0x17` | `0x17` | `0x17` |
| `edit_book` | `0x17` | `0x18` | `0x18` | `0x18` |
| `query_entity_nbt` | `0x18` | `0x19` | `0x19` | `0x19` |
| `use_entity` | `0x19` | `0x1A` | `0x1A` | `0x1A` |
| `generate_structure` | `0x1A` | `0x1B` | `0x1B` | `0x1B` |
| `keep_alive` | `0x1B` | `0x1C` | `0x1C` | `0x1C` |
| `lock_difficulty` | `0x1C` | `0x1D` | `0x1D` | `0x1D` |
| `position` | `0x1D` | `0x1E` | `0x1E` | `0x1E` |
| `position_look` | `0x1E` | `0x1F` | `0x1F` | `0x1F` |
| `look` | `0x1F` | `0x20` | `0x20` | `0x20` |
| `flying` | `0x20` | `0x21` | `0x21` | `0x21` |
| `vehicle_move` | `0x21` | `0x22` | `0x22` | `0x22` |
| `steer_boat` | `0x22` | `0x23` | `0x23` | `0x23` |
| `pick_item_from_block` | `0x23` | `0x24` | `0x24` | `0x24` |
| `pick_item_from_entity` | `0x24` | `0x25` | `0x25` | `0x25` |
| `ping_request` | `0x25` | `0x26` | `0x26` | `0x26` |
| `craft_recipe_request` | `0x26` | `0x27` | `0x27` | `0x27` |
| `abilities` | `0x27` | `0x28` | `0x28` | `0x28` |
| `block_dig` | `0x28` | `0x29` | `0x29` | `0x29` |
| `entity_action` | `0x29` | `0x2A` | `0x2A` | `0x2A` |
| `player_input` | `0x2A` | `0x2B` | `0x2B` | `0x2B` |
| `player_loaded` | `0x2B` | `0x2C` | `0x2C` | `0x2C` |
| `pong` | `0x2C` | `0x2D` | `0x2D` | `0x2D` |
| `punch` | — | — | — | `0x2E` |
| `recipe_book` | `0x2D` | `0x2E` | `0x2E` | `0x2F` |
| `displayed_recipe` | `0x2E` | `0x2F` | `0x2F` | `0x30` |
| `name_item` | `0x2F` | `0x30` | `0x30` | `0x31` |
| `resource_pack_receive` | `0x30` | `0x31` | `0x31` | `0x32` |
| `advancement_tab` | `0x31` | `0x32` | `0x32` | `0x33` |
| `select_trade` | `0x32` | `0x33` | `0x33` | `0x34` |
| `set_beacon_effect` | `0x33` | `0x34` | `0x34` | `0x35` |
| `held_item_slot` | `0x34` | `0x35` | `0x35` | `0x36` |
| `update_command_block` | `0x35` | `0x36` | `0x36` | `0x37` |
| `update_command_block_minecart` | `0x36` | `0x37` | `0x37` | `0x38` |
| `set_creative_slot` | `0x37` | `0x38` | `0x38` | `0x39` |
| `set_game_rule` | — | `0x39` | `0x39` | `0x3A` |
| `update_jigsaw_block` | `0x38` | `0x3A` | `0x3A` | `0x3B` |
| `update_structure_block` | `0x39` | `0x3B` | `0x3B` | `0x3C` |
| `set_test_block` | `0x3A` | `0x3C` | `0x3C` | `0x3D` |
| `update_sign` | `0x3B` | `0x3D` | `0x3D` | `0x3E` |
| `arm_animation` | `0x3C` | `0x3F` | `0x3F` | — |
| `spectator_action` | — | `0x3E` | `0x3E` | `0x3F` |
| `spectate` | `0x3D` | `0x40` | `0x40` | `0x40` |
| `test_instance_block_action` | `0x3E` | `0x41` | `0x41` | `0x41` |
| `block_place` | `0x3F` | `0x42` | `0x42` | `0x42` |
| `use_item` | `0x40` | `0x43` | `0x43` | `0x43` |
| `custom_click_action` | `0x41` | `0x44` | `0x44` | `0x44` |

## Field layouts versus 774

### Existing packets

The protocol column gives every target with the listed change. Nested changes to slots, particles and metadata are below the table.

| Protocol | State and direction | Packet | Field change |
| --- | --- | --- | --- |
| 775–777 | Play clientbound | `update_time` | Replace `time: i64` and `tickDayTime: bool` with a VarInt-length `clockUpdates` array. Each entry is `id: VarInt`, `totalTicks: VarLong`, `partialTick: f32`, `rate: f32`. World age is still `i64`. |
| 775–777 | Play clientbound | `advancements` | `advancementMapping[].value.displayData.icon` changes from `Slot` to `ItemStackTemplate`. |
| 775–777 | Play serverbound | `enchant_item` | `enchantment` (container button ID) changes from `i8` to `VarInt`. |
| 775–777 | Play serverbound | `use_entity` | Remove the `mouse: VarInt` action and conditional `x/y/z: f32`. The conditional VarInt `hand` becomes a required VarInt enum. Add `location: LpVec3` after the hand. Attacks use `attack`. |
| 776–777 | Login clientbound | `success` | Append `sessionId: UUID` after the profile. |
| 776–777 | Play clientbound | `login` | Add `onlineMode: bool` between `worldState` and `enforcesSecureChat`. |
| 776–777 | Play clientbound | `teams` | In create and update, `formatting` goes from `VarInt` to `Option<VarInt>` in the schema. Old order is `name, flags, nameTagVisibility, collisionRule, formatting, prefix, suffix`. New order is `name, prefix, suffix, nameTagVisibility, collisionRule, formatting, flags`. |
| 777 | Play clientbound | `advancements` | Move `displayData.xCord/yCord: f32` out of the optional display. Append `x/y: f32` after `value` in each `advancementMapping` entry. |
| 777 | Play clientbound | `sync_entity_position` | Replace `x/y/z/dx/dy/dz: f64` with `positionType: VarInt` and a path. Linear (0) has absolute `x/y/z: f64`. Stepped (1) has a VarInt-length array of `x/y/z: f64` and `tickOffset: VarInt`. |
| 777 | Play clientbound | `rel_entity_move`, `entity_move_look` | Replace `dX/dY/dZ: i16` and `onGround: bool` with `move: entityDelta`. VarInt properties hold on-ground in bit 0 and step count in the upper bits. Zero steps means one `i16` delta triplet. Each step otherwise has a VarInt tick offset and an `i16` delta triplet. Rotation follows the delta data. |
| 777 | Play clientbound | `world_particles` | Move `particle: Particle` from last to first. Replace `velocityOffset: f32` with `xMaxSpeed/yMaxSpeed/zMaxSpeed: f32`. Change `amount: i32` to `VarInt`. Append `randomizationType: VarInt`. |
| 777 | Play clientbound | `explosion` | Append `playSound: bool`. |
| 777 | Play clientbound | `map_chunk`, `update_light` | `skyLightMask`, `blockLightMask`, `emptySkyLightMask` and `emptyBlockLightMask` change from VarInt-counted `i64` arrays to VarInt-length byte arrays in the schema. |
| 777 | Play serverbound | `teleport_confirm` | After `teleportId: VarInt`, add the resulting `x/y/z: f64` and `yRot/xRot: f32`. |
| 777 | Play serverbound | `update_sign` | Move `isFrontText: bool` from before `text1` to after `text4` in the schema. The Wiki calls the trailing field a VarInt text slot (0 back, 1 front). |

The diff also found these changes to field definitions and ID mappings.

- **775–777.** `chat_command_signed.checksum` changes from `i8` to `u8`, with the same byte on the wire. `client_command.actionId` stays a VarInt and adds value 2 for requesting game rule values. `open_book.hand`, `block_place.hand` and `use_item.hand` gain a named enum over the same VarInt. So does `arm_animation.hand` in 775 and 776.
- **776–777.** `entity_update_attributes.properties[].key` changes from a plain VarInt to a 40-entry VarInt mapper in the schema. The new attribute keys are `air_drag_modifier`, `below_name_distance`, `bounciness`, `friction_modifier` and `name_tag_distance`. Use the version's registry order for all attribute IDs.
- **777.** `declare_commands.nodes[].parser` stays a VarInt. Add `context_float_provider` (55), `context_int_provider` (56), `slot_source` (57), `feature` (59) and `swing_animation` (60). Move `dialog` from 55 to 58 and `uuid` from 56 to 61. The new parser cases have empty properties in the schema.
- **777.** The Wiki also lists a VarInt text slot for `open_sign_entity`, where the schema keeps `isFrontText: bool`. Both sign encodings use the same bytes for the documented 0 and 1 values. The exact 777 sign field types are not verified. [777 Wiki][packets-777]

The Team Color prefix and the advancement layouts are not verified across both sources. The Wiki's Update Teams table uses a plain VarInt for color in 776 and 777. Its Update Advancements table still shows a `Slot` icon and coordinates inside the display. [776 Wiki][packets-776], [777 Wiki][packets-777]

### Added packet bodies

| First protocol | State and direction | Packet | Fields |
| --- | --- | --- | --- |
| 775 | Play clientbound | `game_rule_values` | VarInt-length array of rule name (Identifier) and value (String). |
| 775 | Play clientbound | `low_disk_space_warning` | Empty. |
| 775 | Play serverbound | `attack` | `entityId: VarInt`. |
| 775 | Play serverbound | `set_game_rule` | VarInt-length array of rule name (Identifier) and value (String). |
| 775 | Play serverbound | `spectator_action` | The schema has `entityId` as `VarInt` (775), `optvarint` (776) and `Option<VarInt>` (777). The 776 and 777 Wiki tables use one VarInt, with 0 for no target and target ID plus 1 otherwise. The exact 775 semantics and the 777 schema difference are not verified. |
| 777 | Configuration and play clientbound | `post_effects` | VarInt-length array of effect Identifiers. |
| 777 | Play clientbound | `add_transient_block` | `location: Position` and `type: VarInt` (block state ID). |
| 777 | Play clientbound | `swing_animation` | `entityId`, `hand`, `animationType` and `duration`, all VarInts. |
| 777 | Play serverbound | `punch` | Empty. Takes over from serverbound `arm_animation`. |

### Referenced types

These deltas apply even when the packet's own field list is identical.

| Packets and fields | 774 → target |
| --- | --- |
| `window_items.items[]/carriedItem`, `set_slot.item`, `set_cursor_item.contents`, `set_player_inventory.contents`, `entity_equipment.equipments[].item`, `trade_list.trades[].outputItem` and input component matchers | `Slot` and component matchers use the target's component IDs and bodies in 775–777. |
| `set_creative_slot.item`, `window_click.changedSlots[].item/cursorItem` | The `UntrustedSlot` and `HashedSlot` component IDs follow the same table. |
| `craft_recipe_response.recipeDisplay`, `recipe_book_add.entries[].recipe.display`, `declare_recipes.stoneCutterRecipes[].slotDisplay` | In 775–777, `SlotDisplay.type` adds `with_any_potion` (2, `base: SlotDisplay`), `only_with_component` (3, `source: SlotDisplay` plus component ID) and `dyed_slot_demo` (7, `dye/target: SlotDisplay`). IDs 2–4 move to 4–6, and 5–7 move to 8–10. `item_stack` changes from `Slot` to `ItemStackTemplate`. In 777 the `tag` body changes from `String` to `IDSet`. |
| `world_particles.particle`, `explosion.explosionParticle/blockParticles[].particle`, `entity_metadata.metadata[].value` for Particle and Particles | Particle IDs and variants change. The `item` particle switches from `Slot` to `ItemStackTemplate` in 775–777. See below for the changed geyser payloads. |
| `entity_metadata.metadata[].type/value` | The serializer IDs change as listed below. Its item-stack serializer uses the version's `Slot` codecs. |

Particle IDs add `pause_mob_growth` (50) and `reset_mob_growth` (51) in 775. In 776, IDs 4–10 are sulfur bubbles, two noxious gas particles and four geyser particles. `sulfur_cube_goo` is 124. The new `geyser` and `geyser_plume` payloads have `waterBlocks: i32`. `geyser_base` and `geyser_poof` also have `burstImpulseBase: f32`. In 777, red, orange and yellow poplar leaves take IDs 43–45. The schema changes `geyser` from a one-field container to its sole `i32` and adds `burstImpulseBase: f32` to `geyser_plume`. The plume float is not verified across sources. The Wiki lists only `waterBlocks`. [Wiki Particles][particles]

## Item components

All IDs here are decimal. Protocol 774 has 104 components (IDs 0–103). The table gives every component introduced or removed relative to 774.

| Component | 774 | 775 | 776 | 777 | New payload in the schema |
| --- | --- | --- | --- | --- | --- |
| `swing_animation` | 40 | 40 | 40 | — | |
| `map_color` | 43 | 45 | 45 | — | |
| `additional_trade_cost` | — | 41 | 41 | 42 | `VarInt` |
| `dye` | — | 43 | 43 | 46 | `DyeColor` (VarInt enum) |
| `pig/sound_variant` | — | 94 | 95 | 101 | `VarInt` |
| `cow/sound_variant` | — | 96 | 97 | 103 | `VarInt` |
| `chicken/sound_variant` | — | 98 | 99 | 105 | Registry holder with a string fallback |
| `cat/sound_variant` | — | 106 | 107 | 113 | `VarInt` |
| `sulfur_cube_content` | — | — | 78 | 80 | `ItemStackTemplate` |
| `attack_animation` | — | — | — | 40 | `type` and `duration`, both VarInts |
| `interact_animation` | — | — | — | 41 | `type` and `duration`, both VarInts |
| `block_transformer` | — | — | — | 43 | `VarInt` registry ID |
| `villager_food` | — | — | — | 44 | `value: VarInt` |
| `compostable` | — | — | — | 84 | `layers: ContextProviderHolder` |
| `cooking_fuel` | — | — | — | 85 | `burnTime/speedMultiplier: ContextProviderHolder` |
| `brewing_fuel` | — | — | — | 86 | `uses/speedMultiplier: ContextProviderHolder` |
| `mob_visibility` | — | — | — | 87 | `entities: IDSet`, `multiplier: f32` |
| `provides_pottery_pattern` | — | — | — | 117 | `VarInt` registry ID |
| `sign_text_front` | — | — | — | 118 | Four `messages` and four `filteredMessages` (network NBT), `color: VarInt`, `hasGlowingText: bool` |
| `sign_text_back` | — | — | — | 119 | Same fields as `sign_text_front` |
| `waxed` | — | — | — | 120 | Empty |
| `cushion/color` | — | — | — | 121 | `VarInt` dye color |

For all other components, add the listed offsets to their IDs in 774.

| Target | Component count | Offsets by 774 ID |
| --- | --- | --- |
| 775 | 110 | 0–40: +0, 41: +1, 42–91: +2, 92: +3, 93: +4, 94–100: +5, 101–103: +6 |
| 776 | 111 | 0–40: +0, 41: +1, 42–75: +2, 76–91: +3, 92: +4, 93: +5, 94–100: +6, 101–103: +7 |
| 777 | 122 | 0–39: +0, 41: +4, 42: +5, 44–75: +4, 76–78: +5, 79–91: +9, 92: +10, 93: +11, 94–100: +12, 101–103: +13 |

The structured diff also changes existing payloads.

- **775–777.** `ItemStackTemplate` starts with `itemId: VarInt` then `itemCount: VarInt` and always carries the component counts. `Slot` starts with count and uses zero for an empty slot. `use_remainder` and entries in `charged_projectiles.projectiles` and `bundle_contents.contents` switch from `Slot` to templates. `container.contents[]` switches from `Slot` to `Option<ItemStackTemplate>`.
- **775–777.** In `damage_type`, the holder branch changes from a VarInt ID to a registry holder that can contain inline `DamageTypeData`. Its fields are `msgId: String`, `scaling: VarInt`, `exhaustion: f32`, `effects: VarInt` and `deathMessageType: VarInt`. `chicken/variant` and `zombie_nautilus/variant` change from a boolean selecting VarInt or String to a registry holder with a string fallback.
- **775–777.** `base_color`, `wolf/collar`, `tropical_fish/base_color`, `tropical_fish/pattern_color`, `cat/collar`, `sheep/color` and `shulker/color` gain the `DyeColor` mapper over their existing VarInts.
- **777.** `pot_decorations.decorations` changes from an array of item ID VarInts to four optional templates in `back, left, right, front` order. The range case of `ItemBlockProperty.value` changes `minValue/maxValue` from `String` to `Option<String>`. `ContextProviderHolder` is a registry holder with a VarInt selector and a String key when the selector is 0.

The Wiki calls the sulfur cube component's content a `Slot`. Its exact layout is not verified across both sources. The 26.3 release notes also update inline trim material and the `teleport_randomly` consume effect. Their wire changes are not verified by the pinned schema diff. [Wiki Slot data][slots], [26.3 technical changes][release-777]

## Entity metadata and registries

| Protocol | Serializer changes versus 774 |
| --- | --- |
| 775 | Add VarInt serializers at 22 `cat_sound_variant`, 24 `cow_sound_variant`, 29 `pig_sound_variant` and 31 `chicken_sound_variant`. Old IDs 0–21 stay put. Old 22 moves to 23, 23–26 to 25–28, 27 to 30, and 28–38 to 32–42. |
| 776 | Same 43 serializers and IDs as 775. |
| 777 | Same moves as 775 plus `dye_color: VarInt` at 43. The schema renames serializer 13 from `optional_uuid` to `optional_living_entity_reference`. Both use a presence boolean and UUID. |

The metadata index byte, serializer VarInt and `0xFF` terminator are shared. [774 metadata][meta-774], [775 metadata][meta-775], [777 metadata][meta-777]

| First protocol | New registries relevant to the client |
| --- | --- |
| 775 | `minecraft:world_clock` and the four synchronized registries `minecraft:cat_sound_variant`, `minecraft:cow_sound_variant`, `minecraft:pig_sound_variant` and `minecraft:chicken_sound_variant`. |
| 776 | `minecraft:sulfur_cube_archetype` is synchronized. |
| 777 | `minecraft:block_transformer` is synchronized. New data-pack registries `minecraft:context_int_provider` and `minecraft:context_float_provider` are referenced by fuel and composting components. Their registry sync is not verified. |

`minecraft:timeline` already existed for data packs in 774. It gains a clock reference in 775 and appears in the 776 synchronized list. The first protocol to send it is not verified. The 775 game rule packets transmit names and values. Game rules already used a registry in 774. [774 release][release-774], [775 release][release-775], [Game rule history][game-rule], [776 registries][registries-776], [777 registries][registries-777], [777 release][release-777]

## Network chunks and light

| Protocol | Section and palette | Heightmaps | Light |
| --- | --- | --- | --- |
| 775 | Add `fluid_count: i16` directly after the non-air block count. Then read the same block and biome palettes, with 4096 and 64 entries respectively. | Same typed VarInt IDs and length-prefixed packed `i64` arrays as 774. | Same four long-array masks and 2048-byte nibble arrays as 774. |
| 776 | Same section header and palette packing as 775. | Same as 774. | Same as 774. |
| 777 | Same section header and palette packing as 775. | Same as 774. | The schema switches the four masks to prefixed byte arrays in both chunk and standalone light updates. The sky and block nibble arrays retain their format. |

The schema treats the section data as bytes. The Wiki's section format identifies the extra short as a 26.1 change. Palette entries remain packed within single longs, and dimension height still determines the section count. Use each release's block state and biome registry order to resolve IDs. The 777 light mask representation is not verified across both sources. The Wiki's Light Data page still specifies long-array BitSets. [774 chunk format][chunk-774], [775 chunk format][chunk-775], [Current chunk format][chunk-777], [Wiki light data][light-data]

## Implementation plan

Keep the 1.21.11 plan's shared transport and thin version modules. Add `v775`, `v776` and `v777` entry points. Share packet bodies where the layouts match. Copy the changed packet definitions into the first version module that needs them, then reuse them in later versions where they match.

Select an ID table by `ProtocolVersion`, connection state and direction. The 775 and 776 tables can share IDs. Dispatch on the table before reading a body. Use the table to write outbound IDs too. The current `Packet::ID` and `Packet::decode` assume one fixed ID. Reuse body codecs in the modern dispatcher and keep their length and trailing-byte checks. Carry the selected table through login, play and reconfiguration.

| Current code | Share | Version-specific packet bodies and tables |
| --- | --- | --- |
| `codec`, `frame`, `crypto`, `status`, `v774::nbt`, `v774::chat_sign` | Share transport, network NBT and signing helpers. Pass the selected protocol to the handshake and status ping. | Verify chat signing and acknowledgement order on each release. |
| `v774::login`, `configuration`, `session` | Share login start, encryption, compression, known packs, registries and tags. Share connection and reconfiguration flow. | 776 copies Login Success with the UUID and shares it with 777. 777 adds Post Effects and its own configuration clientbound table. |
| `v774::chunk` | Share palette, heightmap, block entity, biome update and nibble array code. | 775 copies the section reader for the fluid count and shares it with 776 and 777. 777 copies the mask decoder for Chunk Data and Update Light. |
| `v774::play` and `hud` | Remap unchanged bodies such as keep-alive, ping, chunk batch, position, spawn info, health and chat. | 775 adds the clock layout, game rule packets and Spectator Action. Copy `ContainerButtonClick` with a VarInt button ID. 776 copies play Login and Teams. 777 adds command parsers, particle and explosion layouts, the teleport reply, sign layouts and the new clientbound packets. |
| `v774::entities` | Share `LpVec3`, spawn and other matching body codecs. Resolve attribute keys with the version's registry. | 775 adds Attack and copies Interact. 777 copies relative moves and absolute position sync, carries stepped paths, and uses Punch and Swing Animation. |
| `v774::slot` and `metadata` | Share slot and equipment framing, holder helpers and the metadata list loop. | 775 adds item templates and the component, recipe display, particle and serializer tables. 776 adds sulfur cube content and particles. 777 replaces changed component, particle, recipe display and metadata cases. Use the selected component table for hashed and creative slots too. |

Adapt decoded packets at the boundary of `PlayEvent` and the modern world. Reuse `mako-world-v774` for `u32` block and biome IDs, dimension-relative sections, light storage, entities and inventory. Today `World::load_chunk` calls the 774 section reader through `ChunkData::sections`. Pass decoded sections and normalized light masks into the world. Retain clock IDs and movement steps until their consumers apply them. Use runtime block, item and entity data for the selected install and keep server registry and tag order for synchronized lookups.

Check the creative slot wrapper in the version fixtures. The schemas use `UntrustedSlot` and the current `SetCreativeModeSlot` uses `Slot`.

Add `V26_1`, `V26_2` and `V26_3` to [`ProtocolVersion`](../crates/mako-protocol/src/version.rs) and `ALL`. Map them to 775, 776 and 777 in `number`, to the exact release IDs in `game_version`, and to `true` in `has_configuration_state`. Extend the number and name round trips. Add the same release IDs and protocol numbers to [the launcher version list](../crates/mako-launcher/src/versions.rs) with `available: false`. Use the existing downloader and `--game-version` handoff. Route that flag to the matching client session and assets. Keep 1.8.9 as the default at protocol 47. The Java requirement in the release table is for vanilla servers and verification fixtures. Mako's client runs in Rust.

### Order of work

1. Finish the shared modern client path in the 1.21.11 plan. Add version dispatch and keep 47 and 774 fixtures as regression tests.
2. Implement 775 first. Verify login and configuration, then chunk sections, clocks, interactions, inventory and metadata. Load the new registries and version assets.
3. Add 776 on the 775 path. This is the smallest step between the new versions. Cover both login packets, teams, attributes and sulfur cube data.
4. Add 777 last. Verify Post Effects and reconfiguration, light mask byte counts and section bit order, stepped movement, teleport acknowledgements and the swing packet split. Cover item and registry changes before enabling inventory or combat.
5. Before enabling each release in the launcher, check joins, reconfiguration, play and disconnects on a native server. Resolve the source discrepancies with packet fixtures. Match movement, combat, packet order and timing with the Java oracle and `mako-difftest`. Vanilla behavior and timing are not verified by this plan.

[release-774]: https://minecraft.wiki/w/Java_Edition_1.21.11
[release-775]: https://minecraft.wiki/w/Java_Edition_26.1
[release-776]: https://minecraft.wiki/w/Java_Edition_26.2
[release-777]: https://minecraft.wiki/w/Java_Edition_26.3
[version-774]: https://raw.githubusercontent.com/PrismarineJS/minecraft-data/68c9e840e127858e9548b0d477b992202120dfaa/data/pc/1.21.11/version.json
[version-775]: https://raw.githubusercontent.com/PrismarineJS/minecraft-data/68c9e840e127858e9548b0d477b992202120dfaa/data/pc/26.1/version.json
[version-776]: https://raw.githubusercontent.com/Cyverno/minecraft-data/6cff26d8dd4cc3fe8c54728695124b95e3c8e0ae/data/pc/26.2/version.json
[version-777]: https://raw.githubusercontent.com/lantern-eight/minecraft-data/d94e06a1067d6b3c33fe6a70ccd91f60d3e5ff4d/data/pc/26.3/version.json
[schema-774]: https://raw.githubusercontent.com/PrismarineJS/minecraft-data/68c9e840e127858e9548b0d477b992202120dfaa/data/pc/1.21.11/protocol.json
[schema-775]: https://raw.githubusercontent.com/PrismarineJS/minecraft-data/68c9e840e127858e9548b0d477b992202120dfaa/data/pc/26.1/protocol.json
[schema-776]: https://raw.githubusercontent.com/Cyverno/minecraft-data/6cff26d8dd4cc3fe8c54728695124b95e3c8e0ae/data/pc/26.2/protocol.json
[schema-777]: https://raw.githubusercontent.com/lantern-eight/minecraft-data/d94e06a1067d6b3c33fe6a70ccd91f60d3e5ff4d/data/pc/26.3/protocol.json
[pr-776]: https://github.com/PrismarineJS/minecraft-data/pull/1344
[pr-777]: https://github.com/PrismarineJS/minecraft-data/pull/1348
[packets-775]: https://minecraft.wiki/w/Java_Edition_protocol/Packets?oldid=3627931
[packets-776]: https://minecraft.wiki/w/Java_Edition_protocol/Packets?oldid=3769993
[packets-777]: https://minecraft.wiki/w/Java_Edition_protocol/Packets?oldid=3868170
[chunk-774]: https://minecraft.wiki/w/Java_Edition_protocol/Chunk_format?oldid=3330485
[chunk-775]: https://minecraft.wiki/w/Java_Edition_protocol/Chunk_format?oldid=3627870#Chunk_Section_structure
[chunk-777]: https://minecraft.wiki/w/Java_Edition_protocol/Chunk_format
[light-data]: https://minecraft.wiki/w/Java_Edition_protocol/Data_types#Light_Data
[meta-774]: https://minecraft.wiki/w/Java_Edition_protocol/Entity_metadata?oldid=3343420
[meta-775]: https://minecraft.wiki/w/Java_Edition_protocol/Entity_metadata?oldid=3494102
[meta-777]: https://minecraft.wiki/w/Java_Edition_protocol/Entity_metadata#Entity_Metadata_Format
[registries-776]: https://minecraft.wiki/w/Java_Edition_protocol/Registries?oldid=3749652#Synchronized_registries
[registries-777]: https://minecraft.wiki/w/Java_Edition_protocol/Registries#Synchronized_registries
[game-rule]: https://minecraft.wiki/w/Game_rule#History
[particles]: https://minecraft.wiki/w/Java_Edition_protocol/Particles
[slots]: https://minecraft.wiki/w/Java_Edition_protocol/Slot_data
