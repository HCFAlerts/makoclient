use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use anyhow::{Context, Result};
use glam::Vec3;
use mako_render::{Camera, Renderer, mesh_sections};

use crate::app::{load_atlas, load_gui_atlas};
use crate::demo::{SPAWN, demo_world, section_positions};
use crate::font::BitmapFont;
use crate::hud::{Hud, HudInfo, gui_scale};
use crate::sim::Sim;

pub fn run(path: &Path, width: u32, height: u32) -> Result<()> {
    let atlas = load_atlas(false);
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let mut renderer = pollster::block_on(Renderer::offscreen(&instance, (width, height), &atlas))?;
    let mut hud = Hud::new(BitmapFont::from_atlas(&[]));
    if let Some((gui, icons)) = load_gui_atlas() {
        renderer.set_gui_atlas(&gui);
        hud = Hud::new(BitmapFont::from_atlas(&gui));
        hud.items = Arc::new(icons);
    }
    let world = demo_world();
    for (pos, mesh) in mesh_sections(&world, &section_positions(&world)) {
        renderer.world_mut().update_section(pos, mesh);
    }
    let mut sim = Sim::new();
    sim.spawn(SPAWN.0, SPAWN.1, SPAWN.2, SPAWN.3, SPAWN.4);
    let mut camera = Camera::new(Vec3::ZERO, 0.0, 0.0);
    sim.sync_camera(&mut camera);
    let info = HudInfo {
        health: Some(20.0),
        food: Some(20),
        experience: Some((0.35, 7)),
        survival: true,
        ..HudInfo::default()
    };
    let ui = renderer.ui_mut();
    ui.begin(width, height, gui_scale(width, height));
    hud.draw(ui, &info, &world.inventory, Instant::now());
    let image = renderer.capture(&camera)?;
    let png = mako_assets::encode_png(&image)?;
    std::fs::write(path, png).with_context(|| format!("cannot write {}", path.display()))?;
    println!("screenshot {width}x{height} saved to {}", path.display());
    Ok(())
}
