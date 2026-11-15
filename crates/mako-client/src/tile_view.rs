use std::sync::Mutex;
use std::time::{Duration, Instant};

use mako_assets::{BlockAtlas, MinecraftDir, banner_slot_origin};
use mako_render::{Renderer, StaticMesh, TileBuilder, TileVertex};
use mako_world::World;

use crate::banner_tex::BannerSlots;

const REBUILD_INTERVAL: Duration = Duration::from_millis(250);
const MOVE_REBUILD: f32 = 32.0;
const BEACON_INTERVAL: Duration = Duration::from_secs(4);

pub struct TileView {
    started: Instant,
    builder: Option<TileBuilder>,
    mesh: StaticMesh,
    dynamic: Vec<TileVertex>,
    version: Option<(u64, usize)>,
    built_at: Option<(Instant, [f32; 3])>,
    drew_dynamic: bool,
}

impl Default for TileView {
    fn default() -> Self {
        Self {
            started: Instant::now(),
            builder: None,
            mesh: StaticMesh::default(),
            dynamic: Vec::new(),
            version: None,
            built_at: None,
            drew_dynamic: false,
        }
    }
}

fn needs_rebuild(
    built: Option<(Instant, [f32; 3])>,
    changed: bool,
    now: Instant,
    eye: [f32; 3],
) -> bool {
    let Some((at, center)) = built else {
        return true;
    };
    if now.duration_since(at) < REBUILD_INTERVAL {
        return false;
    }
    let dx = eye[0] - center[0];
    let dz = eye[2] - center[2];
    changed || dx * dx + dz * dz >= MOVE_REBUILD * MOVE_REBUILD
}

impl TileView {
    pub fn load(atlas: &BlockAtlas, renderer: &Renderer) -> Self {
        let load = || -> anyhow::Result<_> {
            Ok(MinecraftDir::locate()?
                .version("1.8.9")?
                .tile_sheet(Some(atlas))?)
        };
        match load() {
            Ok(sheet) => {
                if !renderer.set_tile_sheet(&sheet.image) {
                    log::warn!("cannot upload the tile entity textures");
                    return Self::default();
                }
                Self {
                    builder: Some(TileBuilder::new(sheet)),
                    ..Self::default()
                }
            }
            Err(error) => {
                log::warn!("cannot load tile entity textures, they are not drawn: {error}");
                Self::default()
            }
        }
    }

    pub fn pump_banners(&self, slots: &Mutex<BannerSlots>, renderer: &Renderer) {
        let Some(builder) = &self.builder else {
            return;
        };
        let Ok(mut slots) = slots.lock() else {
            return;
        };
        for (key, spec) in slots.take_pending() {
            let slot = slots.claim(key);
            let uploaded = banner_slot_origin(slot)
                .zip(spec.compose(builder.sheet()))
                .is_some_and(|((x, y), image)| renderer.set_gui_region(x, y, &image));
            slots.finish(key, slot, uploaded);
        }
    }

    pub fn sync(&mut self, world: &World, renderer: &mut Renderer, partial: f32, eye: [f32; 3]) {
        let Some(builder) = &self.builder else {
            return;
        };
        let ticks = self.started.elapsed().as_secs_f32() * 20.0;
        let version = (world.tiles.version(), world.tiles.len());
        let now = Instant::now();
        let beacon_due = self.mesh.beacons > 0
            && self
                .built_at
                .is_some_and(|(at, _)| now.duration_since(at) >= BEACON_INTERVAL);
        if needs_rebuild(
            self.built_at,
            self.version != Some(version) || beacon_due,
            now,
            eye,
        ) {
            builder.build_static(world, &mut self.mesh, eye);
            renderer.set_tiles_static(&self.mesh.opaque, &self.mesh.beams);
            self.version = Some(version);
            self.built_at = Some((now, eye));
        }
        let animated = world.tiles.animating_count() > 0
            || !self.mesh.books.is_empty()
            || !self.mesh.spawners.is_empty();
        if animated {
            builder.build_dynamic(world, &self.mesh, partial, ticks, eye, &mut self.dynamic);
            renderer.set_tiles_dynamic(&self.dynamic);
        } else if self.drew_dynamic {
            self.dynamic.clear();
            renderer.set_tiles_dynamic(&self.dynamic);
        }
        self.drew_dynamic = animated;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rebuilds_are_throttled_and_follow_the_camera() {
        let start = Instant::now();
        let eye = [0.0, 64.0, 0.0];
        assert!(needs_rebuild(None, false, start, eye));
        let built = Some((start, eye));
        let soon = start + Duration::from_millis(50);
        assert!(!needs_rebuild(built, true, soon, eye));
        let later = start + Duration::from_millis(300);
        assert!(needs_rebuild(built, true, later, eye));
        assert!(!needs_rebuild(built, false, later, [5.0, 64.0, 5.0]));
        assert!(needs_rebuild(built, false, later, [40.0, 64.0, 0.0]));
    }
}
