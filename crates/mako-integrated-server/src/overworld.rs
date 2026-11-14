use crate::blocks::{BEDROCK, LEAVES, SANDSTONE, STONE, TALLGRASS, encode_state};
use crate::chunk::ChunkColumn;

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

pub fn height(x: i32, z: i32) -> i32 {
    let n = noise(x, z, 64, 1) * 0.55 + noise(x, z, 24, 2) * 0.3 + noise(x, z, 8, 3) * 0.15;
    (BASE + (n - 0.5) * 2.0 * AMPLITUDE) as i32
}

pub fn spawn_pos() -> [f64; 3] {
    for radius in 0..64 {
        let mut x: i32 = -radius;
        while x <= radius {
            let mut z: i32 = -radius;
            while z <= radius {
                let edge = x.abs() == radius || z.abs() == radius;
                let top = height(x, z);
                if edge && top >= SEA && !tree_here(x, z, top) {
                    return [f64::from(x) + 0.5, f64::from(top) + 1.0, f64::from(z) + 0.5];
                }
                z += 1;
            }
            x += 1;
        }
    }
    [0.5, f64::from(height(0, 0)) + 1.0, 0.5]
}

pub fn chunk(cx: i32, cz: i32) -> ChunkColumn {
    let mut column = ChunkColumn::air(cx, cz);
    for local_x in 0..16 {
        for local_z in 0..16 {
            let x = cx * 16 + local_x;
            let z = cz * 16 + local_z;
            let top = height(x, z).clamp(1, 128);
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
                } else if cave(x, y, z, top) {
                    0
                } else {
                    encode_state(ore(x, y, z), 0)
                };
                if state != 0 {
                    column.set(x, y, z, state);
                }
            }
            if tree_here(x, z, top) {
                tree(&mut column, x, z, top);
            } else if !shore && hash(x, 1, z, 4).is_multiple_of(11) {
                column.set(x, top + 1, z, encode_state(TALLGRASS, 1));
            }
        }
    }
    column
}

fn tree(column: &mut ChunkColumn, x: i32, z: i32, top: i32) {
    for y in top + 1..top + 5 {
        column.set(x, y, z, encode_state(LOG, 0));
    }
    for y in top + 3..top + 6 {
        for dx in -1..=1 {
            for dz in -1..=1 {
                if dx == 0 && dz == 0 && y < top + 5 {
                    continue;
                }
                column.set(x + dx, y, z + dz, encode_state(LEAVES, 0));
            }
        }
    }
}

fn tree_here(x: i32, z: i32, top: i32) -> bool {
    let local_x = x.rem_euclid(16);
    let local_z = z.rem_euclid(16);
    top >= SEA
        && (2..14).contains(&local_x)
        && (2..14).contains(&local_z)
        && hash(x, 0, z, 9).is_multiple_of(53)
}

fn ore(x: i32, y: i32, z: i32) -> u16 {
    let roll = hash(x, y, z, 6);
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

fn cave(x: i32, y: i32, z: i32, surface: i32) -> bool {
    if y <= 4 || y >= surface.saturating_sub(3) {
        return false;
    }
    (noise3(x, y, z, 10, 11) - 0.5).abs() < 0.07
}

fn noise3(x: i32, y: i32, z: i32, cell: i32, salt: u32) -> f32 {
    let gx = x.div_euclid(cell);
    let gy = y.div_euclid(cell);
    let gz = z.div_euclid(cell);
    let fx = fade(x.rem_euclid(cell) as f32 / cell as f32);
    let fy = fade(y.rem_euclid(cell) as f32 / cell as f32);
    let fz = fade(z.rem_euclid(cell) as f32 / cell as f32);
    let corner = [
        unit3(gx, gy, gz, salt),
        unit3(gx + 1, gy, gz, salt),
        unit3(gx, gy + 1, gz, salt),
        unit3(gx + 1, gy + 1, gz, salt),
        unit3(gx, gy, gz + 1, salt),
        unit3(gx + 1, gy, gz + 1, salt),
        unit3(gx, gy + 1, gz + 1, salt),
        unit3(gx + 1, gy + 1, gz + 1, salt),
    ];
    let x00 = corner[0] + (corner[1] - corner[0]) * fx;
    let x10 = corner[2] + (corner[3] - corner[2]) * fx;
    let x01 = corner[4] + (corner[5] - corner[4]) * fx;
    let x11 = corner[6] + (corner[7] - corner[6]) * fx;
    let y0 = x00 + (x10 - x00) * fy;
    let y1 = x01 + (x11 - x01) * fy;
    y0 + (y1 - y0) * fz
}

fn noise(x: i32, z: i32, cell: i32, salt: u32) -> f32 {
    let gx = x.div_euclid(cell);
    let gz = z.div_euclid(cell);
    let fx = fade(x.rem_euclid(cell) as f32 / cell as f32);
    let fz = fade(z.rem_euclid(cell) as f32 / cell as f32);
    let a = unit(gx, gz, salt);
    let b = unit(gx + 1, gz, salt);
    let c = unit(gx, gz + 1, salt);
    let d = unit(gx + 1, gz + 1, salt);
    let top = a + (b - a) * fx;
    let bottom = c + (d - c) * fx;
    top + (bottom - top) * fz
}

fn fade(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn unit(x: i32, z: i32, salt: u32) -> f32 {
    unit3(x, 0, z, salt)
}

fn unit3(x: i32, y: i32, z: i32, salt: u32) -> f32 {
    (hash(x, y, z, salt) >> 8) as f32 / 16_777_216.0
}

fn hash(x: i32, y: i32, z: i32, salt: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1)
        ^ (z as u32).wrapping_mul(0x85EB_CA77)
        ^ (y as u32).wrapping_mul(0xC2B2_AE35)
        ^ salt;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terrain_has_bedrock_and_a_surface() {
        let column = chunk(0, 0);
        assert_eq!(column.get(0, 0, 0), encode_state(BEDROCK, 0));
        let top = height(0, 0);
        let surface = column.get(0, top, 0);
        assert!(
            surface == encode_state(GRASS, 0)
                || surface == encode_state(SAND, 0)
                || surface == encode_state(WATER, 0)
        );
        let spawn = spawn_pos();
        assert!(spawn[1] > 2.0);
    }
}
