use std::time::{Duration, Instant};

use mako_integrated_server::{
    ClientMessage, IntegratedServerHandle, LocalMessage, PlayerInput, SandboxConfig, ServerError,
    kit_hotbar,
};
use mako_inventory::items::max_stack;
use mako_physics::Player;
use mako_world::inventory::HOTBAR_START;
use mako_world::{
    BlockState, ColumnPos, Entity, EntityKind, FixedPos, ItemStack, PlayerInfo, PlayerListUpdate,
    SECTIONS_PER_COLUMN, SectionPos, World,
};

use crate::containers::ContainerUi;
use crate::net::EntityEvent;
use crate::sandbox::column_from_chunk;
use crate::survival;

const BOT_UUID: u128 = 0x6d61_6b6f_0000_0000_0000_0000_0000_0000;
const OWN_ID: u32 = 0;
const CLIENT_REACH: f32 = 3.0;
const ITEM_BOW: u16 = 261;
const ITEM_ARROW: u16 = 262;
const ITEM_GOLDEN_APPLE: u16 = 322;
const ITEM_ENDER_PEARL: u16 = 368;
const UNSUPPORTED: [u16; 4] = [ITEM_BOW, ITEM_ARROW, ITEM_GOLDEN_APPLE, ITEM_ENDER_PEARL];
const FIXED_SCALE: f64 = 32.0;
const MAX_MESSAGES: usize = 4096;
const READY_WAIT: Duration = Duration::from_secs(5);

#[derive(Debug, Default)]
pub struct ArenaUpdate {
    pub dirty: Vec<SectionPos>,
    pub teleport: Option<([f64; 3], f32, f32)>,
    pub knockback: Option<[f64; 3]>,
    pub events: Vec<(i32, EntityEvent)>,
}

pub struct PracticeArena {
    handle: IntegratedServerHandle,
    config: SandboxConfig,
    spawn: Option<[f64; 3]>,
    hurt: Vec<(u32, u8)>,
    sent: Option<PlayerInput>,
}

impl PracticeArena {
    pub fn open(config: SandboxConfig) -> Result<Self, ServerError> {
        Ok(Self {
            handle: IntegratedServerHandle::spawn(config)?,
            config,
            spawn: None,
            hurt: Vec::new(),
            sent: None,
        })
    }

    pub fn wait_ready(&mut self, world: &mut World, update: &mut ArenaUpdate) -> Option<[f64; 3]> {
        let deadline = Instant::now() + READY_WAIT;
        while self.spawn.is_none() {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return None;
            }
            match self.handle.recv_timeout(left) {
                Ok(message) => self.apply(message, world, update),
                Err(error) => {
                    log::warn!("practice arena did not start: {error}");
                    return None;
                }
            }
        }
        self.spawn
    }

    pub fn poll(&mut self, world: &mut World) -> Result<ArenaUpdate, ServerError> {
        let mut update = ArenaUpdate::default();
        for _ in 0..MAX_MESSAGES {
            match self.handle.try_recv()? {
                Some(message) => self.apply(message, world, &mut update),
                None => break,
            }
        }
        Ok(update)
    }

    pub fn send_input(&mut self, player: &Player) -> Result<(), ServerError> {
        self.send_turn(player, &[])
    }

    pub fn send_turn(&mut self, player: &Player, hits: &[(i32, bool)]) -> Result<(), ServerError> {
        let sprint_hit = hits.iter().any(|&(_, sprinting)| sprinting);
        self.send_player(player, sprint_hit)?;
        for &(id, _) in hits {
            self.attack(id)?;
        }
        Ok(())
    }

    fn send_player(&mut self, player: &Player, sprint_hit: bool) -> Result<(), ServerError> {
        let input = PlayerInput {
            pos: [player.x, player.y, player.z],
            vel: [player.motion_x, player.motion_y, player.motion_z],
            yaw: player.yaw,
            pitch: player.pitch,
            on_ground: player.on_ground,
            sprinting: player.sprinting || sprint_hit,
            sneaking: player.sneaking,
        };
        if self.sent == Some(input) {
            return Ok(());
        }
        self.sent = Some(input);
        self.handle.send(LocalMessage::PlayerInput(input))
    }

    pub fn attack(&self, id: i32) -> Result<(), ServerError> {
        let Ok(entity_id) = u32::try_from(id) else {
            return Ok(());
        };
        self.handle.send(LocalMessage::AttackEntity {
            entity_id,
            client_reach: CLIENT_REACH,
        })
    }

    pub fn settle_windows(ui: &mut ContainerUi, world: &mut World) {
        for stack in ui.take_returned() {
            survival::store(&mut world.inventory, stack);
        }
        ui.take_dropped();
    }

    pub fn fill_hotbar(&self, world: &mut World) {
        for (slot, item) in kit_hotbar(self.config.kit).into_iter().enumerate() {
            let usable = item != 0 && !UNSUPPORTED.contains(&item);
            let stack = usable.then(|| ItemStack::new(item, max_stack(item).max(1), 0));
            world.inventory.set_slot(HOTBAR_START + slot, stack);
        }
    }

    fn apply(&mut self, message: ClientMessage, world: &mut World, update: &mut ArenaUpdate) {
        match message {
            ClientMessage::DirectChunkLoad { cx, cz, chunk } => {
                let column = mako_world::light::light_alone(column_from_chunk(&chunk));
                world.insert_column(ColumnPos { x: cx, z: cz }, column);
                for y in 0..SECTIONS_PER_COLUMN as i32 {
                    update.dirty.push(SectionPos { x: cx, y, z: cz });
                }
            }
            ClientMessage::DirectBlockDelta { pos, new_state } => {
                if let Some(section) = world.set_block(pos.x, pos.y, pos.z, BlockState(new_state)) {
                    update.dirty.push(section);
                }
            }
            ClientMessage::EntitySnapshot {
                entity_id,
                pos,
                yaw,
                hurt_flash_ticks,
            } => self.place_bot(world, update, entity_id, pos, yaw, hurt_flash_ticks),
            ClientMessage::PlayerTeleport { pos, yaw, pitch } => {
                update.teleport = Some((pos, yaw, pitch));
            }
            ClientMessage::ArenaReady { spawn_pos, .. } => {
                self.spawn = Some(spawn_pos);
                update.teleport = Some((spawn_pos, 0.0, 0.0));
            }
            ClientMessage::EntityTelemetry(stats) => {
                if stats.entity_id == OWN_ID && stats.hurt_flash_ticks > 0 {
                    update.knockback = Some(stats.knockback);
                }
            }
        }
    }

    fn place_bot(
        &mut self,
        world: &mut World,
        update: &mut ArenaUpdate,
        bot: u32,
        pos: [f64; 3],
        yaw: f32,
        hurt: u8,
    ) {
        let Ok(id) = i32::try_from(bot) else {
            return;
        };
        let fixed = FixedPos {
            x: (pos[0] * FIXED_SCALE).round() as i32,
            y: (pos[1] * FIXED_SCALE).round() as i32,
            z: (pos[2] * FIXED_SCALE).round() as i32,
        };
        let angle = angle(yaw);
        if world.entities.get(id).is_some() {
            world.entities.teleport(id, fixed, angle, 0, true);
        } else {
            let uuid = BOT_UUID | u128::from(bot);
            world.players.apply(PlayerListUpdate::Add(vec![PlayerInfo {
                uuid,
                name: format!("Bot {bot}"),
                properties: Vec::new(),
                gamemode: 0,
                ping: 0,
                display_name: None,
                textures: None,
            }]));
            world.entities.spawn(
                id,
                Entity::new(EntityKind::Player { uuid }, fixed, angle, 0),
            );
        }
        let before = self
            .hurt
            .iter()
            .find(|(seen, _)| *seen == bot)
            .map_or(0, |(_, ticks)| *ticks);
        if hurt > before {
            update.events.push((id, EntityEvent::Hurt));
        }
        self.hurt.retain(|(seen, _)| *seen != bot);
        self.hurt.push((bot, hurt));
    }
}

fn angle(degrees: f32) -> i8 {
    ((degrees * 256.0 / 360.0) as i32) as i8
}

#[cfg(test)]
mod tests {
    use mako_inventory::Key;
    use mako_inventory::creative::KeyPress;

    use super::*;
    use crate::chat::Translations;

    fn opened() -> (PracticeArena, World, ArenaUpdate, [f64; 3]) {
        let mut arena = PracticeArena::open(SandboxConfig::default()).expect("arena thread");
        let mut world = World::new();
        let mut update = ArenaUpdate::default();
        let spawn = arena
            .wait_ready(&mut world, &mut update)
            .expect("arena ready");
        (arena, world, update, spawn)
    }

    fn poll_until(
        arena: &mut PracticeArena,
        world: &mut World,
        done: impl Fn(&World, &ArenaUpdate) -> bool,
    ) -> ArenaUpdate {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let update = arena.poll(world).expect("arena alive");
            if done(world, &update) || Instant::now() > deadline {
                return update;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn opening_the_arena_loads_the_spawn_platform_and_its_bots() {
        let (mut arena, mut world, update, spawn) = opened();
        assert_eq!(spawn, mako_integrated_server::SPAWN_POS);
        assert_eq!(update.teleport, Some((spawn, 0.0, 0.0)));
        assert!(!update.dirty.is_empty());
        assert_eq!(world.block(0, 64, 0), BlockState::new(1, 0));
        assert!(world.sky_light_at(0, 66, 0) > 0);
        poll_until(&mut arena, &mut world, |world, _| {
            world.entities.get(1).is_some()
        });
        let bot = world.entities.get(1).expect("bot spawned");
        assert!(matches!(bot.kind, EntityKind::Player { .. }));
        assert!(world.players.get(BOT_UUID | 1).is_some());
    }

    #[test]
    fn the_kit_fills_the_hotbar_with_full_stacks() {
        let (arena, mut world, _, _) = opened();
        arena.fill_hotbar(&mut world);
        let sword = world.inventory.slot(HOTBAR_START).expect("sword");
        assert_eq!((sword.item, sword.count), (276, 1));
        assert!(
            world
                .inventory
                .slot(HOTBAR_START + 6)
                .is_some_and(|s| s.count == 64)
        );
        assert!(world.inventory.slot(HOTBAR_START + 8).is_none());
    }

    #[test]
    fn the_kit_leaves_out_items_the_arena_cannot_use() {
        let (arena, mut world, _, _) = opened();
        arena.fill_hotbar(&mut world);
        for item in UNSUPPORTED {
            assert_eq!(world.inventory.count_item(item), 0, "item {item}");
        }
        assert_eq!(world.inventory.count_item(276), 1);
    }

    #[test]
    fn falling_out_of_the_arena_teleports_back_to_the_spawn() {
        let (mut arena, mut world, _, spawn) = opened();
        let mut player = Player::new(0.5, 65.0, 0.5, 0.0, 0.0);
        player.y = -5.0;
        arena.send_input(&player).expect("send");
        let update = poll_until(&mut arena, &mut world, |_, update| {
            update.teleport.is_some()
        });
        assert_eq!(update.teleport.map(|t| t.0), Some(spawn));
    }

    #[test]
    fn hitting_a_bot_in_reach_flashes_it() {
        let (mut arena, mut world, _, _) = opened();
        poll_until(&mut arena, &mut world, |world, _| {
            world.entities.get(1).is_some()
        });
        let (x, y, z) = world.entities.get(1).expect("bot").pos.to_blocks();
        let player = Player::new(x - 2.0, y, z, -90.0, 0.0);
        arena.send_input(&player).expect("teleport near the bot");
        std::thread::sleep(Duration::from_millis(20));
        let (x, _, _) = world.entities.get(1).expect("bot").pos.to_blocks();
        let mut player = Player::new(x - 1.5, y, z, -90.0, 0.0);
        player.on_ground = true;
        arena.send_input(&player).expect("move");
        arena.attack(1).expect("attack");
        let update = poll_until(&mut arena, &mut world, |_, update| {
            update.events.iter().any(|(id, _)| *id == 1)
        });
        assert!(
            update
                .events
                .iter()
                .any(|(id, event)| *id == 1 && *event == EntityEvent::Hurt)
        );
    }

    #[test]
    fn a_sprinting_hit_reaches_the_server_while_still_sprinting() {
        let (mut arena, _, _, spawn) = opened();
        let mut player = Player::new(spawn[0], spawn[1], spawn[2], 0.0, 0.0);
        player.set_sprinting(true);
        let hits = [(1, player.sprinting)];
        player.attack(true);
        arena.send_turn(&player, &hits).expect("send");
        assert_eq!(arena.sent.map(|input| input.sprinting), Some(true));
        arena.send_turn(&player, &[]).expect("send");
        assert_eq!(arena.sent.map(|input| input.sprinting), Some(false));
    }

    #[test]
    fn closing_the_inventory_gives_the_cursor_stack_back() {
        let (arena, mut world, _, _) = opened();
        arena.fill_hotbar(&mut world);
        let lang = Translations::default();
        let mut ui = ContainerUi::new();
        ui.set_local(true);
        ui.open_inventory(&world.inventory);
        ui.mouse_moved(141.0, 187.0);
        ui.mouse_button(&mut world.inventory, 0, true, &lang);
        ui.mouse_button(&mut world.inventory, 0, false, &lang);
        assert!(world.inventory.slot(HOTBAR_START).is_none());
        ui.key(&mut world.inventory, KeyPress::key(Key::Escape), &lang);
        PracticeArena::settle_windows(&mut ui, &mut world);
        assert!(!ui.is_open());
        assert_eq!(world.inventory.count_item(276), 1);
    }

    #[test]
    fn yaw_packs_into_a_byte_angle() {
        assert_eq!(angle(0.0), 0);
        assert_eq!(angle(90.0), 64);
        assert_eq!(angle(-90.0), -64);
    }
}
