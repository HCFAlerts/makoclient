use mako_physics::{Aabb, blocks_movement, floor_double};
use mako_render::daylight::{brightness, celestial_angle};
use mako_world::World;

use super::species::Species;
use super::walk::{Shape, bounds, box_is_clear, column_loaded};
use crate::survival::Rng;

pub const HOSTILE_CAP: usize = 70;
pub const PASSIVE_CAP: usize = 10;
pub const CAP_CHUNKS: usize = 256;
pub const SPAWN_AREA_RADIUS: i32 = 8;
pub const MIN_PLAYER_DISTANCE: f64 = 24.0;
pub const SPAWN_RING: (f64, f64) = (24.0, 48.0);
pub const FAR_DESPAWN: f64 = 128.0;
pub const NEAR_DESPAWN: f64 = 32.0;
pub const NEAR_DESPAWN_ODDS: u32 = 800;
pub const NEAR_DESPAWN_AGE: u32 = 600;
pub const HOSTILE_LIGHT: u8 = 7;
pub const PASSIVE_LIGHT: u8 = 9;
pub const PASSIVE_CYCLE: u64 = 400;
pub const CHUNK_PACK_ODDS: u32 = 10;
pub const PACK_SIZE: u32 = 4;
pub const HOSTILE_PACK_SIZE: u32 = 4;
const PACK_SPREAD: i32 = 5;
const GRASS: u16 = 2;
const SCAN_UP: i32 = 16;
const SCAN_DOWN: i32 = 24;
const HOSTILE_ATTEMPTS: usize = 3;
const CHUNK_TRIES: u32 = 6;

#[derive(Debug, Clone, PartialEq)]
pub struct Pack {
    pub species: Species,
    pub spots: Vec<[f64; 3]>,
}

pub fn cap(base: usize, chunks: usize) -> usize {
    base * chunks / CAP_CHUNKS
}

pub fn spawn_area_chunks(world: &World, at: [f64; 3]) -> usize {
    let (cx, cz) = (floor_double(at[0]) >> 4, floor_double(at[2]) >> 4);
    let mut chunks = 0;
    for z in cz - SPAWN_AREA_RADIUS..=cz + SPAWN_AREA_RADIUS {
        for x in cx - SPAWN_AREA_RADIUS..=cx + SPAWN_AREA_RADIUS {
            if world.column(mako_world::ColumnPos { x, z }).is_some() {
                chunks += 1;
            }
        }
    }
    chunks
}

pub fn sky_darkness(time: u64) -> u8 {
    ((1.0 - brightness(celestial_angle(time as f64))) * 11.0) as u8
}

pub fn is_day(time: u64) -> bool {
    brightness(celestial_angle(time as f64)) > 0.5
}

pub fn light_at(world: &World, x: i32, y: i32, z: i32, darkness: u8) -> u8 {
    world
        .block_light_at(x, y, z)
        .max(world.sky_light_at(x, y, z).saturating_sub(darkness))
}

fn is_liquid(id: u16) -> bool {
    matches!(id, 8..=11)
}

fn floor_ok(world: &World, x: i32, y: i32, z: i32) -> bool {
    let id = world.block(x, y, z).id();
    blocks_movement(id) && !is_liquid(id)
}

fn space_ok(world: &World, x: i32, y: i32, z: i32) -> bool {
    let id = world.block(x, y, z).id();
    !blocks_movement(id) && !is_liquid(id)
}

pub fn settle_y(world: &World, x: i32, z: i32, near: i32, up: i32, down: i32) -> Option<i32> {
    ((near - down).max(1)..=(near + up).min(250))
        .rev()
        .find(|&y| {
            floor_ok(world, x, y - 1, z) && space_ok(world, x, y, z) && space_ok(world, x, y + 1, z)
        })
}

fn weighted(rng: &mut Rng, pool: &[Species]) -> Species {
    let total: u32 = pool.iter().map(|species| species.weight()).sum();
    let mut roll = rng.below(total);
    for species in pool {
        if roll < species.weight() {
            return *species;
        }
        roll -= species.weight();
    }
    pool[0]
}

fn room_for(world: &World, species: Species, spot: [f64; 3], scratch: &mut Vec<Aabb>) -> bool {
    let (width, height) = species.size();
    let shape = Shape {
        half: width / 2.0,
        height,
    };
    box_is_clear(world, &bounds(spot, shape), scratch)
}

pub fn hostile_site(
    world: &World,
    species: Species,
    cell: [i32; 3],
    player: [f64; 3],
    darkness: u8,
    scratch: &mut Vec<Aabb>,
) -> bool {
    let [x, y, z] = cell;
    let spot = [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5];
    let from_player = (spot[0] - player[0]).powi(2)
        + (spot[1] - player[1]).powi(2)
        + (spot[2] - player[2]).powi(2);
    from_player >= MIN_PLAYER_DISTANCE * MIN_PLAYER_DISTANCE
        && floor_ok(world, x, y - 1, z)
        && space_ok(world, x, y, z)
        && space_ok(world, x, y + 1, z)
        && light_at(world, x, y, z, darkness) <= HOSTILE_LIGHT
        && room_for(world, species, spot, scratch)
}

pub fn passive_site(
    world: &World,
    species: Species,
    cell: [i32; 3],
    darkness: u8,
    scratch: &mut Vec<Aabb>,
) -> bool {
    let [x, y, z] = cell;
    let spot = [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5];
    world.block(x, y - 1, z).id() == GRASS
        && space_ok(world, x, y, z)
        && space_ok(world, x, y + 1, z)
        && light_at(world, x, y, z, darkness) >= PASSIVE_LIGHT
        && room_for(world, species, spot, scratch)
}

fn offset(rng: &mut Rng) -> i32 {
    rng.below(PACK_SPREAD as u32) as i32 - rng.below(PACK_SPREAD as u32) as i32
}

pub fn hostile_pack(
    world: &World,
    rng: &mut Rng,
    player: [f64; 3],
    darkness: u8,
    scratch: &mut Vec<Aabb>,
) -> Option<Pack> {
    for _ in 0..HOSTILE_ATTEMPTS {
        let angle = rng.unit() * std::f64::consts::TAU;
        let radius = SPAWN_RING.0 + rng.unit() * (SPAWN_RING.1 - SPAWN_RING.0);
        let x = floor_double(player[0] + angle.cos() * radius);
        let z = floor_double(player[2] + angle.sin() * radius);
        if !column_loaded(world, f64::from(x), f64::from(z)) {
            continue;
        }
        let near = floor_double(player[1]) + rng.below(2 * SCAN_UP as u32) as i32 - SCAN_UP;
        let Some(y) = settle_y(world, x, z, near, SCAN_UP, SCAN_DOWN) else {
            continue;
        };
        let species = weighted(rng, &Species::HOSTILE);
        if !hostile_site(world, species, [x, y, z], player, darkness, scratch) {
            continue;
        }
        let mut spots = vec![[f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5]];
        for _ in 1..rng.between(1, HOSTILE_PACK_SIZE) {
            let px = x + offset(rng);
            let pz = z + offset(rng);
            if let Some(py) = settle_y(world, px, pz, y, 2, 3)
                && hostile_site(world, species, [px, py, pz], player, darkness, scratch)
            {
                spots.push([f64::from(px) + 0.5, f64::from(py), f64::from(pz) + 0.5]);
            }
        }
        return Some(Pack { species, spots });
    }
    None
}

pub fn passive_pack(
    world: &World,
    rng: &mut Rng,
    origin: [i32; 3],
    darkness: u8,
    scratch: &mut Vec<Aabb>,
) -> Option<Pack> {
    let species = weighted(rng, &Species::PASSIVE);
    let mut spots = Vec::new();
    let (mut x, mut z) = (origin[0], origin[2]);
    for _ in 0..PACK_SIZE {
        x += offset(rng);
        z += offset(rng);
        if let Some(y) = settle_y(world, x, z, origin[1], 3, 4)
            && passive_site(world, species, [x, y, z], darkness, scratch)
        {
            spots.push([f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5]);
        }
    }
    (!spots.is_empty()).then_some(Pack { species, spots })
}

pub fn chunk_pack(
    world: &World,
    rng: &mut Rng,
    chunk: (i32, i32),
    darkness: u8,
    scratch: &mut Vec<Aabb>,
) -> Option<Pack> {
    if !rng.one_in(CHUNK_PACK_ODDS) {
        return None;
    }
    for _ in 0..CHUNK_TRIES {
        let x = chunk.0 * 16 + rng.below(16) as i32;
        let z = chunk.1 * 16 + rng.below(16) as i32;
        let top = (1..255).rev().find(|&y| !world.block(x, y, z).is_air())?;
        if world.block(x, top, z).id() != GRASS {
            continue;
        }
        if let Some(pack) = passive_pack(world, rng, [x, top + 1, z], darkness, scratch) {
            return Some(pack);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use mako_world::BlockState;

    use super::super::testing::flat;
    use super::*;

    #[test]
    fn night_is_dark_and_noon_is_bright() {
        assert_eq!(sky_darkness(6000), 0);
        assert_eq!(sky_darkness(18000), 11);
        assert!(is_day(6000));
        assert!(!is_day(18000));
    }

    #[test]
    fn caps_scale_with_the_loaded_area() {
        assert_eq!(cap(HOSTILE_CAP, 256), 70);
        assert_eq!(cap(PASSIVE_CAP, 256), 10);
        assert_eq!(cap(HOSTILE_CAP, 121), 33);
        assert_eq!(cap(PASSIVE_CAP, 121), 4);
    }

    #[test]
    fn a_far_view_does_not_raise_the_caps() {
        let mut world = World::new();
        for x in -40..=40 {
            for z in -40..=40 {
                world.insert_column(mako_world::ColumnPos { x, z }, mako_world::Column::empty());
            }
        }
        assert_eq!(spawn_area_chunks(&world, [8.0, 64.0, 8.0]), 17 * 17);
        assert_eq!(spawn_area_chunks(&world, [-40.0 * 16.0, 64.0, 8.0]), 9 * 17);
    }

    #[test]
    fn hostiles_need_darkness_and_distance() {
        let world = flat(3);
        let mut scratch = Vec::new();
        let player = [0.5, 64.0, 0.5];
        let far = [30, 64, 0];
        assert!(!hostile_site(
            &world,
            Species::Zombie,
            far,
            player,
            0,
            &mut scratch
        ));
        assert!(hostile_site(
            &world,
            Species::Zombie,
            far,
            player,
            11,
            &mut scratch
        ));
        let near = [10, 64, 0];
        assert!(!hostile_site(
            &world,
            Species::Zombie,
            near,
            player,
            11,
            &mut scratch
        ));
    }

    #[test]
    fn hostiles_need_a_solid_floor_and_free_space() {
        let mut world = flat(3);
        let mut scratch = Vec::new();
        let player = [0.5, 64.0, 0.5];
        assert!(!hostile_site(
            &world,
            Species::Zombie,
            [30, 65, 0],
            player,
            11,
            &mut scratch
        ));
        world.set_block(30, 65, 0, BlockState::new(1, 0));
        assert!(!hostile_site(
            &world,
            Species::Zombie,
            [30, 64, 0],
            player,
            11,
            &mut scratch
        ));
        world.set_block(30, 65, 0, BlockState::AIR);
        world.set_block(30, 63, 0, BlockState::new(9, 0));
        assert!(!hostile_site(
            &world,
            Species::Zombie,
            [30, 64, 0],
            player,
            11,
            &mut scratch
        ));
    }

    #[test]
    fn block_light_keeps_monsters_away_at_night() {
        let world = flat(3);
        assert_eq!(light_at(&world, 5, 64, 5, 11), 4);
        assert_eq!(light_at(&world, 5, 64, 5, 0), 15);
    }

    #[test]
    fn passives_need_grass_and_light() {
        let mut world = flat(3);
        let mut scratch = Vec::new();
        assert!(passive_site(
            &world,
            Species::Pig,
            [5, 64, 5],
            0,
            &mut scratch
        ));
        assert!(!passive_site(
            &world,
            Species::Pig,
            [5, 64, 5],
            11,
            &mut scratch
        ));
        world.set_block(5, 63, 5, BlockState::new(3, 0));
        assert!(!passive_site(
            &world,
            Species::Pig,
            [5, 64, 5],
            0,
            &mut scratch
        ));
    }

    #[test]
    fn a_hostile_pack_keeps_its_distance_and_is_one_species() {
        let world = flat(3);
        let mut rng = Rng::new(7);
        let mut scratch = Vec::new();
        let player = [0.5, 64.0, 0.5];
        let mut found = 0;
        for _ in 0..40 {
            if let Some(pack) = hostile_pack(&world, &mut rng, player, 11, &mut scratch) {
                found += 1;
                assert!(pack.species.is_hostile());
                assert!(!pack.spots.is_empty() && pack.spots.len() <= HOSTILE_PACK_SIZE as usize);
                for spot in &pack.spots {
                    let d = (spot[0] - player[0]).hypot(spot[2] - player[2]);
                    assert!(d >= MIN_PLAYER_DISTANCE - 0.01, "{d}");
                }
            }
        }
        assert!(found > 0);
        assert!(hostile_pack(&world, &mut rng, player, 0, &mut scratch).is_none());
    }

    #[test]
    fn chunk_packs_are_rare_passive_and_on_grass() {
        let world = flat(1);
        let mut rng = Rng::new(11);
        let mut scratch = Vec::new();
        let mut packs = 0;
        for _ in 0..400 {
            if let Some(pack) = chunk_pack(&world, &mut rng, (0, 0), 0, &mut scratch) {
                packs += 1;
                assert!(!pack.species.is_hostile());
                assert!(pack.spots.len() <= PACK_SIZE as usize);
                for spot in &pack.spots {
                    assert_eq!(spot[1], 64.0);
                }
            }
        }
        assert!((10..120).contains(&packs), "{packs}");
    }
}
