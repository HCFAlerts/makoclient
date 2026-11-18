use mako_world::{BlockState, Column, ColumnPos, SECTION_SIZE, Section, SectionPos, World};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scene {
    Hills,
    Caves,
}

impl Scene {
    pub fn name(self) -> &'static str {
        match self {
            Scene::Hills => "hills",
            Scene::Caves => "caves",
        }
    }
}

pub const CAVE_RING_Y: f32 = 41.5;
const CAVE_SURFACE: f32 = 100.0;

pub fn cave_ring_radius(radius: i32) -> f32 {
    radius as f32 * 16.0 * 0.5
}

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

fn unit3(x: i32, y: i32, z: i32, salt: u32) -> f32 {
    unit(x, z ^ y.wrapping_mul(0x27D4_EB2F_u32 as i32), salt)
}

fn value_noise3(x: i32, y: i32, z: i32, cell: i32, salt: u32) -> f32 {
    let (gx, gy, gz) = (x.div_euclid(cell), y.div_euclid(cell), z.div_euclid(cell));
    let fx = smooth(x.rem_euclid(cell) as f32 / cell as f32);
    let fy = smooth(y.rem_euclid(cell) as f32 / cell as f32);
    let fz = smooth(z.rem_euclid(cell) as f32 / cell as f32);
    let corner = |dx, dy, dz| unit3(gx + dx, gy + dy, gz + dz, salt);
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let x00 = lerp(corner(0, 0, 0), corner(1, 0, 0), fx);
    let x10 = lerp(corner(0, 1, 0), corner(1, 1, 0), fx);
    let x01 = lerp(corner(0, 0, 1), corner(1, 0, 1), fx);
    let x11 = lerp(corner(0, 1, 1), corner(1, 1, 1), fx);
    lerp(lerp(x00, x10, fy), lerp(x01, x11, fy), fz)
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

fn is_cave(x: i32, y: i32, z: i32, ring: f32) -> bool {
    let d = ((x as f32 + 0.5).powi(2) + (z as f32 + 0.5).powi(2)).sqrt();
    if (d - ring).abs() < 3.5 && (38..=44).contains(&y) {
        return true;
    }
    let a = value_noise3(x, y, z, 24, 11);
    let b = value_noise3(x, y, z, 24, 12);
    (a - 0.5).abs() < 0.07 && (b - 0.5).abs() < 0.07
}

fn cave_column(cx: i32, cz: i32, ring: f32) -> Column {
    let mut column = Column::empty();
    for lx in 0..SECTION_SIZE {
        for lz in 0..SECTION_SIZE {
            let (x, z) = (cx * 16 + lx as i32, cz * 16 + lz as i32);
            let h = (CAVE_SURFACE + (value_noise(x, z, 32, 5) - 0.5) * 12.0) as i32;
            for y in 0..=h {
                let state = if y == 0 {
                    BEDROCK
                } else if y == h {
                    GRASS
                } else if y > h - 4 {
                    DIRT
                } else if y > 4 && is_cave(x, y, z, ring) {
                    continue;
                } else {
                    STONE
                };
                place(&mut column, lx, y, lz, state);
            }
        }
    }
    column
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

pub fn generate(radius: i32, scene: Scene) -> World {
    let mut world = World::new();
    let ring = cave_ring_radius(radius);
    for cx in -radius..=radius {
        for cz in -radius..=radius {
            let column = match scene {
                Scene::Hills => column(cx, cz),
                Scene::Caves => cave_column(cx, cz, ring),
            };
            world.insert_column(ColumnPos { x: cx, z: cz }, column);
        }
    }
    world.compute_light();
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

pub struct Surface;

impl mako_render::SurfaceSource for Surface {
    fn sample(&self, x: i32, z: i32) -> mako_render::SurfaceSample {
        let top = height(x, z);
        mako_render::SurfaceSample {
            height: top,
            block: if top < SEA { 12 } else { 2 },
            data: 0,
            biome: 1,
            water_level: (top < SEA).then_some(SEA),
            canopy: None,
        }
    }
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
    fn cave_scene_has_a_clear_ring_tunnel_and_solid_rock() {
        let world = generate(4, Scene::Caves);
        let ring = cave_ring_radius(4);
        for step in 0..64 {
            let t = step as f32 / 64.0 * std::f32::consts::TAU;
            let (x, z) = ((ring * t.cos()) as i32, (ring * t.sin()) as i32);
            for y in 39..=43 {
                assert!(world.block(x, y, z).0 < 16, "{x} {y} {z}");
            }
        }
        let mut stone = 0;
        for i in 0..2000 {
            let (x, y, z) = (i % 40 - 20 + 60, 10 + i / 40, (i * 7) % 40 - 20 + 30);
            stone += usize::from(world.block(x, y, z).0 >> 4 == 1);
        }
        assert!(stone > 1500, "{stone}");
    }

    #[test]
    fn terrain_has_water_land_and_plants() {
        let world = generate(3, Scene::Hills);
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
