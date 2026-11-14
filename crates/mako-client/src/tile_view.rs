use std::time::Instant;

use mako_assets::{BlockAtlas, MinecraftDir};
use mako_render::{Renderer, StaticMesh, TileBuilder, TileVertex};
use mako_world::World;

pub struct TileView {
    started: Instant,
    builder: Option<TileBuilder>,
    mesh: StaticMesh,
    dynamic: Vec<TileVertex>,
    version: Option<(u64, usize)>,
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
            drew_dynamic: false,
        }
    }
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

    pub fn sync(&mut self, world: &World, renderer: &mut Renderer, partial: f32) {
        let Some(builder) = &self.builder else {
            return;
        };
        let ticks = self.started.elapsed().as_secs_f32() * 20.0;
        let version = (world.tiles.version(), world.tiles.len());
        if self.version != Some(version) {
            builder.build_static(world, &mut self.mesh);
            renderer.set_tiles_static(&self.mesh.opaque, &self.mesh.beams);
            self.version = Some(version);
        }
        let animated = world.tiles.animating_count() > 0
            || !self.mesh.books.is_empty()
            || !self.mesh.spawners.is_empty();
        if animated {
            builder.build_dynamic(world, &self.mesh, partial, ticks, &mut self.dynamic);
            renderer.set_tiles_dynamic(&self.dynamic);
        } else if self.drew_dynamic {
            self.dynamic.clear();
            renderer.set_tiles_dynamic(&self.dynamic);
        }
        self.drew_dynamic = animated;
    }
}
