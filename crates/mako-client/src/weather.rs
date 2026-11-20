use mako_physics::blocks_movement;
use mako_render::RainColumn;
use mako_world::World;
use mako_world::biome::{Precipitation, precipitation};

pub const FANCY_RADIUS: i32 = 10;
pub const FAST_RADIUS: i32 = 5;
const REFRESH_SECONDS: f32 = 0.4;

pub fn rain_radius(fancy: bool) -> i32 {
    if fancy { FANCY_RADIUS } else { FAST_RADIUS }
}

fn stops_rain(id: u16) -> bool {
    blocks_movement(id) || matches!(id, 8..=11)
}

pub fn collect_columns(world: &World, eye: [f32; 3], radius: i32, out: &mut Vec<RainColumn>) {
    out.clear();
    let (cx, cz) = (eye[0].floor() as i32, eye[2].floor() as i32);
    for z in cz - radius..=cz + radius {
        for x in cx - radius..=cx + radius {
            let Some(top) = world.precipitation_height(x, z, stops_rain) else {
                continue;
            };
            let kind = precipitation(world.biome_at(x, z), top);
            if kind == Precipitation::None {
                continue;
            }
            out.push(RainColumn {
                x,
                z,
                top,
                snow: kind == Precipitation::Snow,
                sky: world.sky_light_at(x, top, z),
                block: world.block_light_at(x, top, z),
            });
        }
    }
}

#[derive(Debug, Default)]
pub struct RainCache {
    columns: Vec<RainColumn>,
    cell: Option<(i32, i32)>,
    age: f32,
    wet: bool,
}

impl RainCache {
    pub fn columns(&self) -> &[RainColumn] {
        &self.columns
    }

    pub fn clear(&mut self) {
        self.columns.clear();
        self.cell = None;
        self.age = 0.0;
        self.wet = false;
    }

    pub fn refresh(
        &mut self,
        world: &World,
        eye: [f32; 3],
        radius: i32,
        raining: bool,
        dt: f32,
    ) -> bool {
        if !raining {
            let changed = self.wet;
            self.clear();
            return changed;
        }
        let cell = (eye[0].floor() as i32, eye[2].floor() as i32);
        self.age += dt;
        if self.wet && self.cell == Some(cell) && self.age < REFRESH_SECONDS {
            return false;
        }
        collect_columns(world, eye, radius, &mut self.columns);
        self.cell = Some(cell);
        self.age = 0.0;
        self.wet = true;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mako_world::{BlockState, Column, ColumnPos};

    fn floor_world(biome: u8) -> World {
        let mut world = World::new();
        for cx in -2..2 {
            for cz in -2..2 {
                let mut column = Column::empty();
                column.biomes = Some(Box::new([biome; 256]));
                world.insert_column(ColumnPos { x: cx, z: cz }, column);
            }
        }
        for x in -32..32 {
            for z in -32..32 {
                world.set_block(x, 60, z, BlockState::new(1, 0));
            }
        }
        world
    }

    #[test]
    fn fast_graphics_halve_the_rain_radius() {
        assert_eq!(rain_radius(true), 10);
        assert_eq!(rain_radius(false), 5);
        let world = floor_world(1);
        let mut out = Vec::new();
        collect_columns(&world, [0.5, 62.0, 0.5], rain_radius(false), &mut out);
        assert_eq!(out.len(), 121);
    }

    #[test]
    fn a_square_of_columns_is_collected_around_the_eye() {
        let world = floor_world(1);
        let mut out = Vec::new();
        collect_columns(&world, [0.5, 62.0, 0.5], 5, &mut out);
        assert_eq!(out.len(), 121);
        assert!(out.iter().all(|c| c.top == 61 && !c.snow));
        assert!(out.iter().any(|c| (c.x, c.z) == (-5, 5)));
    }

    #[test]
    fn snow_biomes_snow_and_deserts_stay_dry() {
        let mut out = Vec::new();
        collect_columns(&floor_world(12), [0.5, 62.0, 0.5], 2, &mut out);
        assert_eq!(out.len(), 25);
        assert!(out.iter().all(|c| c.snow));
        collect_columns(&floor_world(2), [0.5, 62.0, 0.5], 2, &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn a_roof_lifts_the_rain_off_the_ground_and_unloaded_columns_are_skipped() {
        let mut world = floor_world(1);
        world.set_block(1, 70, 1, BlockState::new(5, 0));
        world.set_block(2, 62, 2, BlockState::new(9, 0));
        let mut out = Vec::new();
        collect_columns(&world, [0.5, 62.0, 0.5], 3, &mut out);
        let top = |x: i32, z: i32| out.iter().find(|c| (c.x, c.z) == (x, z)).map(|c| c.top);
        assert_eq!(top(1, 1), Some(71));
        assert_eq!(top(2, 2), Some(63));
        assert_eq!(top(0, 0), Some(61));
        collect_columns(&world, [100.5, 62.0, 100.5], 3, &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn the_cache_only_refreshes_when_needed() {
        let world = floor_world(1);
        let mut cache = RainCache::default();
        let eye = [0.5, 62.0, 0.5];
        assert!(!cache.refresh(&world, eye, 3, false, 0.1));
        assert!(cache.refresh(&world, eye, 3, true, 0.016));
        assert_eq!(cache.columns().len(), 49);
        assert!(!cache.refresh(&world, eye, 3, true, 0.016));
        assert!(cache.refresh(&world, [1.5, 62.0, 0.5], 3, true, 0.016));
        assert!(!cache.refresh(&world, [1.5, 62.0, 0.5], 3, true, 0.1));
        assert!(cache.refresh(&world, [1.5, 62.0, 0.5], 3, true, REFRESH_SECONDS));
        assert!(cache.refresh(&world, [1.5, 62.0, 0.5], 3, false, 0.1));
        assert!(cache.columns().is_empty());
        assert!(!cache.refresh(&world, [1.5, 62.0, 0.5], 3, false, 0.1));
    }
}
