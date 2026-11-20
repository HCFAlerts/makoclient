use mako_integrated_server::{ChunkStore, Terrain};
use mako_render::{SurfaceSample, SurfaceSource};
use mako_world::light::light_tables;
use mako_world::{BlockState, Column, Section};
use rustc_hash::FxHashMap;

use crate::saves::column_from_saved;

const WATER_IDS: [u16; 2] = [8, 9];
const PLAINS: u8 = 1;

pub struct WorldSurface {
    terrain: Terrain,
    saved: FxHashMap<(i32, i32), Box<[SurfaceSample; 256]>>,
}

impl WorldSurface {
    pub fn new(terrain: Terrain, saved: &ChunkStore) -> Self {
        let mut columns = FxHashMap::default();
        for (cx, cz) in saved.positions() {
            if let Some(chunk) = saved.get(cx, cz) {
                columns.insert((cx, cz), saved_surfaces(&column_from_saved(chunk)));
            }
        }
        Self {
            terrain,
            saved: columns,
        }
    }
}

impl SurfaceSource for WorldSurface {
    fn sample(&self, x: i32, z: i32) -> SurfaceSample {
        if let Some(column) = self.saved.get(&(x.div_euclid(16), z.div_euclid(16))) {
            return column[(z.rem_euclid(16) * 16 + x.rem_euclid(16)) as usize];
        }
        let surface = self.terrain.surface(x, z);
        SurfaceSample {
            height: surface.height,
            block: surface.block,
            data: surface.data,
            biome: surface.biome,
            water_level: surface.water_level,
        }
    }
}

fn state_at(column: &Column, lx: usize, y: i32, lz: usize) -> BlockState {
    match column.sections[(y >> 4) as usize].as_ref() {
        Some(section) => section.blocks()[Section::index(lx, (y & 15) as usize, lz)],
        None => BlockState::AIR,
    }
}

fn saved_surfaces(column: &Column) -> Box<[SurfaceSample; 256]> {
    let tables = light_tables();
    let mut out = Box::new(
        [SurfaceSample {
            height: 0,
            block: 7,
            data: 0,
            biome: PLAINS,
            water_level: None,
        }; 256],
    );
    for lz in 0..16 {
        for lx in 0..16 {
            let mut water_level = None;
            for y in (0..256).rev() {
                let state = state_at(column, lx, y, lz);
                if state.is_air() {
                    continue;
                }
                if WATER_IDS.contains(&state.id()) {
                    water_level.get_or_insert(y);
                    continue;
                }
                if tables.opacity(state) == 0 {
                    continue;
                }
                out[lz * 16 + lx] = SurfaceSample {
                    height: y,
                    block: state.id(),
                    data: state.meta(),
                    biome: PLAINS,
                    water_level,
                };
                break;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use mako_integrated_server::SavedChunk;

    use super::*;

    #[test]
    fn unedited_columns_come_from_the_generator() {
        let terrain = Terrain::new(5);
        let source = WorldSurface::new(terrain, &ChunkStore::default());
        let sample = source.sample(-37, 1234);
        let surface = terrain.surface(-37, 1234);
        assert_eq!(sample.height, surface.height);
        assert_eq!(sample.block, surface.block);
        assert_eq!(sample.water_level, surface.water_level);
    }

    #[test]
    fn saved_edits_replace_the_generated_surface() {
        let terrain = Terrain::new(5);
        let mut blocks = Box::new([0u16; 4096]);
        for lz in 0..16 {
            for lx in 0..16 {
                blocks[Section::index(lx, 3, lz)] = BlockState::new(1, 0).0;
                blocks[Section::index(lx, 4, lz)] = BlockState::new(98, 0).0;
            }
        }
        let mut store = ChunkStore::default();
        store.insert(
            2,
            -1,
            SavedChunk {
                sections: vec![(0, blocks)],
            },
        );
        let source = WorldSurface::new(terrain, &store);
        let edited = source.sample(2 * 16 + 5, -16 + 7);
        assert_eq!((edited.height, edited.block), (4, 98));
        assert_eq!(edited.water_level, None);
        let beside = source.sample(3 * 16, -16);
        assert_eq!(beside.height, terrain.surface(3 * 16, -16).height);
    }
}
