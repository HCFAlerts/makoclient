use std::time::{Duration, Instant};

use anyhow::Result;
use glam::Vec3;
use mako_render::{Camera, mesh_sections};
use mako_world::World;

use crate::net::{NetSession, Target};

pub fn run(target: &Target, seconds: u64) -> Result<()> {
    let mut world = World::new();
    let mut camera = Camera::new(Vec3::ZERO, 0.0, 0.0);
    let mut net = NetSession::connect(target)?;
    let deadline = Instant::now() + Duration::from_secs(seconds);
    let mut sections = 0usize;
    let mut quads = 0usize;
    let mut mesh_time = Duration::ZERO;
    while Instant::now() < deadline {
        let changes = net.poll(&mut world, &mut camera)?;
        if !changes.dirty.is_empty() {
            let start = Instant::now();
            let meshes = mesh_sections(&world, &changes.dirty);
            mesh_time += start.elapsed();
            sections += meshes.len();
            quads += meshes.iter().map(|(_, m)| m.quad_count()).sum::<usize>();
        }
        net.send_movement(&camera)?;
        std::thread::sleep(Duration::from_millis(5));
    }
    let stats = net.stats();
    println!(
        "headless ok: {} chunks loaded, {} unloaded, {} block changes, {} teleports",
        stats.chunks_loaded, stats.chunks_unloaded, stats.block_changes, stats.teleports
    );
    println!(
        "meshed {sections} sections ({quads} quads) in {:.1} ms, {:.1} us per section",
        mesh_time.as_secs_f64() * 1e3,
        mesh_time.as_secs_f64() * 1e6 / sections.max(1) as f64
    );
    println!(
        "player at {:.2} {:.2} {:.2}",
        camera.position.x, camera.position.y, camera.position.z
    );
    Ok(())
}
