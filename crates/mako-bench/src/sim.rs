use std::hint::black_box;
use std::time::Instant;

use mako_physics::{Input, Player, Target, entity_box, pick};
use mako_world::World;
use serde_json::{Value, json};

const TICKS: usize = 20_000;
const PICKS: usize = 20_000;
const ENTITIES: usize = 100;
const RESET_EVERY: usize = 400;

fn spawn_height(x: i32, z: i32) -> f64 {
    f64::from(crate::terrain::height(x, z).max(64) + 2)
}

fn walking_ticks(world: &World, radius: i32) -> f64 {
    let ring = f64::from(radius) * 16.0 * 0.5;
    let mut player = Player::new(ring, spawn_height(ring as i32, 0), 0.0, 90.0, 0.0);
    let input = Input {
        forward: true,
        sprint: true,
        ..Input::default()
    };
    let start = Instant::now();
    for tick in 0..TICKS {
        if tick % RESET_EVERY == 0 {
            let t = (tick / RESET_EVERY) as f64 * 0.7;
            let (x, z) = (ring * t.cos(), ring * t.sin());
            player.set_position(x, spawn_height(x as i32, z as i32), z);
            player.set_rotation(t as f32 * 57.3 + 90.0, 0.0);
        }
        let jump = tick % 40 == 0;
        black_box(player.tick(world, &Input { jump, ..input }));
    }
    TICKS as f64 / start.elapsed().as_secs_f64()
}

fn picks(world: &World, radius: i32) -> f64 {
    let ring = f64::from(radius) * 16.0 * 0.5;
    let (cx, cz) = (ring, 0.0);
    let eye = [cx, spawn_height(cx as i32, 0) + 1.62, cz];
    let targets: Vec<Target> = (0..ENTITIES)
        .map(|i| {
            let a = i as f64 * 2.399;
            let r = 2.0 + (i % 10) as f64 * 1.5;
            let (x, y, z) = (cx + r * a.cos(), eye[1] - 1.62, cz + r * a.sin());
            Target {
                id: i as i32,
                origin: [x, y, z],
                bb: entity_box(x, y, z, 0.6, 1.8),
                border: 0.1,
                player: i % 2 == 0,
                vehicle: false,
            }
        })
        .collect();
    let mut scratch = Vec::new();
    let start = Instant::now();
    for i in 0..PICKS {
        let yaw = (i % 360) as f32;
        let pitch = ((i / 360) % 40) as f32 - 20.0;
        black_box(pick(
            world,
            eye,
            yaw,
            pitch,
            false,
            targets.iter().copied(),
            &mut scratch,
        ));
    }
    PICKS as f64 / start.elapsed().as_secs_f64()
}

pub fn run(world: &World, radius: i32) -> Value {
    let ticks_per_s = walking_ticks(world, radius);
    let picks_per_s = picks(world, radius);
    json!({
        "walk_ticks": TICKS,
        "walk_ticks_per_s": ticks_per_s,
        "walk_us_per_tick": 1e6 / ticks_per_s,
        "pick_entities": ENTITIES,
        "picks": PICKS,
        "picks_per_s": picks_per_s,
        "pick_us_per_call": 1e6 / picks_per_s,
    })
}
