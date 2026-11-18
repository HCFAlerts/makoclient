use mako_world::World;

use crate::aabb::Aabb;
use crate::boat::collect;

const SHRINK_XZ: f64 = 0.03125;

pub fn push_up_from_blocks(world: &World, bb: &Aabb, scratch: &mut Vec<Aabb>) -> Option<f64> {
    collect(world, &bb.contract(SHRINK_XZ, 0.0, SHRINK_XZ), scratch);
    if scratch.is_empty() {
        return None;
    }
    let top = scratch.iter().fold(0.0_f64, |top, b| top.max(b.max_y));
    Some(top - bb.min_y)
}

#[cfg(test)]
mod tests {
    use mako_world::{BlockState, Column, ColumnPos, World};

    use super::*;
    use crate::combat::entity_box;

    fn stone_floor() -> World {
        let mut world = World::default();
        world.insert_column(ColumnPos { x: 0, z: 0 }, Column::empty());
        for x in 0..16 {
            for z in 0..16 {
                world.set_block(x, 0, z, BlockState::new(1, 0));
                world.set_block(x, 1, z, BlockState::new(1, 0));
            }
        }
        world
    }

    #[test]
    fn a_box_inside_stone_is_lifted_to_the_top_of_the_highest_block() {
        let world = stone_floor();
        let mut scratch = Vec::new();
        let bb = entity_box(8.5, 0.5, 8.5, 0.98, 0.98);
        assert_eq!(push_up_from_blocks(&world, &bb, &mut scratch), Some(1.5));
    }

    #[test]
    fn a_box_resting_on_the_floor_is_not_lifted() {
        let world = stone_floor();
        let mut scratch = Vec::new();
        let bb = entity_box(8.5, 2.0, 8.5, 0.98, 0.98);
        assert_eq!(push_up_from_blocks(&world, &bb, &mut scratch), None);
    }

    #[test]
    fn a_box_that_only_overlaps_by_the_side_shrink_is_not_lifted() {
        let world = stone_floor();
        let mut scratch = Vec::new();
        let bb = entity_box(16.5 - 0.5 + 0.01, 2.0, 8.5, 0.98, 0.98);
        assert_eq!(push_up_from_blocks(&world, &bb, &mut scratch), None);
    }
}
