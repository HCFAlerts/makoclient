use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, TryRecvError};
use mako_physics::floor_double;

use crate::arena::{PIT_CENTER, PrewarmedArena, SPAWN_POS};
use crate::blocks::{BEDROCK, WOOL, placeable, state_id, state_meta};
use crate::chunk::{ARENA_ORIGIN, ArenaGrid, BlockPos};
use crate::combat::{
    HURT_TICKS, ModernHit, SprintHit, SprintTracker, VANILLA_REACH, cooldown_progress,
    knockback_121, knockback_189,
};
use crate::error::ServerError;
use crate::kits::{kit_from_wool, kit_hotbar};
use crate::messages::{
    BlockActionKind, BotCombatStats, BotMode, ClientMessage, EnvironmentControl, KitPreset,
    LocalMessage, PlayerInput, ProtocolVersion, SandboxConfig, WeatherState,
};
use crate::physics::{
    MoveQuery, PICK_BORDER, STAND_EYE, STAND_HEIGHT, STEP_HEIGHT, body_box, body_height,
    eye_height, eye_position, move_body, overlaps_blocks, reach_to_box, sprint_horizontal_scale,
};

const TICK: Duration = Duration::from_millis(50);

struct Body {
    pos: [f64; 3],
    vel: [f64; 3],
    yaw: f32,
    pitch: f32,
    on_ground: bool,
    sprinting: bool,
    sneaking: bool,
    hurt_ticks: u8,
    knockback_ticks: u8,
}

struct Bot {
    id: u32,
    pos: [f64; 3],
    vel: [f64; 3],
    hurt_ticks: u8,
    attack_cooldown: u8,
    dir: f64,
}

struct Clicks {
    samples: [u64; 40],
    count: usize,
    cursor: usize,
}

struct Environment {
    time_of_day: u64,
    weather: WeatherState,
    frozen: bool,
    render_distance: u8,
}

struct ServerState {
    config: SandboxConfig,
    template: ArenaGrid,
    live: ArenaGrid,
    player: Body,
    bots: Vec<Bot>,
    kit: KitPreset,
    hotbar: [u16; 9],
    env: Environment,
    clicks: Clicks,
    tick: u64,
    hits: u64,
    combo: u32,
    last_hit_tick: u64,
    sprint: SprintTracker,
    last_sprint: SprintHit,
    scratch: Vec<mako_physics::Aabb>,
    sent: [[bool; 9]; 9],
    tx: Sender<ClientMessage>,
}

pub struct IntegratedServerHandle {
    outbound: Sender<LocalMessage>,
    inbound: Receiver<ClientMessage>,
    thread: Option<JoinHandle<()>>,
}

impl IntegratedServerHandle {
    pub fn prewarm_arena(config: &SandboxConfig) -> Arc<PrewarmedArena> {
        PrewarmedArena::bake(config).unwrap_or_else(|_| PrewarmedArena::live_only(config))
    }

    pub fn spawn(config: SandboxConfig) -> Result<Self, ServerError> {
        let arena = Self::prewarm_arena(&config);
        Self::spawn_with(config, arena)
    }

    pub fn spawn_with(
        config: SandboxConfig,
        arena: Arc<PrewarmedArena>,
    ) -> Result<Self, ServerError> {
        let (outbound, from_client) = crossbeam_channel::unbounded();
        let (to_client, inbound) = crossbeam_channel::unbounded();
        let thread = std::thread::Builder::new()
            .name("mako-integrated-server".into())
            .spawn(move || thread_main(from_client, to_client, config, arena))
            .map_err(ServerError::Spawn)?;
        Ok(Self {
            outbound,
            inbound,
            thread: Some(thread),
        })
    }

    pub fn send(&self, message: LocalMessage) -> Result<(), ServerError> {
        self.outbound
            .send(message)
            .map_err(|_| ServerError::Disconnected)
    }

    pub fn try_recv(&self) -> Result<Option<ClientMessage>, ServerError> {
        match self.inbound.try_recv() {
            Ok(message) => Ok(Some(message)),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(ServerError::Disconnected),
        }
    }

    pub fn recv_timeout(&self, timeout: Duration) -> Result<ClientMessage, ServerError> {
        match self.inbound.recv_timeout(timeout) {
            Ok(message) => Ok(message),
            Err(RecvTimeoutError::Timeout) => Err(ServerError::Timeout),
            Err(RecvTimeoutError::Disconnected) => Err(ServerError::Disconnected),
        }
    }

    pub fn shutdown(mut self) -> Result<(), ServerError> {
        self.outbound
            .send(LocalMessage::Shutdown)
            .map_err(|_| ServerError::Disconnected)?;
        if let Some(thread) = self.thread.take() {
            thread.join().map_err(|_| ServerError::Join)?;
        }
        Ok(())
    }
}

impl Drop for IntegratedServerHandle {
    fn drop(&mut self) {
        let _ = self.outbound.send(LocalMessage::Shutdown);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn thread_main(
    rx: Receiver<LocalMessage>,
    tx: Sender<ClientMessage>,
    config: SandboxConfig,
    arena: Arc<PrewarmedArena>,
) {
    let started = Instant::now();
    let mut state = ServerState::new(config, arena, tx);
    if !state.announce(started) {
        return;
    }
    let mut next = Instant::now() + TICK;
    loop {
        let now = Instant::now();
        if now >= next {
            if !state.tick() {
                break;
            }
            let late = now.saturating_duration_since(next);
            if late > Duration::from_millis(250) {
                next = now + TICK;
            } else {
                next += TICK;
            }
            continue;
        }
        match rx.recv_timeout(next.saturating_duration_since(now)) {
            Ok(message) => {
                if !state.handle(message) {
                    break;
                }
                while let Ok(extra) = rx.try_recv() {
                    if !state.handle(extra) {
                        return;
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}

impl ServerState {
    fn new(config: SandboxConfig, arena: Arc<PrewarmedArena>, tx: Sender<ClientMessage>) -> Self {
        let template = arena.template().clone();
        let live = template.clone();
        let bot_count = config.bot_count();
        let mut bots = Vec::with_capacity(usize::from(bot_count));
        for index in 0..bot_count {
            bots.push(Bot::at(index));
        }
        Self {
            kit: config.kit,
            hotbar: kit_hotbar(config.kit),
            env: Environment {
                time_of_day: 6000,
                weather: WeatherState::Clear,
                frozen: false,
                render_distance: config.render_distance,
            },
            config,
            template,
            live,
            player: Body {
                pos: SPAWN_POS,
                vel: [0.0, 0.0, 0.0],
                yaw: 0.0,
                pitch: 0.0,
                on_ground: true,
                sprinting: false,
                sneaking: false,
                hurt_ticks: 0,
                knockback_ticks: 0,
            },
            bots,
            clicks: Clicks {
                samples: [0; 40],
                count: 0,
                cursor: 0,
            },
            tick: 0,
            hits: 0,
            combo: 0,
            last_hit_tick: 0,
            sprint: SprintTracker::default(),
            last_sprint: SprintHit {
                active: false,
                reset: false,
            },
            scratch: Vec::with_capacity(128),
            sent: [[false; 9]; 9],
            tx,
        }
    }

    fn announce(&mut self, started: Instant) -> bool {
        if !self.send_visible_chunks() {
            return false;
        }
        let load_time_us = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
        self.tx
            .send(ClientMessage::ArenaReady {
                spawn_pos: SPAWN_POS,
                load_time_us,
            })
            .is_ok()
    }

    fn handle(&mut self, message: LocalMessage) -> bool {
        match message {
            LocalMessage::PlayerInput(input) => self.apply_input(input),
            LocalMessage::BlockAction {
                action,
                pos,
                face,
                held_slot,
            } => self.block_action(action, pos, face, held_slot),
            LocalMessage::AttackEntity {
                entity_id,
                client_reach,
            } => self.attack(entity_id, client_reach),
            LocalMessage::SelectKit(kit) => {
                self.kit = kit;
                self.hotbar = kit_hotbar(kit);
                true
            }
            LocalMessage::SetEnvironment(control) => self.set_environment(control),
            LocalMessage::ResetArena => self.reset_arena(),
            LocalMessage::Shutdown => false,
        }
    }

    fn apply_input(&mut self, input: PlayerInput) -> bool {
        if self.env.frozen {
            self.player.yaw = input.yaw;
            self.player.pitch = input.pitch;
            return true;
        }
        self.last_sprint = self.sprint.observe(input.sprinting);
        self.player.yaw = input.yaw;
        self.player.pitch = input.pitch;
        self.player.sneaking = input.sneaking;
        self.player.sprinting = self.last_sprint.active;
        if input.pos[1] < 0.0 {
            return self.respawn();
        }
        let height = body_height(self.modern(), input.sneaking);
        let feet = self.player.pos;
        let delta_pos = [
            input.pos[0] - feet[0],
            input.pos[1] - feet[1],
            input.pos[2] - feet[2],
        ];
        let use_pos = delta_pos.iter().map(|part| part.abs()).sum::<f64>() > 1.0e-6;
        let far = delta_pos.iter().map(|part| part.abs()).fold(0.0, f64::max) > 8.0;
        if use_pos && far && !overlaps_blocks(&self.live, body_box(input.pos, height)) {
            self.player.pos = input.pos;
            self.player.vel = input.vel;
            self.player.on_ground = input.on_ground;
            self.try_pad();
            return true;
        }
        let scale = sprint_horizontal_scale(self.last_sprint.active);
        let delta = if use_pos {
            delta_pos
        } else {
            [input.vel[0] * scale, input.vel[1], input.vel[2] * scale]
        };
        let result = move_body(
            &self.live,
            &mut self.scratch,
            MoveQuery {
                feet,
                height,
                delta,
                on_ground: input.on_ground,
                sneaking: input.sneaking,
                step_height: STEP_HEIGHT,
            },
        );
        self.player.pos = result.pos;
        self.player.on_ground = result.on_ground;
        self.player.vel = [
            if result.collided_x {
                0.0
            } else if use_pos {
                delta[0]
            } else {
                input.vel[0] * scale
            },
            if result.collided_y { 0.0 } else { input.vel[1] },
            if result.collided_z {
                0.0
            } else if use_pos {
                delta[2]
            } else {
                input.vel[2] * scale
            },
        ];
        self.try_pad();
        if self.player.pos[1] < 0.0 {
            self.respawn()
        } else {
            true
        }
    }

    fn block_action(
        &mut self,
        action: BlockActionKind,
        pos: BlockPos,
        face: u8,
        held_slot: u8,
    ) -> bool {
        match action {
            BlockActionKind::Interact => true,
            BlockActionKind::Break => {
                let current = self.live.block(pos.x, pos.y, pos.z);
                if state_id(current) == BEDROCK || current == 0 {
                    return true;
                }
                self.write_block(pos, 0)
            }
            BlockActionKind::Place => {
                let (ox, oy, oz) = face_offset(face);
                let target = BlockPos {
                    x: pos.x + ox,
                    y: pos.y + oy,
                    z: pos.z + oz,
                };
                let Some(state) = placeable(self.slot_item(held_slot)) else {
                    return true;
                };
                if self.live.block(target.x, target.y, target.z) != 0 {
                    return true;
                }
                self.write_block(target, state)
            }
        }
    }

    fn attack(&mut self, entity_id: u32, client_reach: f32) -> bool {
        self.record_click();
        let Some(index) = self.bots.iter().position(|bot| bot.id == entity_id) else {
            self.combo = 0;
            return true;
        };
        let eye = eye_position(
            self.player.pos,
            eye_height(self.modern(), self.player.sneaking),
        );
        let bot_pos = self.bots[index].pos;
        let bot_vel = self.bots[index].vel;
        let border = if self.modern() { 0.0 } else { PICK_BORDER };
        let target = body_box(bot_pos, STAND_HEIGHT).expand(border, border, border);
        let reach = reach_to_box(eye, target);
        let limit = f64::from(client_reach).clamp(0.0, VANILLA_REACH);
        if reach > limit + 1.0e-4 {
            self.combo = 0;
            return self.emit_stats(
                entity_id,
                reach,
                [0.0, 0.0, 0.0],
                false,
                self.bots[index].hurt_ticks,
            );
        }
        if self.bots[index].hurt_ticks > 0 {
            return self.emit_stats(
                entity_id,
                reach,
                [0.0, 0.0, 0.0],
                false,
                self.bots[index].hurt_ticks,
            );
        }
        let charge =
            cooldown_progress(self.tick.saturating_sub(self.last_hit_tick), self.hits == 0);
        let sprint_hit = self.last_sprint.active;
        let sprint_reset = self.last_sprint.reset;
        let (velocity, impulse) = match self.config.protocol {
            ProtocolVersion::V1_8_9 => knockback_189(
                bot_vel,
                bot_pos,
                self.player.pos,
                self.player.yaw,
                sprint_hit,
            ),
            ProtocolVersion::V1_21_11 => knockback_121(
                bot_vel,
                bot_pos,
                self.player.pos,
                self.player.yaw,
                ModernHit {
                    on_ground: true,
                    sprint_hit,
                    cooldown: charge,
                    resistance: 0.0,
                },
            ),
        };
        self.bots[index].vel = velocity;
        self.bots[index].hurt_ticks = HURT_TICKS;
        if sprint_hit {
            self.sprint.consume_sprint_hit();
            self.player.sprinting = false;
            self.last_sprint.active = false;
        }
        self.combo = self.combo.saturating_add(1);
        self.hits = self.hits.saturating_add(1);
        self.last_hit_tick = self.tick;
        self.emit_stats(entity_id, reach, impulse, sprint_reset, HURT_TICKS)
    }

    fn set_environment(&mut self, control: EnvironmentControl) -> bool {
        match control {
            EnvironmentControl::TimeOfDay(time) => self.env.time_of_day = time,
            EnvironmentControl::Weather(weather) => self.env.weather = weather,
            EnvironmentControl::TickFreeze(frozen) => self.env.frozen = frozen,
            EnvironmentControl::RenderDistance(distance) => {
                self.env.render_distance = distance;
                return self.send_visible_chunks();
            }
        }
        true
    }

    fn reset_arena(&mut self) -> bool {
        self.player.pos = SPAWN_POS;
        self.player.vel = [0.0, 0.0, 0.0];
        self.player.on_ground = true;
        self.player.knockback_ticks = 0;
        self.player.hurt_ticks = 0;
        self.combo = 0;
        let count = self.config.bot_count();
        self.bots.clear();
        for index in 0..count {
            self.bots.push(Bot::at(index));
        }
        let restored = self.live.restore_from(&self.template);
        if !self.teleport(SPAWN_POS) {
            return false;
        }
        for chunk in restored {
            let cx = chunk.cx();
            let cz = chunk.cz();
            if self
                .tx
                .send(ClientMessage::DirectChunkLoad { cx, cz, chunk })
                .is_err()
            {
                return false;
            }
        }
        true
    }

    fn tick(&mut self) -> bool {
        self.tick = self.tick.saturating_add(1);
        if self.env.frozen {
            return true;
        }
        self.advance_clock();
        self.decay_hurt();
        if !self.integrate_player() || !self.tick_bots() {
            return false;
        }
        self.try_pad();
        if self.player.pos[1] < 0.0 {
            self.respawn()
        } else {
            true
        }
    }

    fn integrate_player(&mut self) -> bool {
        let moving = self.player.knockback_ticks > 0 || !self.player.on_ground;
        if !moving {
            return true;
        }
        if self.player.knockback_ticks > 0 {
            self.player.knockback_ticks -= 1;
        } else {
            self.player.vel[1] = (self.player.vel[1] - 0.08) * 0.9800000190734863;
        }
        let feet = self.player.pos;
        let delta = self.player.vel;
        let height = body_height(self.modern(), self.player.sneaking);
        let on_ground = self.player.on_ground;
        let sneaking = self.player.sneaking;
        let result = move_body(
            &self.live,
            &mut self.scratch,
            MoveQuery {
                feet,
                height,
                delta,
                on_ground,
                sneaking,
                step_height: STEP_HEIGHT,
            },
        );
        self.player.pos = result.pos;
        self.player.on_ground = result.on_ground;
        if result.collided_x {
            self.player.vel[0] = 0.0;
        } else {
            self.player.vel[0] *= 0.91;
        }
        if result.collided_y {
            self.player.vel[1] = 0.0;
        }
        if result.collided_z {
            self.player.vel[2] = 0.0;
        } else {
            self.player.vel[2] *= 0.91;
        }
        true
    }

    fn tick_bots(&mut self) -> bool {
        let speed = self.bot_speed();
        let mode = self.config.bot_mode;
        let player_pos = self.player.pos;
        let player_hurt = self.player.hurt_ticks;
        let height = body_height(self.modern(), self.player.sneaking);
        let mut pending = None;
        for (index, bot) in self.bots.iter_mut().enumerate() {
            if bot.hurt_ticks > 0 {
                bot.pos[0] += bot.vel[0];
                bot.pos[1] += bot.vel[1];
                bot.pos[2] += bot.vel[2];
                bot.vel[0] *= 0.91;
                bot.vel[2] *= 0.91;
                bot.vel[1] = (bot.vel[1] - 0.08) * 0.9800000190734863;
            }
            if mode != BotMode::Idle {
                bot.pos[0] += bot.dir * speed;
            }
            if bot.pos[0] < -38.5 || bot.pos[0] > -26.5 {
                bot.dir = -bot.dir;
                bot.pos[0] = bot.pos[0].clamp(-38.5, -26.5);
            }
            if bot.pos[1] < 49.0 {
                bot.pos[1] = 49.0;
                bot.vel[1] = 0.0;
            }
            if mode == BotMode::CounterHit
                && bot.attack_cooldown == 0
                && player_hurt == 0
                && pending.is_none()
            {
                let reach = reach_to_box(
                    eye_position(bot.pos, STAND_EYE),
                    body_box(player_pos, height),
                );
                if reach <= VANILLA_REACH {
                    pending = Some((index, bot.pos, reach));
                }
            }
        }
        let hit = if let Some((index, bot_pos, reach)) = pending {
            self.apply_bot_hit(index, bot_pos, reach)
        } else {
            true
        };
        hit && self.emit_bots()
    }

    fn emit_bots(&self) -> bool {
        for bot in &self.bots {
            let yaw = if bot.dir >= 0.0 { -90.0 } else { 90.0 };
            if self
                .tx
                .send(ClientMessage::EntitySnapshot {
                    entity_id: bot.id,
                    pos: bot.pos,
                    yaw,
                    hurt_flash_ticks: bot.hurt_ticks,
                })
                .is_err()
            {
                return false;
            }
        }
        true
    }

    fn apply_bot_hit(&mut self, index: usize, bot_pos: [f64; 3], reach: f64) -> bool {
        let yaw = yaw_towards(bot_pos, self.player.pos);
        let (velocity, impulse) = match self.config.protocol {
            ProtocolVersion::V1_8_9 => {
                knockback_189(self.player.vel, self.player.pos, bot_pos, yaw, false)
            }
            ProtocolVersion::V1_21_11 => knockback_121(
                self.player.vel,
                self.player.pos,
                bot_pos,
                yaw,
                ModernHit {
                    on_ground: self.player.on_ground,
                    sprint_hit: false,
                    cooldown: 1.0,
                    resistance: 0.0,
                },
            ),
        };
        self.player.vel = velocity;
        self.player.hurt_ticks = HURT_TICKS;
        self.player.knockback_ticks = 8;
        if let Some(bot) = self.bots.get_mut(index) {
            bot.attack_cooldown = HURT_TICKS;
        }
        self.emit_stats(0, reach, impulse, false, HURT_TICKS)
    }

    fn write_block(&mut self, pos: BlockPos, state: u16) -> bool {
        if !self.live.set_block(pos.x, pos.y, pos.z, state) {
            return true;
        }
        self.tx
            .send(ClientMessage::DirectBlockDelta {
                pos,
                new_state: state,
            })
            .is_ok()
    }

    fn respawn(&mut self) -> bool {
        self.player.pos = SPAWN_POS;
        self.player.vel = [0.0, 0.0, 0.0];
        self.player.on_ground = true;
        self.player.knockback_ticks = 0;
        self.teleport(SPAWN_POS)
    }

    fn teleport(&self, pos: [f64; 3]) -> bool {
        self.tx
            .send(ClientMessage::PlayerTeleport {
                pos,
                yaw: self.player.yaw,
                pitch: self.player.pitch,
            })
            .is_ok()
    }

    fn try_pad(&mut self) {
        let x = floor_double(self.player.pos[0]);
        let y = floor_double(self.player.pos[1] - 0.05);
        let z = floor_double(self.player.pos[2]);
        let state = self.live.block(x, y, z);
        if state_id(state) != WOOL {
            return;
        }
        let Some(kit) = kit_from_wool(state_meta(state)) else {
            return;
        };
        if self.kit != kit {
            self.kit = kit;
            self.hotbar = kit_hotbar(kit);
        }
    }

    fn record_click(&mut self) {
        self.clicks.samples[self.clicks.cursor] = self.tick;
        self.clicks.cursor = (self.clicks.cursor + 1) % self.clicks.samples.len();
        if self.clicks.count < self.clicks.samples.len() {
            self.clicks.count += 1;
        }
    }

    fn cps(&self) -> f32 {
        let mut hits = 0u32;
        for index in 0..self.clicks.count {
            if self.tick.saturating_sub(self.clicks.samples[index]) <= 20 {
                hits += 1;
            }
        }
        hits as f32
    }

    fn emit_stats(
        &self,
        entity_id: u32,
        reach: f64,
        knockback: [f64; 3],
        sprint_reset: bool,
        hurt_flash_ticks: u8,
    ) -> bool {
        self.tx
            .send(ClientMessage::EntityTelemetry(BotCombatStats {
                entity_id,
                reach: reach as f32,
                cps: self.cps(),
                combo: self.combo,
                knockback,
                hurt_flash_ticks,
                sprint_reset,
            }))
            .is_ok()
    }

    fn send_visible_chunks(&mut self) -> bool {
        let mut cz = ARENA_ORIGIN;
        while cz < ARENA_ORIGIN + 9 {
            let mut cx = ARENA_ORIGIN;
            while cx < ARENA_ORIGIN + 9 {
                if self.in_view(cx, cz) && !self.send_chunk(cx, cz) {
                    return false;
                }
                cx += 1;
            }
            cz += 1;
        }
        true
    }

    fn send_chunk(&mut self, cx: i32, cz: i32) -> bool {
        let Some((ix, iz)) = grid_slot(cx, cz) else {
            return true;
        };
        if self.sent[iz][ix] {
            return true;
        }
        self.sent[iz][ix] = true;
        let Some(chunk) = self.live.chunk(cx, cz) else {
            return true;
        };
        self.tx
            .send(ClientMessage::DirectChunkLoad { cx, cz, chunk })
            .is_ok()
    }

    fn in_view(&self, cx: i32, cz: i32) -> bool {
        cx.unsigned_abs().max(cz.unsigned_abs()) <= u32::from(self.env.render_distance)
    }

    fn slot_item(&self, slot: u8) -> u16 {
        self.hotbar[usize::from(slot.min(8))]
    }

    fn modern(&self) -> bool {
        self.config.protocol == ProtocolVersion::V1_21_11
    }

    fn advance_clock(&mut self) {
        let step = match self.env.weather {
            WeatherState::Thunder => 2,
            WeatherState::Clear | WeatherState::Rain => 1,
        };
        self.env.time_of_day = self.env.time_of_day.wrapping_add(step);
    }

    fn decay_hurt(&mut self) {
        if self.player.hurt_ticks > 0 {
            self.player.hurt_ticks -= 1;
        }
        for bot in &mut self.bots {
            if bot.hurt_ticks > 0 {
                bot.hurt_ticks -= 1;
            }
            if bot.attack_cooldown > 0 {
                bot.attack_cooldown -= 1;
            }
        }
    }

    fn bot_speed(&self) -> f64 {
        let day = (self.env.time_of_day % 24000) as f64 / 24000.0;
        let daylight = if day < 0.5 { 1.0 } else { 0.85 };
        let weather = match self.env.weather {
            WeatherState::Clear => 1.0,
            WeatherState::Rain => 0.9,
            WeatherState::Thunder => 1.1,
        };
        0.12 * daylight * weather
    }
}

impl Bot {
    fn at(index: u8) -> Self {
        let pos = match index {
            0 => PIT_CENTER,
            1 => [-30.5, 49.0, -32.5],
            _ => [-34.5, 49.0, -32.5],
        };
        Self {
            id: u32::from(index) + 1,
            pos,
            vel: [0.0, 0.0, 0.0],
            hurt_ticks: 0,
            attack_cooldown: 0,
            dir: if index.is_multiple_of(2) { 1.0 } else { -1.0 },
        }
    }
}

fn grid_slot(cx: i32, cz: i32) -> Option<(usize, usize)> {
    if cx < ARENA_ORIGIN || cz < ARENA_ORIGIN {
        return None;
    }
    let ix = (cx - ARENA_ORIGIN) as usize;
    let iz = (cz - ARENA_ORIGIN) as usize;
    if ix < 9 && iz < 9 {
        Some((ix, iz))
    } else {
        None
    }
}

fn face_offset(face: u8) -> (i32, i32, i32) {
    match face {
        0 => (0, -1, 0),
        1 => (0, 1, 0),
        2 => (0, 0, -1),
        3 => (0, 0, 1),
        4 => (-1, 0, 0),
        _ => (1, 0, 0),
    }
}

fn yaw_towards(from: [f64; 3], to: [f64; 3]) -> f32 {
    let dx = (to[0] - from[0]) as f32;
    let dz = (to[2] - from[2]) as f32;
    dz.atan2(-dx).to_degrees()
}
