use mako_world::{BlockState, Column, ColumnPos, SECTION_SIZE, Section, SectionPos, World};

const SEA: i32 = 63;
const BASE: f32 = 64.0;
const AMPLITUDE: f32 = 26.0;

const STONE: BlockState = BlockState::new(1, 0);
const GRASS: BlockState = BlockState::new(2, 0);
const DIRT: BlockState = BlockState::new(3, 0);
const BEDROCK: BlockState = BlockState::new(7, 0);
const WATER: BlockState = BlockState::new(9, 0);
const SAND: BlockState = BlockState::new(12, 0);
const LOG: BlockState = BlockState::new(17, 0);
const LEAVES: BlockState = BlockState::new(18, 0);
const TALL_GRASS: BlockState = BlockState::new(31, 1);
const POPPY: BlockState = BlockState::new(38, 0);

fn hash(x: i32, z: i32, salt: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (z as u32).wrapping_mul(0x85EB_CA77) ^ salt;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}

fn unit(x: i32, z: i32, salt: u32) -> f32 {
    (hash(x, z, salt) >> 8) as f32 / (1u32 << 24) as f32
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn value_noise(x: i32, z: i32, cell: i32, salt: u32) -> f32 {
    let (gx, gz) = (x.div_euclid(cell), z.div_euclid(cell));
    let fx = smooth(x.rem_euclid(cell) as f32 / cell as f32);
    let fz = smooth(z.rem_euclid(cell) as f32 / cell as f32);
    let a = unit(gx, gz, salt);
    let b = unit(gx + 1, gz, salt);
    let c = unit(gx, gz + 1, salt);
    let d = unit(gx + 1, gz + 1, salt);
    let top = a + (b - a) * fx;
    let bottom = c + (d - c) * fx;
    top + (bottom - top) * fz
}

pub fn height(x: i32, z: i32) -> i32 {
    let n = value_noise(x, z, 64, 1) * 0.55
        + value_noise(x, z, 24, 2) * 0.3
        + value_noise(x, z, 8, 3) * 0.15;
    (BASE + (n - 0.5) * 2.0 * AMPLITUDE) as i32
}

fn place(column: &mut Column, x: usize, y: i32, z: usize, state: BlockState) {
    if (0..256).contains(&y) {
        column.sections[(y >> 4) as usize]
            .get_or_insert_with(Section::empty)
            .set(x, (y & 15) as usize, z, state);
    }
}

fn tree(column: &mut Column, x: usize, z: usize, top: i32) {
    for y in top + 1..top + 6 {
        place(column, x, y, z, LOG);
    }
    for y in top + 3..top + 7 {
        let r: i32 = if y >= top + 6 { 1 } else { 2 };
        for dx in -r..=r {
            for dz in -r..=r {
                let corner = dx.abs() == r && dz.abs() == r;
                if (dx != 0 || dz != 0 || y >= top + 6) && !(corner && y % 2 == 0) {
                    place(
                        column,
                        (x as i32 + dx) as usize,
                        y,
                        (z as i32 + dz) as usize,
                        LEAVES,
                    );
                }
            }
        }
    }
}

pub fn column(cx: i32, cz: i32) -> Column {
    let mut column = Column::empty();
    for lx in 0..SECTION_SIZE {
        for lz in 0..SECTION_SIZE {
            let (x, z) = (cx * 16 + lx as i32, cz * 16 + lz as i32);
            let h = height(x, z);
            let shore = h <= SEA + 1;
            for y in 0..=h.max(SEA) {
                let state = if y == 0 {
                    BEDROCK
                } else if y > h {
                    WATER
                } else if y <= h - 4 {
                    STONE
                } else if shore {
                    SAND
                } else if y == h {
                    GRASS
                } else {
                    DIRT
                };
                place(&mut column, lx, y, lz, state);
            }
            if shore {
                continue;
            }
            let roll = unit(x, z, 7);
            if (2..14).contains(&lx) && (2..14).contains(&lz) && roll < 0.012 {
                tree(&mut column, lx, lz, h);
            } else if roll < 0.10 {
                place(&mut column, lx, h + 1, lz, TALL_GRASS);
            } else if roll < 0.12 {
                place(&mut column, lx, h + 1, lz, POPPY);
            }
        }
    }
    column
}

pub fn generate(radius: i32) -> World {
    let mut world = World::new();
    for cx in -radius..=radius {
        for cz in -radius..=radius {
            world.insert_column(ColumnPos { x: cx, z: cz }, column(cx, cz));
        }
    }
    world
}

pub fn section_positions(world: &World) -> Vec<SectionPos> {
    let mut out: Vec<SectionPos> = world
        .columns()
        .flat_map(|(pos, column)| {
            column
                .sections
                .iter()
                .enumerate()
                .filter(|(_, section)| section.is_some())
                .map(move |(y, _)| SectionPos {
                    x: pos.x,
                    y: y as i32,
                    z: pos.z,
                })
        })
        .collect();
    out.sort_by_key(|p| (p.x, p.z, p.y));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generation_is_deterministic() {
        let a = column(3, -2);
        let b = column(3, -2);
        for (sa, sb) in a.sections.iter().zip(&b.sections) {
            match (sa, sb) {
                (Some(sa), Some(sb)) => assert_eq!(sa.blocks()[..], sb.blocks()[..]),
                (None, None) => {}
                _ => panic!("sections differ"),
            }
        }
    }

    #[test]
    fn terrain_has_water_land_and_plants() {
        let world = generate(3);
        let (mut water, mut grass, mut plants) = (0, 0, 0);
        for (_, column) in world.columns() {
            for section in column.sections.iter().flatten() {
                for state in section.blocks().iter() {
                    match state.id() {
                        9 => water += 1,
                        2 => grass += 1,
                        31 | 38 => plants += 1,
                        _ => {}
                    }
                }
            }
        }
        assert!(water > 0 && grass > 0 && plants > 0);
    }
}
