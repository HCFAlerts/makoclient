use crate::chunk::ChunkColumn;
use crate::flat::FlatTerrain;
use crate::legacy_terrain::LegacyTerrain;
use crate::worldgen::{CrownColumn, Forest, TerrainV2};

pub const GENERATOR_VERSION: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Surface {
    pub height: i32,
    pub block: u16,
    pub data: u8,
    pub biome: u8,
    pub water_level: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Engine {
    First(LegacyTerrain),
    Second(TerrainV2),
    Flat(FlatTerrain),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Terrain {
    engine: Engine,
}

impl Terrain {
    pub fn new(seed: i64) -> Self {
        Self::with_generator(seed, GENERATOR_VERSION)
    }

    pub fn with_generator(seed: i64, generator: u32) -> Self {
        let first = LegacyTerrain::new(seed);
        let engine = if generator <= 1 {
            Engine::First(first)
        } else {
            Engine::Second(TerrainV2::new(first.salt()))
        };
        Self { engine }
    }

    pub fn flat(code: &str) -> Self {
        Self {
            engine: Engine::Flat(FlatTerrain::from_code(code)),
        }
    }

    pub fn generator(&self) -> u32 {
        match self.engine {
            Engine::First(_) => 1,
            Engine::Second(_) | Engine::Flat(_) => GENERATOR_VERSION,
        }
    }

    pub fn spawn_pos(&self) -> [f64; 3] {
        match &self.engine {
            Engine::First(terrain) => terrain.spawn_pos(),
            Engine::Second(terrain) => terrain.spawn_pos(),
            Engine::Flat(terrain) => terrain.spawn_pos(),
        }
    }

    pub fn chunk(&self, cx: i32, cz: i32) -> ChunkColumn {
        match &self.engine {
            Engine::First(terrain) => terrain.chunk(cx, cz),
            Engine::Second(terrain) => terrain.chunk(cx, cz),
            Engine::Flat(terrain) => terrain.chunk(cx, cz),
        }
    }

    pub fn surface(&self, x: i32, z: i32) -> Surface {
        match &self.engine {
            Engine::First(terrain) => terrain.surface(x, z),
            Engine::Second(terrain) => terrain.surface(x, z),
            Engine::Flat(terrain) => terrain.surface(),
        }
    }

    pub fn biomes(&self, cx: i32, cz: i32) -> Option<Box<[u8; 256]>> {
        match &self.engine {
            Engine::First(_) => None,
            Engine::Second(terrain) => Some(terrain.biomes(cx, cz)),
            Engine::Flat(terrain) => Some(Box::new([terrain.biome(); 256])),
        }
    }

    pub fn crowns(&self, cx: i32, cz: i32) -> Vec<CrownColumn> {
        match &self.engine {
            Engine::First(_) | Engine::Flat(_) => Vec::new(),
            Engine::Second(terrain) => terrain.crowns(cx, cz),
        }
    }

    pub fn forest(&self, biome: u8) -> Option<Forest> {
        match self.engine {
            Engine::First(_) | Engine::Flat(_) => None,
            Engine::Second(_) => crate::worldgen::forest(biome),
        }
    }

    pub fn snow_at(&self, biome: u8, y: i32) -> bool {
        match self.engine {
            Engine::First(_) => false,
            Engine::Second(_) | Engine::Flat(_) => crate::worldgen::cold_at(biome, y),
        }
    }

    pub fn biome_at(&self, x: i32, z: i32) -> Option<u8> {
        match &self.engine {
            Engine::First(_) => None,
            Engine::Second(terrain) => Some(terrain.biome_at(x, z)),
            Engine::Flat(terrain) => Some(terrain.biome()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_generator_surface_matches_the_generated_column() {
        let terrain = Terrain::with_generator(77, 1);
        for (cx, cz) in [(0, 0), (5, -3), (-9, 12)] {
            let column = terrain.chunk(cx, cz);
            for lx in 0..16 {
                for lz in 0..16 {
                    let (x, z) = (cx * 16 + lx, cz * 16 + lz);
                    let surface = terrain.surface(x, z);
                    let state = column.get(x, surface.height, z);
                    assert_eq!(state >> 4, surface.block, "block at {x},{z}");
                    if let Some(level) = surface.water_level {
                        assert_eq!(column.get(x, level, z) >> 4, 9);
                    }
                }
            }
        }
    }

    fn solid_columns(terrain: &Terrain, cx: i32, cz: i32) -> Vec<(i32, i32, i32, u16)> {
        let column = terrain.chunk(cx, cz);
        let mut tops = Vec::new();
        for lx in 0..16 {
            for lz in 0..16 {
                let (x, z) = (cx * 16 + lx, cz * 16 + lz);
                let top = (0..256).rev().find(|y| column.get(x, *y, z) != 0);
                tops.push((
                    x,
                    top.unwrap_or(-1),
                    z,
                    top.map_or(0, |y| column.get(x, y, z)),
                ));
            }
        }
        tops
    }

    #[test]
    fn far_columns_are_deterministic_and_not_empty() {
        let a = Terrain::new(31);
        let b = Terrain::new(31);
        for (cx, cz) in [(1000, 1000), (-1000, 50), (-3125, -3125), (0, 0)] {
            let first = solid_columns(&a, cx, cz);
            assert_eq!(first, solid_columns(&b, cx, cz));
            assert!(first.iter().all(|(_, top, _, _)| *top >= 1));
            assert_eq!(a.biomes(cx, cz), b.biomes(cx, cz));
        }
    }

    #[test]
    fn far_surface_matches_the_generated_top_block() {
        for generator in [1, 2] {
            let terrain = Terrain::with_generator(31, generator);
            for (cx, cz) in [(1000, 1000), (-1000, 50), (-3125, 2), (77, -4001)] {
                let column = terrain.chunk(cx, cz);
                for (lx, lz) in [(0, 0), (5, 11), (15, 15), (8, 3)] {
                    let (x, z) = (cx * 16 + lx, cz * 16 + lz);
                    let surface = terrain.surface(x, z);
                    let state = column.get(x, surface.height, z);
                    if generator == 1 {
                        assert_eq!(state >> 4, surface.block, "gen {generator} at {x},{z}");
                        if let Some(level) = surface.water_level {
                            assert_eq!(column.get(x, level, z) >> 4, 9);
                        }
                    } else {
                        let near = (surface.height - 12..=surface.height + 12)
                            .any(|y| column.get(x, y, z) != 0);
                        assert!(near, "gen {generator} at {x},{z}");
                    }
                }
            }
        }
    }

    #[test]
    fn second_generator_surface_is_deterministic_and_plausible() {
        let a = Terrain::with_generator(5, 2);
        let b = Terrain::with_generator(5, 2);
        let mut land = 0;
        for i in 0..200 {
            let (x, z) = (i * 97 - 9000, i * 61 + 400);
            let surface = a.surface(x, z);
            assert_eq!(surface, b.surface(x, z));
            assert!((1..=250).contains(&surface.height));
            land += usize::from(surface.water_level.is_none());
        }
        assert!(land > 0 && land < 200);
    }
}
