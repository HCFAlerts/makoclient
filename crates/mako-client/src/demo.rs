use mako_world::inventory::HOTBAR_START;
use mako_world::{
    BlockState, Column, ColumnPos, Inventory, ItemStack, SECTION_SIZE, Section, SectionPos, World,
};

const RADIUS: i32 = 2;
const GROUND: i32 = 60;
const SEA: i32 = 59;
const PLATEAU_X: std::ops::Range<i32> = 0..24;
const PLATEAU_Z: std::ops::Range<i32> = 0..16;

const STONE: BlockState = BlockState::new(1, 0);
const GRASS: BlockState = BlockState::new(2, 0);
const DIRT: BlockState = BlockState::new(3, 0);
const BEDROCK: BlockState = BlockState::new(7, 0);
const WATER: BlockState = BlockState::new(9, 0);
const SAND: BlockState = BlockState::new(12, 0);
const GLASS: BlockState = BlockState::new(20, 0);
const PLANKS: BlockState = BlockState::new(5, 0);
const OAK_STAIRS_SOUTH: BlockState = BlockState::new(53, 2);

pub const SPAWN: (f64, f64, f64, f32, f32) = (1.5, 61.0, 0.5, 0.0, 0.0);

fn height(x: i32, z: i32) -> i32 {
    if PLATEAU_X.contains(&x) && PLATEAU_Z.contains(&z) {
        return GROUND;
    }
    let wave = (x as f32 * 0.17).sin() * (z as f32 * 0.13).cos() * 3.0
        + (x as f32 * 0.05 + z as f32 * 0.07).sin() * 2.0;
    GROUND + wave.round() as i32
}

fn column(cx: i32, cz: i32) -> Column {
    let mut column = Column::empty();
    for lx in 0..SECTION_SIZE as i32 {
        for lz in 0..SECTION_SIZE as i32 {
            let (x, z) = (cx * 16 + lx, cz * 16 + lz);
            let h = height(x, z);
            let shore = h <= SEA;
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
                column.sections[(y >> 4) as usize]
                    .get_or_insert_with(Section::empty)
                    .set(lx as usize, (y & 15) as usize, lz as usize, state);
            }
        }
    }
    column
}

fn tree(world: &mut World, x: i32, z: i32, log: BlockState, leaves: BlockState) {
    let base = GROUND + 1;
    for y in base..base + 5 {
        world.set_block(x, y, z, log);
    }
    for y in base + 2..base + 6 {
        let r: i32 = if y >= base + 5 { 1 } else { 2 };
        for dx in -r..=r {
            for dz in -r..=r {
                let corner = dx.abs() == r && dz.abs() == r;
                if (dx != 0 || dz != 0 || y >= base + 5) && !(corner && y % 2 == 0) {
                    world.set_block(x + dx, y, z + dz, leaves);
                }
            }
        }
    }
}

pub fn demo_world() -> World {
    let mut world = World::new();
    for cx in -RADIUS..=RADIUS {
        for cz in -RADIUS..=RADIUS {
            world.insert_column(ColumnPos { x: cx, z: cz }, column(cx, cz));
        }
    }
    let top = GROUND + 1;

    for i in 0..5 {
        for y in top..top + i {
            world.set_block(1, y, 3 + i, STONE);
        }
        world.set_block(1, top + i, 3 + i, OAK_STAIRS_SOUTH);
    }

    tree(
        &mut world,
        4,
        4,
        BlockState::new(17, 0),
        BlockState::new(18, 0),
    );
    tree(
        &mut world,
        4,
        12,
        BlockState::new(17, 2),
        BlockState::new(18, 2),
    );

    for i in 0..16 {
        world.set_block(8 + i, top, 2, BlockState::new(35, i as u8));
        world.set_block(8 + i, top, 4, BlockState::new(95, i as u8));
        world.set_block(8 + i, top + 1, 4, BlockState::new(95, i as u8));
        world.set_block(8 + i, GROUND, 14, BlockState::new(159, i as u8));
    }

    for x in 10..15 {
        for z in 8..13 {
            world.set_block(x, GROUND, z, PLANKS);
            world.set_block(x, top + 3, z, PLANKS);
            let wall = x == 10 || x == 14 || z == 8 || z == 12;
            if wall {
                for y in top..top + 3 {
                    world.set_block(x, y, z, GLASS);
                }
            }
        }
    }

    for x in 18..22 {
        for z in 8..12 {
            world.set_block(x, GROUND, z, WATER);
            world.set_block(x, GROUND - 1, z, WATER);
        }
    }

    let showcase: [BlockState; 12] = [
        BlockState::new(17, 4),
        BlockState::new(17, 8),
        BlockState::new(61, 3),
        BlockState::new(86, 0),
        BlockState::new(46, 0),
        BlockState::new(47, 0),
        BlockState::new(24, 0),
        BlockState::new(155, 0),
        BlockState::new(89, 0),
        BlockState::new(79, 0),
        BlockState::new(1, 5),
        BlockState::new(58, 0),
    ];
    for (i, state) in showcase.iter().enumerate() {
        world.set_block(8 + i as i32, top, 6, *state);
    }

    let plants: [BlockState; 14] = [
        BlockState::new(37, 0),
        BlockState::new(38, 0),
        BlockState::new(38, 1),
        BlockState::new(38, 4),
        BlockState::new(38, 8),
        BlockState::new(31, 1),
        BlockState::new(31, 2),
        BlockState::new(6, 0),
        BlockState::new(39, 0),
        BlockState::new(40, 0),
        BlockState::new(175, 0),
        BlockState::new(175, 8),
        BlockState::new(175, 4),
        BlockState::new(175, 8),
    ];
    for (i, state) in plants.iter().enumerate() {
        let x = 8 + i as i32;
        match state.id() == 175 && state.meta() & 8 != 0 {
            true => world.set_block(x - 1, top + 1, 15, *state),
            false => world.set_block(x, top, 15, *state),
        };
    }
    fill_hotbar(&mut world.inventory);
    world.compute_light();
    world
}

pub const LIGHTING_SPAWN: (f64, f64, f64, f32, f32) = (14.5, 53.0, 8.5, 90.0, 4.0);

#[cfg(feature = "dev")]
pub const MOVEMENT_SPAWN: (f64, f64, f64, f32, f32) = (8.0, 65.0, -2.0, 0.0, 26.0);

#[cfg(feature = "dev")]
pub fn movement_world() -> World {
    let mut world = World::new();
    for cz in -1..=1 {
        for cx in -1..=1 {
            world.insert_column(ColumnPos { x: cx, z: cz }, Column::empty());
        }
    }
    let mut place = |x, y, z, id, meta| {
        world.set_block(x, y, z, BlockState::new(id, meta));
    };
    for x in -1..=16 {
        for z in -3..=11 {
            place(x, 60, z, 43, 0);
        }
    }
    for x in 1..=5 {
        place(x, 61, 8, 139, u8::from(x % 2 == 0));
    }
    for x in 9..=14 {
        place(x, 61, 8, 160, 3);
    }
    place(15, 61, 8, 20, 0);
    for y in 61..=64 {
        for x in 6..=9 {
            place(x, y, 10, 98, 0);
        }
        place(7, y, 9, 65, 2);
        place(8, y, 9, 106, 1);
    }
    for x in 1..=3 {
        for z in 1..=5 {
            place(x, 60, z, 9, (z - 1) as u8);
        }
    }
    for x in 5..=6 {
        for z in 1..=3 {
            place(x, 60, z, 165, 0);
        }
    }
    for x in 9..=10 {
        for z in 1..=3 {
            place(x, 60, z, 170, 0);
        }
    }
    place(12, 61, 2, 26, 0);
    place(12, 61, 3, 26, 8);
    place(13, 61, 6, 64, 1);
    place(13, 62, 6, 64, 8);
    place(15, 61, 6, 64, 5);
    place(15, 62, 6, 64, 9);
    place(14, 61, 2, 96, 0);
    place(15, 61, 2, 96, 4);
    world.compute_light();
    world
}

const TORCH: BlockState = BlockState::new(50, 5);
const GLOWSTONE: BlockState = BlockState::new(89, 0);
const COBBLE: BlockState = BlockState::new(4, 0);
const TRENCH_X: std::ops::Range<i32> = -6..8;
const TRENCH_Z: std::ops::Range<i32> = 5..12;
const ROOM_X: std::ops::Range<i32> = 8..24;
const ROOF_X: std::ops::Range<i32> = 3..8;
const ROOM_Z: std::ops::Range<i32> = 4..13;

pub fn lighting_world() -> World {
    let mut world = World::new();
    for cx in -RADIUS..=RADIUS {
        for cz in -RADIUS..=RADIUS {
            let mut column = Column::empty();
            for lx in 0..SECTION_SIZE as i32 {
                for lz in 0..SECTION_SIZE as i32 {
                    for y in 0..=GROUND {
                        let state = match y {
                            0 => BEDROCK,
                            GROUND => GRASS,
                            y if y > GROUND - 4 => DIRT,
                            _ => STONE,
                        };
                        column.sections[(y >> 4) as usize]
                            .get_or_insert_with(Section::empty)
                            .set(lx as usize, (y & 15) as usize, lz as usize, state);
                    }
                }
            }
            world.insert_column(ColumnPos { x: cx, z: cz }, column);
        }
    }
    for x in TRENCH_X {
        let floor = GROUND - (x - TRENCH_X.start) * 8 / (TRENCH_X.end - TRENCH_X.start);
        for z in TRENCH_Z {
            for y in floor..=GROUND {
                world.set_block(x, y, z, BlockState::AIR);
            }
        }
    }
    for x in ROOM_X {
        for z in ROOM_Z {
            for y in GROUND - 8..GROUND - 3 {
                world.set_block(x, y, z, BlockState::AIR);
            }
        }
    }
    for x in ROOF_X {
        for z in TRENCH_Z.start - 1..=TRENCH_Z.end {
            world.set_block(x, GROUND + 1, z, COBBLE);
        }
    }
    world.set_block(11, GROUND - 7, 5, TORCH);
    world.set_block(11, GROUND - 8, 10, GLOWSTONE);
    world.set_block(12, GROUND - 5, ROOM_Z.end, GLOWSTONE);
    world.set_block(9, GROUND - 6, ROOM_Z.start - 1, GLOWSTONE);
    world.compute_light();
    world
}

fn fill_hotbar(inventory: &mut Inventory) {
    let hotbar = [
        ItemStack::new(276, 1, 700),
        ItemStack::new(261, 1, 90),
        ItemStack::new(2, 64, 0),
        ItemStack::new(4, 64, 0),
        ItemStack::new(5, 32, 0),
        ItemStack::new(20, 16, 0),
        ItemStack::new(85, 8, 0),
        ItemStack::new(322, 5, 0),
        ItemStack::new(368, 16, 0),
    ];
    for (i, stack) in hotbar.into_iter().enumerate() {
        inventory.set_slot(HOTBAR_START + i, Some(stack));
    }
}

pub fn section_positions(world: &World) -> Vec<SectionPos> {
    let mut out = Vec::new();
    for (pos, column) in world.columns() {
        for (y, section) in column.sections.iter().enumerate() {
            if section.is_some() {
                out.push(SectionPos {
                    x: pos.x,
                    y: y as i32,
                    z: pos.z,
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use mako_render::{SectionMesh, mesh_sections};

    use super::*;

    #[test]
    fn terrain_layers_are_stacked() {
        let world = demo_world();
        assert_eq!(world.block(5, 0, 5), BEDROCK);
        assert_eq!(world.block(5, 30, 5), STONE);
        assert_eq!(world.block(5, 58, 5), DIRT);
        assert_eq!(world.block(5, GROUND, 5), GRASS);
        assert_eq!(world.block(5, GROUND + 20, 5), BlockState::AIR);
        assert_eq!(world.block(19, GROUND, 9), WATER);
    }

    #[test]
    fn demo_meshes_into_every_pass() {
        let world = demo_world();
        let positions = section_positions(&world);
        assert!(!positions.is_empty());
        let meshes: Vec<SectionMesh> = mesh_sections(&world, &positions)
            .into_iter()
            .map(|(_, m)| m)
            .collect();
        for pass in 0..3 {
            assert!(
                meshes.iter().any(|m| !m.pass(pass).is_empty()),
                "pass {pass} is empty"
            );
        }
    }
}
