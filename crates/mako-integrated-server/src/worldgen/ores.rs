use std::f32::consts::PI;

use super::blocks::{
    Blocks, COAL_ORE, DIAMOND_ORE, DIRT, EMERALD_ORE, GOLD_ORE, GRAVEL, IRON_ORE, LAPIS_ORE,
    REDSTONE_ORE, STONE, state,
};
use super::noise::Rng;

struct Vein {
    block: u16,
    tries: u32,
    size: u32,
    low: i32,
    high: i32,
    triangular: bool,
}

const fn vein(block: u16, tries: u32, size: u32, low: i32, high: i32) -> Vein {
    Vein {
        block,
        tries,
        size,
        low,
        high,
        triangular: false,
    }
}

const GRANITE: u16 = (1 << 4) | 1;
const DIORITE: u16 = (1 << 4) | 3;
const ANDESITE: u16 = (1 << 4) | 5;

const fn plain(id: u16) -> u16 {
    id << 4
}

const VEINS: [Vein; 11] = [
    vein(plain(DIRT), 20, 32, 0, 256),
    vein(plain(GRAVEL), 10, 32, 0, 256),
    vein(GRANITE, 10, 33, 0, 80),
    vein(DIORITE, 10, 33, 0, 80),
    vein(ANDESITE, 10, 33, 0, 80),
    vein(plain(COAL_ORE), 20, 17, 0, 128),
    vein(plain(IRON_ORE), 20, 9, 0, 64),
    vein(plain(GOLD_ORE), 2, 9, 0, 32),
    vein(plain(REDSTONE_ORE), 8, 8, 0, 16),
    vein(plain(DIAMOND_ORE), 1, 8, 0, 16),
    Vein {
        block: plain(LAPIS_ORE),
        tries: 1,
        size: 7,
        low: 0,
        high: 32,
        triangular: true,
    },
];

pub fn place(salt: u32, blocks: &mut Blocks, hills: impl Fn(i32, i32) -> bool) {
    let (cx, cz) = (blocks.cx, blocks.cz);
    for sz in cz - 1..=cz + 1 {
        for sx in cx - 1..=cx + 1 {
            let mut rng = Rng::at(salt, sx, sz, 80);
            for spec in &VEINS {
                for _ in 0..spec.tries {
                    let x = sx * 16 + rng.below(16) as i32;
                    let z = sz * 16 + rng.below(16) as i32;
                    let y = if spec.triangular {
                        spec.low + (rng.below(16) + rng.below(16)) as i32
                    } else {
                        rng.range(spec.low, spec.high)
                    };
                    grow(blocks, &mut rng, [x, y, z], spec.size, spec.block);
                }
            }
            let emeralds = 3 + rng.below(6);
            let in_hills = hills(sx * 16 + 8, sz * 16 + 8);
            for _ in 0..emeralds {
                let x = sx * 16 + rng.below(16) as i32;
                let z = sz * 16 + rng.below(16) as i32;
                let y = rng.range(4, 32);
                if in_hills && blocks.get(x, y, z) == state(STONE, 0) {
                    blocks.set(x, y, z, state(EMERALD_ORE, 0));
                }
            }
        }
    }
}

fn grow(blocks: &mut Blocks, rng: &mut Rng, at: [i32; 3], size: u32, block: u16) {
    let angle = rng.unit() * PI;
    let half = size as f32 / 8.0;
    let (dx, dz) = (angle.sin() * half, angle.cos() * half);
    let from = [
        at[0] as f32 - dx,
        at[1] as f32 + rng.below(3) as f32 - 2.0,
        at[2] as f32 - dz,
    ];
    let to = [
        at[0] as f32 + dx,
        at[1] as f32 + rng.below(3) as f32 - 2.0,
        at[2] as f32 + dz,
    ];
    let (min_x, max_x) = (blocks.cx * 16, blocks.cx * 16 + 15);
    let (min_z, max_z) = (blocks.cz * 16, blocks.cz * 16 + 15);
    let reach = half + size as f32 / 16.0 + 2.0;
    let near = at[0] as f32 + reach >= min_x as f32
        && at[0] as f32 - reach <= max_x as f32
        && at[2] as f32 + reach >= min_z as f32
        && at[2] as f32 - reach <= max_z as f32;
    for i in 0..=size {
        let t = i as f32 / size as f32;
        let radius = ((t * PI).sin() + 1.0) * (rng.unit() * size as f32 / 16.0 + 1.0) * 0.44;
        if !near {
            continue;
        }
        let centre = [0, 1, 2].map(|k| from[k] + (to[k] - from[k]) * t);
        let x0 = ((centre[0] - radius).floor() as i32).max(min_x);
        let x1 = ((centre[0] + radius).floor() as i32).min(max_x);
        let z0 = ((centre[2] - radius).floor() as i32).max(min_z);
        let z1 = ((centre[2] + radius).floor() as i32).min(max_z);
        if x0 > x1 || z0 > z1 {
            continue;
        }
        let r2 = radius * radius;
        for z in z0..=z1 {
            let pz = z as f32 + 0.5 - centre[2];
            for x in x0..=x1 {
                let px = x as f32 + 0.5 - centre[0];
                let rem = r2 - px * px - pz * pz;
                if rem <= 0.0 {
                    continue;
                }
                let half_height = rem.sqrt();
                let y0 = ((centre[1] - half_height - 0.5).ceil() as i32).max(1);
                let y1 = ((centre[1] + half_height - 0.5).floor() as i32).min(250);
                for y in y0..=y1 {
                    if blocks.get(x, y, z) == state(STONE, 0) {
                        blocks.set(x, y, z, block);
                    }
                }
            }
        }
    }
}
