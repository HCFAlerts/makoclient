use super::blocks::{
    BEDROCK, Blocks, CLAY, DIRT, GRASS, GRAVEL, MYCELIUM, SAND, SANDSTONE, STONE, state,
};
use super::climate::{
    BEACH, COLD_BEACH, DESERT, DESERT_HILLS, EXTREME_HILLS, EXTREME_HILLS_PLUS, FROZEN_RIVER, Gen,
    ICE_MOUNTAINS, MUSHROOM_ISLAND, RIVER, SEA, STONE_BEACH, SWAMP,
};
use super::noise::Rng;

struct Layers {
    top: u16,
    filler: u16,
    depth: i32,
    deep: Option<(u16, i32)>,
}

fn layers(id: u8, underwater: bool, top: i32, x: i32, z: i32, g: &Gen, thickness: i32) -> Layers {
    let plain = |top, filler| Layers {
        top,
        filler,
        depth: thickness,
        deep: None,
    };
    if underwater {
        let patch = g.detail.d2(x as f32 / 14.0, z as f32 / 14.0);
        let clay = g.surface.d2(x as f32 / 7.0 + 40.0, z as f32 / 7.0) > 0.38;
        let shallow = top > 52;
        return if patch < -0.35 {
            plain(GRAVEL, GRAVEL)
        } else if patch > 0.3 || matches!(id, RIVER | FROZEN_RIVER) {
            if clay && shallow {
                Layers {
                    top: CLAY,
                    filler: SAND,
                    depth: 2,
                    deep: None,
                }
            } else {
                plain(SAND, SAND)
            }
        } else if clay && shallow && id == SWAMP {
            plain(CLAY, CLAY)
        } else {
            plain(DIRT, DIRT)
        };
    }
    match id {
        BEACH | COLD_BEACH => Layers {
            top: SAND,
            filler: SAND,
            depth: thickness,
            deep: Some((SANDSTONE, 3)),
        },
        DESERT | DESERT_HILLS => Layers {
            top: SAND,
            filler: SAND,
            depth: thickness,
            deep: Some((SANDSTONE, 4)),
        },
        MUSHROOM_ISLAND => plain(MYCELIUM, DIRT),
        EXTREME_HILLS | EXTREME_HILLS_PLUS | ICE_MOUNTAINS => {
            let limit = 98 + (g.detail.d2(x as f32 / 30.0, z as f32 / 30.0) * 12.0) as i32;
            if top > limit {
                Layers {
                    top: STONE,
                    filler: STONE,
                    depth: 0,
                    deep: None,
                }
            } else if g.surface.d2(x as f32 / 16.0, z as f32 / 16.0 + 90.0) > 0.45 {
                plain(GRAVEL, GRAVEL)
            } else {
                plain(GRASS, DIRT)
            }
        }
        STONE_BEACH => Layers {
            top: STONE,
            filler: STONE,
            depth: 0,
            deep: None,
        },
        _ => plain(GRASS, DIRT),
    }
}

pub fn apply(g: &Gen, blocks: &mut Blocks, biomes: &[u8; 256], tops: &[i16; 256]) {
    for lz in 0..16usize {
        for lx in 0..16usize {
            let x = blocks.cx * 16 + lx as i32;
            let z = blocks.cz * 16 + lz as i32;
            let mut rng = Rng::at(g.salt, x, z, 7);
            blocks.set_local(lx, 0, lz, state(BEDROCK, 0));
            for y in 1..5 {
                if rng.below(5) as i32 >= y {
                    blocks.set_local(lx, y, lz, state(BEDROCK, 0));
                }
            }
            let top = i32::from(tops[lz * 16 + lx]);
            if top < 5 {
                continue;
            }
            let id = biomes[lz * 16 + lx];
            let noise = g.surface.d2(x as f32 / 9.0, z as f32 / 9.0);
            let thickness = ((2.8 + noise * 1.2 + rng.unit() * 0.6) as i32).clamp(1, 5);
            let rule = layers(id, top < SEA - 1, top, x, z, g, thickness);
            let mut y = top;
            let mut placed = 0;
            while y > 4 && placed < rule.depth.max(1) {
                if blocks.local(lx, y, lz) != state(STONE, 0) {
                    break;
                }
                let block = if placed == 0 { rule.top } else { rule.filler };
                blocks.set_local(lx, y, lz, state(block, 0));
                placed += 1;
                y -= 1;
            }
            if let Some((deep, depth)) = rule.deep {
                for _ in 0..depth {
                    if y > 4 && blocks.local(lx, y, lz) == state(STONE, 0) {
                        blocks.set_local(lx, y, lz, state(deep, 0));
                        y -= 1;
                    }
                }
            }
        }
    }
}

pub fn top_block(g: &Gen, biome: u8, top: i32, x: i32, z: i32) -> u16 {
    layers(biome, top < SEA - 1, top, x, z, g, 3).top
}
