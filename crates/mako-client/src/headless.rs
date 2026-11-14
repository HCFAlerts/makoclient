use std::time::{Duration, Instant};

use anyhow::Result;
use mako_render::mesh_sections;
use mako_world::World;

use crate::bot::{Scenario, Summary};
use crate::demo::{SPAWN, demo_world};
use crate::net::{NetSession, Target};
use crate::sim::Sim;

const TICK: Duration = Duration::from_millis(50);

pub struct Config<'a> {
    pub target: Option<&'a Target>,
    pub seconds: u64,
    pub scenario: Scenario,
    pub scenario_name: &'a str,
}

pub fn run(config: &Config) -> Result<()> {
    let mut world = World::new();
    let mut net = config.target.map(NetSession::connect).transpose()?;
    let mut sim = Sim::new();
    if net.is_none() {
        world = demo_world();
        sim.spawn(SPAWN.0, SPAWN.1, SPAWN.2, SPAWN.3, SPAWN.4);
    }
    let deadline = Instant::now() + Duration::from_secs(config.seconds);
    let mut next_tick = Instant::now();
    let mut tick_number = 0u64;
    let mut summary = Summary::default();
    let mut sections = 0usize;
    let mut quads = 0usize;
    let mut mesh_time = Duration::ZERO;
    while Instant::now() < deadline {
        if let Some(net) = &mut net {
            let changes = net.poll(&mut world)?;
            if changes.respawned {
                sim.deactivate();
            }
            if let Some(gamemode) = changes.gamemode {
                sim.set_gamemode(gamemode);
            }
            if let Some((flags, fly_speed, walk_speed)) = changes.abilities {
                sim.set_abilities(flags, fly_speed, walk_speed);
            }
            if let Some(food) = changes.food {
                sim.player.food_level = food;
            }
            for update in &changes.player {
                sim.apply(update);
            }
            if !changes.dirty.is_empty() {
                let start = Instant::now();
                let meshes = mesh_sections(&world, &changes.dirty);
                mesh_time += start.elapsed();
                sections += meshes.len();
                quads += meshes.iter().map(|(_, m)| m.quad_count()).sum::<usize>();
            }
        }
        let now = Instant::now();
        if now >= next_tick {
            next_tick += TICK;
            if next_tick < now {
                next_tick = now + TICK;
            }
            let input = config.scenario.input(tick_number, &mut sim.player);
            let before = (sim.player.x, sim.player.z);
            if let Some(output) = sim.tick(&world, &input) {
                if let Some(net) = &mut net {
                    if config.scenario.swings(tick_number) {
                        net.send_swing()?;
                    }
                    net.send_tick(&output, &sim.player.abilities)?;
                }
                summary.record(&sim.player, &output, before);
                tick_number += 1;
            }
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    if let Some(net) = &net {
        let stats = net.stats();
        println!(
            "headless ok: {} chunks loaded, {} unloaded, {} block changes, {} teleports",
            stats.chunks_loaded, stats.chunks_unloaded, stats.block_changes, stats.teleports
        );
        println!(
            "entities: {} tracked, {} players listed, {} knockbacks, {} explosions",
            world.entities.len(),
            world.players.len(),
            stats.knockbacks,
            stats.explosions
        );
        println!(
            "meshed {sections} sections ({quads} quads) in {:.1} ms, {:.1} us per section",
            mesh_time.as_secs_f64() * 1e3,
            mesh_time.as_secs_f64() * 1e6 / sections.max(1) as f64
        );
    } else {
        println!("headless ok: offline demo world");
    }
    summary.print(config.scenario_name, &sim.player);
    Ok(())
}
