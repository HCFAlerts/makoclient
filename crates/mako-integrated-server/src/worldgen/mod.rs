mod blocks;
mod carve;
mod climate;
mod features;
mod noise;
mod ores;
mod shape;
mod surface;
pub mod trees;

use crate::chunk::ChunkColumn;
use crate::overworld::Surface;
use blocks::{Blocks, DIRT, GRASS, GRAVEL, MYCELIUM, SAND, SANDSTONE, SNOW_LAYER, id_of, is_plant};
pub use climate::cold_at;
use climate::{EXTREME_HILLS, EXTREME_HILLS_PLUS, Gen, SEA, is_water_biome};
use features::Ctx;
pub use features::{CrownColumn, Forest, forest};
use shape::Region;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerrainV2 {
    salt: u32,
}

impl TerrainV2 {
    pub fn new(salt: u32) -> Self {
        Self { salt }
    }

    pub fn biome_at(&self, x: i32, z: i32) -> u8 {
        Gen::new(self.salt).biome(x as f32, z as f32)
    }

    pub fn surface(&self, x: i32, z: i32) -> Surface {
        let g = Gen::new(self.salt);
        let climate = g.climate(x as f32, z as f32);
        let biome = climate::pick(&climate);
        let shape = climate::shape_of(biome, &climate);
        let wobble = g.height.fbm2(x as f32 / 70.0, z as f32 / 70.0, 3) * 1.6;
        let height = ((shape.base + shape.spread * wobble) as i32).clamp(1, 250);
        let water_level = (height < SEA).then_some(SEA - 1);
        Surface {
            height,
            block: surface::top_block(&g, biome, height, x, z),
            data: 0,
            biome,
            water_level,
        }
    }

    pub fn biomes(&self, cx: i32, cz: i32) -> Box<[u8; 256]> {
        Box::new(biome_map(&Gen::new(self.salt), cx, cz))
    }

    pub fn crowns(&self, cx: i32, cz: i32) -> Vec<CrownColumn> {
        features::crowns(&Gen::new(self.salt), cx, cz, |x, z| {
            self.surface(x, z).height
        })
    }

    pub fn chunk(&self, cx: i32, cz: i32) -> ChunkColumn {
        let g = Gen::new(self.salt);
        let biomes = biome_map(&g, cx, cz);
        let region = Region::new(&g, cx, cz);
        let mut blocks = Blocks::new(cx, cz);
        let tops = region.fill(&mut blocks);
        surface::apply(&g, &mut blocks, &biomes, &tops);
        carve::carve(self.salt, &mut blocks);
        ores::place(self.salt, &mut blocks, |x, z| {
            matches!(
                g.biome(x as f32, z as f32),
                EXTREME_HILLS | EXTREME_HILLS_PLUS
            )
        });
        features::populate(
            &Ctx {
                g: &g,
                region: &region,
                biomes: &biomes,
                tops: &tops,
            },
            &mut blocks,
        );
        blocks.into_column()
    }

    pub fn spawn_pos(&self) -> [f64; 3] {
        let g = Gen::new(self.salt);
        for radius in 0..24i32 {
            for dz in -radius..=radius {
                for dx in -radius..=radius {
                    if dx.abs().max(dz.abs()) != radius {
                        continue;
                    }
                    let biome = g.biome((dx * 16 + 8) as f32, (dz * 16 + 8) as f32);
                    if is_water_biome(biome) || biome == climate::MUSHROOM_ISLAND {
                        continue;
                    }
                    if let Some(spot) = dry_spot(&self.chunk(dx, dz)) {
                        return spot;
                    }
                }
            }
        }
        [0.5, 80.0, 0.5]
    }
}

fn dry_spot(column: &ChunkColumn) -> Option<[f64; 3]> {
    let mut order: Vec<(i32, i32, i32)> = (0..16)
        .flat_map(|z| (0..16).map(move |x| ((x - 8) * (x - 8) + (z - 8) * (z - 8), x, z)))
        .collect();
    order.sort_unstable();
    for (_, lx, lz) in order {
        let x = column.cx() * 16 + lx;
        let z = column.cz() * 16 + lz;
        let mut y = 200;
        while y > 0 {
            let id = id_of(column.get(x, y, z));
            if id != 0 && !is_plant(id) {
                break;
            }
            y -= 1;
        }
        let ground = id_of(column.get(x, y, z));
        let solid = matches!(
            ground,
            GRASS | DIRT | SAND | GRAVEL | MYCELIUM | SANDSTONE | SNOW_LAYER
        );
        if solid && y >= SEA {
            return Some([f64::from(x) + 0.5, f64::from(y) + 1.0, f64::from(z) + 0.5]);
        }
    }
    None
}

fn biome_map(g: &Gen, cx: i32, cz: i32) -> [u8; 256] {
    let mut map = [0u8; 256];
    for lz in 0..16 {
        for lx in 0..16 {
            map[lz * 16 + lx] = g.biome((cx * 16 + lx as i32) as f32, (cz * 16 + lz as i32) as f32);
        }
    }
    map
}

#[cfg(test)]
mod tests;
