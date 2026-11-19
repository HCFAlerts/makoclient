use std::sync::{Arc, Mutex, PoisonError};

use mako_integrated_server::{ChunkStore, CrownColumn, SavedChunk, Terrain};
use mako_render::{Canopy, SurfaceSample, SurfaceSource};
use mako_world::light::light_tables;
use mako_world::{BlockState, Section};
use rustc_hash::FxHashMap;

const WATER_IDS: [u16; 2] = [8, 9];
const SNOW_LAYER: u16 = 78;
const ICE: u16 = 79;
const SEA: i32 = 63;
const NO_TOP: i16 = i16::MIN;
const EXACT_TREES_UP_TO: i32 = 1;
const CACHE_CHUNKS: usize = 8192;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SavedColumn {
    height: i16,
    state: u16,
    water: i16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CrownTop {
    top: i16,
    state: u16,
    bottom: i16,
    log: u16,
}

const NO_CROWN: CrownTop = CrownTop {
    top: NO_TOP,
    state: 0,
    bottom: NO_TOP,
    log: 0,
};

type CanopyMap = [CrownTop; 256];
type CrownCache = FxHashMap<(i32, i32), Arc<Vec<CrownColumn>>>;

pub struct WorldSurface {
    terrain: Terrain,
    saved: FxHashMap<(i32, i32), Box<[SavedColumn; 256]>>,
    crowns: Mutex<CrownCache>,
    canopies: Mutex<FxHashMap<(i32, i32), Arc<CanopyMap>>>,
}

impl WorldSurface {
    pub fn new(terrain: Terrain, saved: &ChunkStore) -> Self {
        let positions: Vec<(i32, i32)> = saved.positions().collect();
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        let per_thread = positions.len().div_ceil(threads).max(1);
        let columns = std::thread::scope(|scope| {
            let parts: Vec<_> = positions
                .chunks(per_thread)
                .map(|part| {
                    scope.spawn(move || {
                        part.iter()
                            .filter_map(|&(cx, cz)| {
                                saved
                                    .get(cx, cz)
                                    .map(|chunk| ((cx, cz), saved_surfaces(chunk)))
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            parts
                .into_iter()
                .flat_map(|part| part.join().unwrap_or_default())
                .collect()
        });
        Self {
            terrain,
            saved: columns,
            crowns: Mutex::new(FxHashMap::default()),
            canopies: Mutex::new(FxHashMap::default()),
        }
    }

    fn chunk_crowns(&self, cx: i32, cz: i32) -> Arc<Vec<CrownColumn>> {
        if let Some(found) = lock(&self.crowns).get(&(cx, cz)) {
            return found.clone();
        }
        let crowns = Arc::new(self.terrain.crowns(cx, cz));
        let mut cache = lock(&self.crowns);
        if cache.len() >= CACHE_CHUNKS {
            cache.clear();
        }
        cache.insert((cx, cz), crowns.clone());
        crowns
    }

    fn canopy_map(&self, cx: i32, cz: i32) -> Arc<CanopyMap> {
        if let Some(found) = lock(&self.canopies).get(&(cx, cz)) {
            return found.clone();
        }
        let mut map = [NO_CROWN; 256];
        let clamp = |y: i32| i16::try_from(y).unwrap_or(i16::MAX);
        for dz in -1..=1 {
            for dx in -1..=1 {
                for crown in self.chunk_crowns(cx + dx, cz + dz).iter() {
                    if crown.x.div_euclid(16) != cx || crown.z.div_euclid(16) != cz {
                        continue;
                    }
                    let slot =
                        &mut map[(crown.z.rem_euclid(16) * 16 + crown.x.rem_euclid(16)) as usize];
                    let top = clamp(crown.top);
                    let bottom = clamp(crown.leaves_from.unwrap_or(crown.top));
                    let log = crown.log.unwrap_or(0);
                    if slot.top == NO_TOP {
                        *slot = CrownTop {
                            top,
                            state: crown.state,
                            bottom,
                            log,
                        };
                        continue;
                    }
                    if top > slot.top {
                        slot.top = top;
                        slot.state = crown.state;
                    }
                    slot.bottom = slot.bottom.min(bottom);
                    if slot.log == 0 {
                        slot.log = log;
                    }
                }
            }
        }
        let map = Arc::new(map);
        let mut cache = lock(&self.canopies);
        if cache.len() >= CACHE_CHUNKS {
            cache.clear();
        }
        cache.insert((cx, cz), map.clone());
        map
    }

    fn exact_canopy(&self, x: i32, z: i32) -> Option<Canopy> {
        let map = self.canopy_map(x.div_euclid(16), z.div_euclid(16));
        let crown = map[(z.rem_euclid(16) * 16 + x.rem_euclid(16)) as usize];
        (crown.top != NO_TOP).then(|| {
            let mut canopy = canopy(i32::from(crown.top), crown.state);
            canopy.bottom = i32::from(crown.bottom);
            canopy.trunk = (crown.log != 0).then(|| {
                let log = BlockState(crown.log);
                (log.id(), log.meta())
            });
            canopy
        })
    }

    fn likely_canopy(&self, x: i32, z: i32, biome: u8, ground: i32) -> Option<Canopy> {
        let forest = self.terrain.forest(biome)?;
        (spread(x, z) < forest.cover).then(|| {
            let mut canopy = canopy(ground + forest.height, forest.state);
            canopy.bottom = ground + forest.height / 2 + 1;
            canopy
        })
    }
}

fn canopy(top: i32, state: u16) -> Canopy {
    let state = BlockState(state);
    Canopy {
        top,
        bottom: top,
        block: state.id(),
        data: state.meta(),
        trunk: None,
        snowy: false,
    }
}

fn spread(x: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (z as u32).wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl SurfaceSource for WorldSurface {
    fn sample(&self, x: i32, z: i32) -> SurfaceSample {
        self.sample_area(x, z, 1)
    }

    fn sample_area(&self, x: i32, z: i32, footprint: i32) -> SurfaceSample {
        let surface = self.terrain.surface(x, z);
        if let Some(column) = self.saved.get(&(x.div_euclid(16), z.div_euclid(16))) {
            let saved = column[(z.rem_euclid(16) * 16 + x.rem_euclid(16)) as usize];
            let state = BlockState(saved.state);
            return SurfaceSample {
                height: i32::from(saved.height),
                block: state.id(),
                data: state.meta(),
                biome: surface.biome,
                water_level: (saved.water != NO_TOP).then_some(i32::from(saved.water)),
                canopy: None,
            };
        }
        let canopy = if footprint <= EXACT_TREES_UP_TO {
            self.exact_canopy(x, z)
        } else {
            self.likely_canopy(x, z, surface.biome, surface.height)
        };
        let snowy = |top: i32| self.terrain.snow_at(surface.biome, top + 1);
        let canopy = canopy.map(|c| Canopy {
            snowy: snowy(c.top),
            ..c
        });
        let snow =
            surface.water_level.is_none() && surface.height >= SEA - 1 && snowy(surface.height);
        let ice = surface.water_level.filter(|&level| snowy(level - 1));
        let (height, block, data, water_level) = match ice {
            Some(level) => (level, ICE, 0, None),
            None if snow => (surface.height, SNOW_LAYER, 0, None),
            None => (
                surface.height,
                surface.block,
                surface.data,
                surface.water_level,
            ),
        };
        SurfaceSample {
            height,
            block,
            data,
            biome: surface.biome,
            water_level,
            canopy,
        }
    }
}

fn saved_surfaces(chunk: &SavedChunk) -> Box<[SavedColumn; 256]> {
    let tables = light_tables();
    let mut sections: Vec<&(u8, Box<[u16; 4096]>)> = chunk.sections.iter().collect();
    sections.sort_unstable_by_key(|(y, _)| std::cmp::Reverse(*y));
    let mut out = Box::new(
        [SavedColumn {
            height: 0,
            state: BlockState::new(7, 0).0,
            water: NO_TOP,
        }; 256],
    );
    for lz in 0..16 {
        for lx in 0..16 {
            let mut water = NO_TOP;
            let mut snow = false;
            'column: for (section_y, blocks) in &sections {
                for ly in (0..16).rev() {
                    let state = BlockState(blocks[Section::index(lx, ly, lz)]);
                    if state.is_air() {
                        continue;
                    }
                    let y = i16::from(*section_y) * 16 + ly as i16;
                    if WATER_IDS.contains(&state.id()) {
                        if water == NO_TOP {
                            water = y;
                        }
                        continue;
                    }
                    if state.id() == SNOW_LAYER && water == NO_TOP {
                        snow = true;
                        continue;
                    }
                    if tables.opacity(state) == 0 {
                        continue;
                    }
                    out[lz * 16 + lx] = SavedColumn {
                        height: y,
                        state: if snow {
                            BlockState::new(SNOW_LAYER, 0).0
                        } else {
                            state.0
                        },
                        water,
                    };
                    break 'column;
                }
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
        let sample = source.sample_area(-37, 1234, 4);
        let surface = terrain.surface(-37, 1234);
        assert_eq!(sample.height, surface.height);
        assert_eq!(sample.block, surface.block);
        assert_eq!(sample.water_level, surface.water_level);
    }

    fn edited_store() -> ChunkStore {
        let mut blocks = Box::new([0u16; 4096]);
        for lz in 0..16 {
            for lx in 0..16 {
                blocks[Section::index(lx, 3, lz)] = BlockState::new(1, 0).0;
                blocks[Section::index(lx, 4, lz)] = BlockState::new(98, 0).0;
            }
        }
        blocks[Section::index(9, 5, 9)] = BlockState::new(9, 0).0;
        let mut store = ChunkStore::default();
        store.insert(
            2,
            -1,
            SavedChunk {
                sections: vec![(0, blocks)],
            },
        );
        store
    }

    #[test]
    fn saved_edits_replace_the_generated_surface_and_keep_the_biome() {
        let terrain = Terrain::new(5);
        let source = WorldSurface::new(terrain, &edited_store());
        let edited = source.sample(2 * 16 + 5, -16 + 7);
        assert_eq!((edited.height, edited.block), (4, 98));
        assert_eq!(edited.water_level, None);
        assert_eq!(edited.biome, terrain.surface(2 * 16 + 5, -16 + 7).biome);
        let pool = source.sample(2 * 16 + 9, -16 + 9);
        assert_eq!((pool.height, pool.water_level), (4, Some(5)));
        let beside = source.sample(3 * 16, -16);
        assert_eq!(beside.height, terrain.surface(3 * 16, -16).height);
    }

    #[test]
    fn many_saved_chunks_are_read_quickly() {
        let terrain = Terrain::new(5);
        let one = edited_store();
        let chunk = one.get(2, -1).unwrap().clone();
        let mut store = ChunkStore::default();
        for i in 0..4000 {
            store.insert(i % 64, i / 64, chunk.clone());
        }
        let started = std::time::Instant::now();
        let source = WorldSurface::new(terrain, &store);
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
        assert_eq!(source.sample(31 * 16, 62 * 16).block, 98);
    }

    #[test]
    fn trees_raise_the_far_surface_in_forests() {
        let terrain = Terrain::new(5);
        let source = WorldSurface::new(terrain, &ChunkStore::default());
        let (mut exact, mut likely, mut total) = (0, 0, 0);
        for i in 0..4000 {
            let (x, z) = (i * 7 % 2000 - 1000, i * 13 % 2000 - 1000);
            if terrain
                .forest(terrain.surface(x, z).biome)
                .is_none_or(|f| f.cover < 0.5)
            {
                continue;
            }
            total += 1;
            let near = source.sample_area(x, z, 1);
            let far = source.sample_area(x, z, 8);
            exact += usize::from(near.canopy.is_some_and(|c| c.top > near.height));
            likely += usize::from(far.canopy.is_some_and(|c| c.top > far.height));
        }
        assert!(total > 100, "{total}");
        assert!(exact * 4 > total, "{exact} of {total}");
        assert!(likely * 2 > total, "{likely} of {total}");
    }

    #[test]
    fn cold_land_is_snow_and_cold_water_is_ice_in_the_distance() {
        let terrain = Terrain::new(5);
        let source = WorldSurface::new(terrain, &ChunkStore::default());
        let (mut snow, mut ice) = (0, 0);
        for i in 0..20_000 {
            let (x, z) = (i * 37 % 8000 - 4000, i * 53 % 8000 - 4000);
            let surface = terrain.surface(x, z);
            let sample = source.sample_area(x, z, 8);
            match surface.water_level {
                Some(level) if terrain.snow_at(surface.biome, level - 1) => {
                    assert_eq!((sample.block, sample.water_level), (ICE, None));
                    ice += 1;
                }
                None if surface.height >= SEA - 1
                    && terrain.snow_at(surface.biome, surface.height + 1) =>
                {
                    assert_eq!(sample.block, SNOW_LAYER);
                    snow += 1;
                }
                _ => assert_ne!(sample.block, SNOW_LAYER),
            }
        }
        assert!(snow > 50, "{snow}");
        assert!(ice + snow > 50, "{ice}");
    }
}
