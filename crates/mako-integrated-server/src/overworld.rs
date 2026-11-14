use crate::blocks::{BEDROCK, LEAVES, SANDSTONE, STONE, TALLGRASS, encode_state};
use crate::chunk::ChunkColumn;

pub const GENERATOR_VERSION: u32 = 1;
const SEA: i32 = 62;
const BASE: f32 = 64.0;
const AMPLITUDE: f32 = 22.0;

const GRASS: u16 = 2;
const DIRT: u16 = 3;
const SAND: u16 = 12;
const WATER: u16 = 9;
const COAL: u16 = 16;
const IRON: u16 = 15;
const LOG: u16 = 17;
const TREE_HEIGHT: i32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Surface {
    pub height: i32,
    pub block: u16,
    pub data: u8,
    pub water_level: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Terrain {
    salt: u32,
}

impl Terrain {
    pub fn new(seed: i64) -> Self {
        let mut z = (seed as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        Self {
            salt: (z ^ (z >> 32)) as u32,
        }
    }

    pub fn height(&self, x: i32, z: i32) -> i32 {
        let n = self.noise(x, z, 64, 1) * 0.55
            + self.noise(x, z, 24, 2) * 0.3
            + self.noise(x, z, 8, 3) * 0.15;
        (BASE + (n - 0.5) * 2.0 * AMPLITUDE) as i32
    }

    pub fn surface(&self, x: i32, z: i32) -> Surface {
        let top = self.height(x, z).clamp(1, 128);
        if self.tree_here(x, z, top) {
            return Surface {
                height: top + TREE_HEIGHT,
                block: LEAVES,
                data: 0,
                water_level: None,
            };
        }
        let shore = top < SEA;
        Surface {
            height: top,
            block: if shore { SAND } else { GRASS },
            data: 0,
            water_level: shore.then_some(SEA),
        }
    }

    pub fn spawn_pos(&self) -> [f64; 3] {
        for radius in 0..64 {
            let mut x: i32 = -radius;
            while x <= radius {
                let mut z: i32 = -radius;
                while z <= radius {
                    let edge = x.abs() == radius || z.abs() == radius;
                    let top = self.height(x, z);
                    if edge && top >= SEA && !self.tree_here(x, z, top) {
                        return [f64::from(x) + 0.5, f64::from(top) + 1.0, f64::from(z) + 0.5];
                    }
                    z += 1;
                }
                x += 1;
            }
        }
        [0.5, f64::from(self.height(0, 0)) + 1.0, 0.5]
    }

    pub fn chunk(&self, cx: i32, cz: i32) -> ChunkColumn {
        let mut column = ChunkColumn::air(cx, cz);
        for local_x in 0..16 {
            for local_z in 0..16 {
                let x = cx * 16 + local_x;
                let z = cz * 16 + local_z;
                let top = self.height(x, z).clamp(1, 128);
                let shore = top < SEA;
                let fill = top.max(if shore { SEA } else { top });
                for y in 0..=fill {
                    let state = if y == 0 {
                        encode_state(BEDROCK, 0)
                    } else if shore && y > top {
                        encode_state(WATER, 0)
                    } else if shore && y == top {
                        encode_state(SAND, 0)
                    } else if y == top {
                        encode_state(GRASS, 0)
                    } else if y > top - 4 {
                        encode_state(DIRT, 0)
                    } else if self.cave(x, y, z, top) {
                        0
                    } else {
                        encode_state(self.ore(x, y, z), 0)
                    };
                    if state != 0 {
                        column.set(x, y, z, state);
                    }
                }
                if self.tree_here(x, z, top) {
                    tree(&mut column, x, z, top);
                } else if !shore && self.hash(x, 1, z, 4).is_multiple_of(11) {
                    column.set(x, top + 1, z, encode_state(TALLGRASS, 1));
                }
            }
        }
        column
    }

    fn tree_here(&self, x: i32, z: i32, top: i32) -> bool {
        let local_x = x.rem_euclid(16);
        let local_z = z.rem_euclid(16);
        top >= SEA
            && (2..14).contains(&local_x)
            && (2..14).contains(&local_z)
            && self.hash(x, 0, z, 9).is_multiple_of(53)
    }

    fn ore(&self, x: i32, y: i32, z: i32) -> u16 {
        let roll = self.hash(x, y, z, 6);
        if y < 40 && roll.is_multiple_of(29) {
            IRON
        } else if y < 90 && roll.is_multiple_of(17) {
            COAL
        } else if roll.is_multiple_of(80) {
            SANDSTONE
        } else {
            STONE
        }
    }

    fn cave(&self, x: i32, y: i32, z: i32, surface: i32) -> bool {
        if y <= 4 || y >= surface.saturating_sub(3) {
            return false;
        }
        (self.noise3(x, y, z, 10, 11) - 0.5).abs() < 0.07
    }

    fn noise3(&self, x: i32, y: i32, z: i32, cell: i32, salt: u32) -> f32 {
        let gx = x.div_euclid(cell);
        let gy = y.div_euclid(cell);
        let gz = z.div_euclid(cell);
        let fx = fade(x.rem_euclid(cell) as f32 / cell as f32);
        let fy = fade(y.rem_euclid(cell) as f32 / cell as f32);
        let fz = fade(z.rem_euclid(cell) as f32 / cell as f32);
        let corner = [
            self.unit3(gx, gy, gz, salt),
            self.unit3(gx + 1, gy, gz, salt),
            self.unit3(gx, gy + 1, gz, salt),
            self.unit3(gx + 1, gy + 1, gz, salt),
            self.unit3(gx, gy, gz + 1, salt),
            self.unit3(gx + 1, gy, gz + 1, salt),
            self.unit3(gx, gy + 1, gz + 1, salt),
            self.unit3(gx + 1, gy + 1, gz + 1, salt),
        ];
        let x00 = corner[0] + (corner[1] - corner[0]) * fx;
        let x10 = corner[2] + (corner[3] - corner[2]) * fx;
        let x01 = corner[4] + (corner[5] - corner[4]) * fx;
        let x11 = corner[6] + (corner[7] - corner[6]) * fx;
        let y0 = x00 + (x10 - x00) * fy;
        let y1 = x01 + (x11 - x01) * fy;
        y0 + (y1 - y0) * fz
    }

    fn noise(&self, x: i32, z: i32, cell: i32, salt: u32) -> f32 {
        let gx = x.div_euclid(cell);
        let gz = z.div_euclid(cell);
        let fx = fade(x.rem_euclid(cell) as f32 / cell as f32);
        let fz = fade(z.rem_euclid(cell) as f32 / cell as f32);
        let a = self.unit(gx, gz, salt);
        let b = self.unit(gx + 1, gz, salt);
        let c = self.unit(gx, gz + 1, salt);
        let d = self.unit(gx + 1, gz + 1, salt);
        let top = a + (b - a) * fx;
        let bottom = c + (d - c) * fx;
        top + (bottom - top) * fz
    }

    fn unit(&self, x: i32, z: i32, salt: u32) -> f32 {
        self.unit3(x, 0, z, salt)
    }

    fn unit3(&self, x: i32, y: i32, z: i32, salt: u32) -> f32 {
        (self.hash(x, y, z, salt) >> 8) as f32 / 16_777_216.0
    }

    fn hash(&self, x: i32, y: i32, z: i32, salt: u32) -> u32 {
        let mut h = (x as u32).wrapping_mul(0x9E37_79B1)
            ^ (z as u32).wrapping_mul(0x85EB_CA77)
            ^ (y as u32).wrapping_mul(0xC2B2_AE35)
            ^ salt
            ^ self.salt;
        h ^= h >> 15;
        h = h.wrapping_mul(0x2C1B_3C6D);
        h ^= h >> 12;
        h = h.wrapping_mul(0x297A_2D39);
        h ^ (h >> 15)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreePart {
    Log,
    Leaves,
}

pub fn tree_shape(mut place: impl FnMut([i32; 3], TreePart)) {
    for y in 1..5 {
        place([0, y, 0], TreePart::Log);
    }
    for y in 3..6 {
        for dx in -1..=1 {
            for dz in -1..=1 {
                if dx == 0 && dz == 0 && y < 5 {
                    continue;
                }
                place([dx, y, dz], TreePart::Leaves);
            }
        }
    }
}

fn tree(column: &mut ChunkColumn, x: i32, z: i32, top: i32) {
    tree_shape(|[dx, dy, dz], part| {
        let id = match part {
            TreePart::Log => LOG,
            TreePart::Leaves => LEAVES,
        };
        column.set(x + dx, top + dy, z + dz, encode_state(id, 0));
    });
}

fn fade(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terrain_has_bedrock_and_a_surface() {
        let terrain = Terrain::new(0);
        let column = terrain.chunk(0, 0);
        assert_eq!(column.get(0, 0, 0), encode_state(BEDROCK, 0));
        let top = terrain.height(0, 0);
        let surface = column.get(0, top, 0);
        assert!(
            surface == encode_state(GRASS, 0)
                || surface == encode_state(SAND, 0)
                || surface == encode_state(WATER, 0)
        );
        let spawn = terrain.spawn_pos();
        assert!(spawn[1] > 2.0);
    }

    #[test]
    fn surface_matches_the_generated_column() {
        let terrain = Terrain::new(77);
        for (cx, cz) in [(0, 0), (5, -3), (-9, 12)] {
            let column = terrain.chunk(cx, cz);
            for lx in 0..16 {
                for lz in 0..16 {
                    let (x, z) = (cx * 16 + lx, cz * 16 + lz);
                    let surface = terrain.surface(x, z);
                    let state = column.get(x, surface.height, z);
                    assert_eq!(state >> 4, surface.block, "block at {x},{z}");
                    if let Some(level) = surface.water_level {
                        assert_eq!(column.get(x, level, z) >> 4, WATER);
                        assert_eq!(column.get(x, level + 1, z), 0);
                    }
                }
            }
        }
    }

    #[test]
    fn the_same_seed_gives_the_same_world_and_other_seeds_differ() {
        let a = Terrain::new(1234);
        let b = Terrain::new(1234);
        let c = Terrain::new(-99);
        let heights = |t: &Terrain| (0..32).map(|x| t.height(x * 5, x * 3)).collect::<Vec<_>>();
        assert_eq!(heights(&a), heights(&b));
        assert_ne!(heights(&a), heights(&c));
        assert_eq!(a.spawn_pos(), b.spawn_pos());
    }
}
