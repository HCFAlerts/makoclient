#![allow(clippy::expect_used)]

use std::sync::Arc;
use std::time::{Duration, Instant};

use mako_integrated_server::{
    BlockActionKind, BlockPos, BlockSink, BlockView, BotMode, ClientMessage, EnvironmentControl,
    IntegratedServerHandle, KitPreset, LocalMessage, ModernHit, MoveQuery, PIT_CENTER, PlayerInput,
    PrewarmedArena, ProtocolVersion, SPAWN_POS, STONE, SandboxConfig, ServerError, WOOL,
    attack_scale, encode_state, knockback_121, knockback_189, move_body, restore_cow, state_id,
};
use mako_world::{BlockState, Column, ColumnPos, World};

fn modern(on_ground: bool, sprint_hit: bool, cooldown: f32, resistance: f64) -> ModernHit {
    ModernHit {
        on_ground,
        sprint_hit,
        cooldown,
        resistance,
    }
}

fn assert_close(actual: [f64; 3], expected: [f64; 3]) {
    for index in 0..3 {
        let delta = (actual[index] - expected[index]).abs();
        assert!(delta < 1.0e-8, "{actual:?} != {expected:?}");
    }
}

fn input(pos: [f64; 3], sprinting: bool, sneaking: bool) -> PlayerInput {
    PlayerInput {
        pos,
        vel: [0.0, 0.0, 0.0],
        yaw: 180.0,
        pitch: 0.0,
        on_ground: true,
        sprinting,
        sneaking,
    }
}

fn wait_ready(server: &IntegratedServerHandle) -> ([f64; 3], u64) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        assert!(!left.is_zero(), "arena was not ready");
        match server.recv_timeout(left).expect("recv") {
            ClientMessage::ArenaReady {
                spawn_pos,
                load_time_us,
            } => return (spawn_pos, load_time_us),
            ClientMessage::DirectChunkLoad { .. }
            | ClientMessage::EntityTelemetry(_)
            | ClientMessage::EntitySnapshot { .. } => {}
            other => panic!("unexpected message before ready: {other:?}"),
        }
    }
}

struct FlatWorld;

impl BlockView for FlatWorld {
    fn block_at(&self, x: i32, y: i32, z: i32) -> u16 {
        if y == 64 && (0..4).contains(&x) && (0..4).contains(&z) {
            encode_state(STONE, 0)
        } else if x == 2 && y == 65 && z == 1 {
            encode_state(44, 0)
        } else if x == 2 && y == 65 && z == 2 {
            encode_state(STONE, 0)
        } else {
            0
        }
    }
}

#[test]
fn arena_decompress_and_reset_stay_under_budget() {
    let baked = PrewarmedArena::bake(&SandboxConfig::default()).expect("bake");
    assert!(!baked.compressed().is_empty());
    let started = Instant::now();
    let loaded = PrewarmedArena::load_compressed(baked.compressed()).expect("decompress");
    let decompress_us = started.elapsed().as_micros();
    assert!(decompress_us < 2_000, "decompress took {decompress_us}us");
    assert_eq!(loaded.block(0, 64, 0), baked.template().block(0, 64, 0));
    let template = baked.chunk(0, 0).expect("spawn chunk");
    let mut live = Arc::clone(&template);
    {
        let chunk = Arc::make_mut(&mut live);
        assert!(chunk.set(0, 65, 0, encode_state(WOOL, 0)));
    }
    assert!(!Arc::ptr_eq(&template, &live));
    let started = Instant::now();
    restore_cow(&template, &mut live);
    let reset_us = started.elapsed().as_micros();
    assert!(reset_us < 1_000, "reset took {reset_us}us");
    assert_eq!(live.get(0, 65, 0), template.get(0, 65, 0));
    assert_eq!(template.get(0, 64, 0), encode_state(STONE, 0));
}

#[test]
fn chunk_arcs_are_shared_and_deltas_follow_edits() {
    let config = SandboxConfig::default();
    let prewarmed = IntegratedServerHandle::prewarm_arena(&config);
    let original = prewarmed.chunk(0, 0).expect("chunk");
    let server = IntegratedServerHandle::spawn_with(config, Arc::clone(&prewarmed)).expect("spawn");
    let mut shared = None;
    let mut load_us = None;
    let deadline = Instant::now() + Duration::from_secs(5);
    while shared.is_none() || load_us.is_none() {
        let left = deadline.saturating_duration_since(Instant::now());
        assert!(!left.is_zero(), "missing spawn chunk");
        match server.recv_timeout(left).expect("boot") {
            ClientMessage::DirectChunkLoad { cx, cz, chunk } if cx == 0 && cz == 0 => {
                assert!(Arc::ptr_eq(&chunk, &original));
                shared = Some(chunk);
            }
            ClientMessage::DirectChunkLoad { .. }
            | ClientMessage::EntityTelemetry(_)
            | ClientMessage::EntitySnapshot { .. } => {}
            ClientMessage::ArenaReady { load_time_us, .. } => load_us = Some(load_time_us),
            other => panic!("unexpected boot message: {other:?}"),
        }
    }
    let load_us = load_us.expect("ready");
    assert!(load_us < 16_000, "world entry took {load_us}us");
    server
        .send(LocalMessage::SelectKit(KitPreset::Bridging))
        .expect("kit");
    server
        .send(LocalMessage::BlockAction {
            action: BlockActionKind::Place,
            pos: BlockPos { x: 2, y: 64, z: 2 },
            face: 1,
            held_slot: 0,
        })
        .expect("place");
    let delta = next_delta(&server);
    assert_eq!(delta.0, BlockPos { x: 2, y: 65, z: 2 });
    assert_eq!(state_id(delta.1), WOOL);
    assert_eq!(original.get(2, 65, 2), 0);
    server.send(LocalMessage::ResetArena).expect("reset");
    let restored = next_chunk(&server, 0, 0);
    assert_eq!(restored.get(2, 65, 2), 0);
    assert!(Arc::ptr_eq(&restored, &original));
    server.shutdown().expect("shutdown");
}

#[test]
fn knockback_and_collision_match_each_version() {
    let victim = [0.0, 64.0, 0.0];
    let attacker = [0.0, 64.0, -1.0];
    let still = [0.0, 0.0, 0.0];
    let (vel_189, impulse_189) = knockback_189(still, victim, attacker, 0.0, true);
    assert_close(vel_189, [0.0, 0.4, 0.65]);
    assert_close(impulse_189, vel_189);
    let (plain_189, _) = knockback_189(still, victim, attacker, 0.0, false);
    assert_close(plain_189, [0.0, 0.4, 0.4]);
    let (vel_121, _) = knockback_121(still, victim, attacker, 0.0, modern(true, false, 1.0, 0.0));
    assert_close(vel_121, [0.0, 0.4, 0.4]);
    let (resist, _) = knockback_121(still, victim, attacker, 0.0, modern(true, false, 1.0, 0.5));
    assert_close(resist, [0.0, 0.2, 0.2]);
    let (sprint_121, _) = knockback_121(still, victim, attacker, 0.0, modern(true, true, 1.0, 0.0));
    assert_close(sprint_121, [0.0, 0.4, 0.7]);
    let (weak_121, _) = knockback_121(still, victim, attacker, 0.0, modern(true, true, 0.5, 0.0));
    assert_close(weak_121, vel_121);
    assert!((attack_scale(ProtocolVersion::V1_8_9, 0.25) - 1.0).abs() < 1.0e-6);
    let partial = attack_scale(ProtocolVersion::V1_21_11, 0.5);
    assert!((partial - 0.4).abs() < 1.0e-6);

    let mut scratch = Vec::new();
    let world = FlatWorld;
    let landed = move_body(
        &world,
        &mut scratch,
        MoveQuery {
            feet: [0.5, 70.0, 0.5],
            height: 1.8,
            delta: [0.0, -10.0, 0.0],
            on_ground: false,
            sneaking: false,
            step_height: 0.6,
        },
    );
    assert!(landed.on_ground, "{landed:?}");
    assert!((landed.pos[1] - 65.0).abs() < 1.0e-6, "{landed:?}");

    let wall = move_body(
        &world,
        &mut scratch,
        MoveQuery {
            feet: [0.5, 65.0, 2.5],
            height: 1.8,
            delta: [2.0, 0.0, 0.0],
            on_ground: true,
            sneaking: false,
            step_height: 0.6,
        },
    );
    assert!(wall.collided_x, "{wall:?}");
    assert!(wall.pos[0] < 1.75, "{wall:?}");
    assert!(wall.pos[0] > 1.6, "{wall:?}");

    let step = move_body(
        &world,
        &mut scratch,
        MoveQuery {
            feet: [0.5, 65.0, 1.5],
            height: 1.8,
            delta: [2.0, 0.0, 0.0],
            on_ground: true,
            sneaking: false,
            step_height: 0.6,
        },
    );
    assert!(step.pos[0] > 1.9, "{step:?}");
    assert!(step.pos[1] > 65.4, "{step:?}");

    let sneak = move_body(
        &world,
        &mut scratch,
        MoveQuery {
            feet: [0.5, 65.0, 0.5],
            height: 1.8,
            delta: [-1.0, 0.0, 0.0],
            on_ground: true,
            sneaking: true,
            step_height: 0.6,
        },
    );
    let walk_off = move_body(
        &world,
        &mut scratch,
        MoveQuery {
            feet: [0.5, 65.0, 0.5],
            height: 1.8,
            delta: [-1.0, 0.0, 0.0],
            on_ground: true,
            sneaking: false,
            step_height: 0.6,
        },
    );
    assert!(walk_off.pos[0] < 0.2, "{walk_off:?}");
    assert!(sneak.pos[0] > -0.35, "{sneak:?}");
    assert!(sneak.pos[0] > walk_off.pos[0], "{sneak:?} vs {walk_off:?}");
}

#[test]
fn server_reports_version_knockback_and_shuts_down() {
    let mut config = SandboxConfig {
        protocol: ProtocolVersion::V1_8_9,
        bots: 1,
        bot_mode: mako_integrated_server::BotMode::Idle,
        render_distance: 4,
        kit: KitPreset::PvPStandard,
    };
    let stats_189 = hit_once(config);
    config.protocol = ProtocolVersion::V1_21_11;
    let stats_121 = hit_once(config);
    assert!(stats_189.sprint_reset);
    assert_eq!(stats_189.hurt_flash_ticks, 10);
    assert!(stats_189.combo >= 1);
    assert!(stats_189.cps >= 1.0);
    assert!(stats_189.reach > 0.0 && stats_189.reach <= 3.0);
    assert_ne!(stats_189.knockback, stats_121.knockback);
    let again = IntegratedServerHandle::spawn(SandboxConfig::default()).expect("spawn");
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        again.shutdown().expect("shutdown");
        done_tx.send(()).expect("flag");
    });
    done_rx
        .recv_timeout(Duration::from_secs(3))
        .expect("server thread exited");
    let dropped = IntegratedServerHandle::spawn(SandboxConfig::default()).expect("spawn");
    let (drop_tx, drop_rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        drop(dropped);
        drop_tx.send(()).expect("flag");
    });
    drop_rx
        .recv_timeout(Duration::from_secs(3))
        .expect("drop joined the server thread");
}

#[test]
fn shared_messages_are_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<PrewarmedArena>();
    assert_send_sync::<ClientMessage>();
    assert_send_sync::<LocalMessage>();
    assert_send_sync::<SandboxConfig>();
}

#[test]
fn chunk_export_matches_mako_world_states() {
    let baked = PrewarmedArena::bake(&SandboxConfig::default()).expect("bake");
    let chunk = baked.chunk(0, 0).expect("chunk");
    let pad = baked.chunk(-1, -1).expect("pad chunk");
    let mut world = World::new();
    world.insert_column(ColumnPos { x: 0, z: 0 }, Column::empty());
    world.insert_column(ColumnPos { x: -1, z: -1 }, Column::empty());
    struct Sink<'a>(&'a mut World);
    impl BlockSink for Sink<'_> {
        fn set_block(&mut self, pos: BlockPos, state: u16) {
            self.0.set_block(pos.x, pos.y, pos.z, BlockState(state));
        }
    }
    chunk.export_non_air(&mut Sink(&mut world));
    pad.export_non_air(&mut Sink(&mut world));
    assert_eq!(world.block(0, 64, 0), BlockState::new(STONE, 0));
    assert_eq!(world.block(-3, 64, -4).0, encode_state(WOOL, 14));
}

fn hit_once(config: SandboxConfig) -> mako_integrated_server::BotCombatStats {
    let server = IntegratedServerHandle::spawn(config).expect("spawn");
    let (spawn, _) = wait_ready(&server);
    assert_eq!(spawn, SPAWN_POS);
    server
        .send(LocalMessage::PlayerInput(input(
            [-32.5, 49.0, -30.0],
            true,
            false,
        )))
        .expect("move");
    server
        .send(LocalMessage::AttackEntity {
            entity_id: 1,
            client_reach: 3.0,
        })
        .expect("attack");
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        assert!(!left.is_zero(), "missing telemetry");
        match server.recv_timeout(left).expect("recv") {
            ClientMessage::EntityTelemetry(stats) if stats.entity_id == 1 && stats.combo > 0 => {
                server.shutdown().expect("shutdown");
                return stats;
            }
            ClientMessage::EntityTelemetry(_)
            | ClientMessage::EntitySnapshot { .. }
            | ClientMessage::DirectChunkLoad { .. }
            | ClientMessage::DirectBlockDelta { .. }
            | ClientMessage::PlayerTeleport { .. }
            | ClientMessage::ArenaReady { .. } => {}
        }
    }
}

fn strike_from(pos: [f64; 3]) -> mako_integrated_server::BotCombatStats {
    let server = IntegratedServerHandle::spawn(SandboxConfig {
        bot_mode: BotMode::Idle,
        ..SandboxConfig::default()
    })
    .expect("spawn");
    wait_ready(&server);
    server
        .send(LocalMessage::PlayerInput(input(pos, false, false)))
        .expect("move");
    server
        .send(LocalMessage::AttackEntity {
            entity_id: 1,
            client_reach: 3.0,
        })
        .expect("attack");
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        assert!(!left.is_zero(), "missing telemetry");
        if let ClientMessage::EntityTelemetry(stats) = server.recv_timeout(left).expect("recv")
            && stats.entity_id == 1
        {
            server.shutdown().expect("shutdown");
            return stats;
        }
    }
}

#[test]
fn practice_reach_counts_the_pick_border_like_the_client() {
    let bot_face = PIT_CENTER[2] + 0.3;
    let inside = strike_from([PIT_CENTER[0], PIT_CENTER[1], bot_face + 3.05]);
    assert_eq!(inside.combo, 1);
    let outside = strike_from([PIT_CENTER[0], PIT_CENTER[1], bot_face + 3.15]);
    assert_eq!(outside.combo, 0);
}

fn next_delta(server: &IntegratedServerHandle) -> (BlockPos, u16) {
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        assert!(!left.is_zero(), "missing block delta");
        match server.recv_timeout(left).expect("recv") {
            ClientMessage::DirectBlockDelta { pos, new_state } => return (pos, new_state),
            ClientMessage::DirectChunkLoad { .. }
            | ClientMessage::EntityTelemetry(_)
            | ClientMessage::EntitySnapshot { .. }
            | ClientMessage::PlayerTeleport { .. }
            | ClientMessage::ArenaReady { .. } => {}
        }
    }
}

fn next_chunk(
    server: &IntegratedServerHandle,
    cx: i32,
    cz: i32,
) -> Arc<mako_integrated_server::ChunkColumn> {
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        assert!(!left.is_zero(), "missing restored chunk");
        match server.recv_timeout(left).expect("recv") {
            ClientMessage::DirectChunkLoad {
                cx: message_x,
                cz: message_z,
                chunk,
            } if message_x == cx && message_z == cz => return chunk,
            ClientMessage::DirectChunkLoad { .. }
            | ClientMessage::DirectBlockDelta { .. }
            | ClientMessage::EntityTelemetry(_)
            | ClientMessage::EntitySnapshot { .. }
            | ClientMessage::PlayerTeleport { .. }
            | ClientMessage::ArenaReady { .. } => {}
        }
    }
}

#[test]
fn void_input_teleports_back_to_spawn() {
    let server = IntegratedServerHandle::spawn(SandboxConfig::default()).expect("spawn");
    let _ = wait_ready(&server);
    server
        .send(LocalMessage::PlayerInput(input(
            [0.5, -4.0, 0.5],
            false,
            false,
        )))
        .expect("void");
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        assert!(!left.is_zero(), "missing teleport");
        if let ClientMessage::PlayerTeleport { pos, .. } = server.recv_timeout(left).expect("recv")
        {
            assert_eq!(pos, SPAWN_POS);
            break;
        }
    }
    server
        .send(LocalMessage::SetEnvironment(
            EnvironmentControl::TickFreeze(true),
        ))
        .expect("freeze");
    server.shutdown().expect("shutdown");
    let _ = ServerError::Timeout.to_string();
}
