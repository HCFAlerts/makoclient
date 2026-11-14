use crate::chunk::ChunkColumn;
use crate::legacy_terrain::LegacyTerrain;
use crate::worldgen::TerrainV2;

pub const GENERATOR_VERSION: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Engine {
    First(LegacyTerrain),
    Second(TerrainV2),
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

    pub fn generator(&self) -> u32 {
        match self.engine {
            Engine::First(_) => 1,
            Engine::Second(_) => 2,
        }
    }

    pub fn spawn_pos(&self) -> [f64; 3] {
        match &self.engine {
            Engine::First(terrain) => terrain.spawn_pos(),
            Engine::Second(terrain) => terrain.spawn_pos(),
        }
    }

    pub fn chunk(&self, cx: i32, cz: i32) -> ChunkColumn {
        match &self.engine {
            Engine::First(terrain) => terrain.chunk(cx, cz),
            Engine::Second(terrain) => terrain.chunk(cx, cz),
        }
    }

    pub fn biomes(&self, cx: i32, cz: i32) -> Option<Box<[u8; 256]>> {
        match &self.engine {
            Engine::First(_) => None,
            Engine::Second(terrain) => Some(terrain.biomes(cx, cz)),
        }
    }

    pub fn biome_at(&self, x: i32, z: i32) -> Option<u8> {
        match &self.engine {
            Engine::First(_) => None,
            Engine::Second(terrain) => Some(terrain.biome_at(x, z)),
        }
    }
}
