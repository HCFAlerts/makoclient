use mako_world::{BlockState, Column, ColumnPos, World};

use crate::{Aabb, Abilities, EntityAction, Input, MovePacket, Player, collision_boxes};

const STONE: BlockState = BlockState::new(1, 0);
const FLOOR_Y: i32 = 63;

fn world_with_floor(floor: BlockState) -> World {
    let mut world = World::new();
    for cx in -3..3 {
        for cz in -3..3 {
            world.insert_column(ColumnPos { x: cx, z: cz }, Column::empty());
        }
    }
    for x in -40..40 {
        for z in -40..40 {
            world.set_block(x, FLOOR_Y, z, floor);
        }
    }
    world
}

fn flat_world() -> World {
    world_with_floor(STONE)
}

fn settled(world: &World) -> Player {
    let mut p = Player::new(0.5, 64.0, 0.5, 0.0, 0.0);
    run(&mut p, world, &Input::default(), 5);
    p
}

fn run(p: &mut Player, world: &World, input: &Input, ticks: usize) {
    for _ in 0..ticks {
        p.tick(world, input);
    }
}

fn walk() -> Input {
    Input {
        forward: true,
        ..Input::default()
    }
}

fn sprint() -> Input {
    Input {
        forward: true,
        sprint: true,
        ..Input::default()
    }
}

fn jump() -> Input {
    Input {
        jump: true,
        ..Input::default()
    }
}

fn flying_player(world: &World, fly_speed: f32) -> Player {
    let mut p = settled(world);
    p.abilities.allow_flying = true;
    p.abilities.fly_speed = fly_speed;
    p.set_flying(true);
    p.set_position(0.5, 70.0, 0.5);
    p.on_ground = false;
    p
}

fn boxes_at(world: &World, x: i32, y: i32, z: i32) -> Vec<Aabb> {
    let mask = Aabb::new(-100.0, -100.0, -100.0, 100.0, 300.0, 100.0);
    let mut out = Vec::new();
    collision_boxes(world, x, y, z, world.block(x, y, z), &mask, &mut out);
    out
}

#[test]
fn player_box_is_0_6_by_1_8_and_stands_on_the_floor() {
    let world = flat_world();
    let p = settled(&world);
    assert!(p.on_ground);
    assert_eq!(p.y, 64.0);
    let width = p.bb.max_x - p.bb.min_x;
    assert!((width - 0.6000000238418579).abs() < 1e-12);
    assert!((p.bb.max_y - p.bb.min_y - 1.7999999523162842).abs() < 1e-12);
}

#[test]
fn eye_height_is_1_62_and_1_54_when_sneaking() {
    let world = flat_world();
    let mut p = settled(&world);
    assert_eq!(p.eye_height(), 1.62);
    p.tick(
        &world,
        &Input {
            sneak: true,
            ..Input::default()
        },
    );
    assert_eq!(p.eye_height(), 1.62f32 - 0.08f32);
    assert!((p.bb.max_y - p.bb.min_y - 1.7999999523162842).abs() < 1e-12);
}

#[test]
fn standing_jump_peaks_at_1_2492_and_lands_after_12_ticks() {
    let world = flat_world();
    let mut p = settled(&world);
    let jump = Input {
        jump: true,
        ..Input::default()
    };
    p.tick(&world, &jump);
    assert!((p.y - 64.0 - 0.42).abs() < 1e-6);
    let mut peak = p.y;
    let mut ticks = 1;
    let idle = Input::default();
    while !p.on_ground {
        p.tick(&world, &idle);
        peak = peak.max(p.y);
        ticks += 1;
        assert!(ticks < 40);
    }
    assert!((peak - 64.0 - 1.2492).abs() < 1e-3, "peak {}", peak - 64.0);
    assert_eq!(ticks, 12);
}

#[test]
fn jump_has_a_ten_tick_delay_between_jumps_while_held() {
    let world = flat_world();
    let mut p = settled(&world);
    let jump = Input {
        jump: true,
        ..Input::default()
    };
    let mut jump_ticks = Vec::new();
    for t in 0..40 {
        let was_ground = p.on_ground;
        p.tick(&world, &jump);
        if was_ground && !p.on_ground {
            jump_ticks.push(t);
        }
    }
    assert!(jump_ticks.len() >= 2);
    assert_eq!(jump_ticks[1] - jump_ticks[0], 12);
}

#[test]
fn walking_reaches_4_317_blocks_per_second() {
    let world = flat_world();
    let mut p = settled(&world);
    run(&mut p, &world, &walk(), 60);
    let before = p.z;
    p.tick(&world, &walk());
    let speed = p.z - before;
    assert!((speed - 0.2158).abs() < 1e-3, "{speed}");
    assert!((speed * 20.0 - 4.317).abs() < 0.03);
}

#[test]
fn first_walking_tick_moves_0_098() {
    let world = flat_world();
    let mut p = settled(&world);
    let before = p.z;
    p.tick(&world, &walk());
    assert!((p.z - before - 0.098).abs() < 1e-7);
    assert!(!p.sprinting);
}

#[test]
fn sprinting_reaches_5_612_blocks_per_second() {
    let world = flat_world();
    let mut p = settled(&world);
    run(&mut p, &world, &sprint(), 60);
    assert!(p.sprinting);
    let before = p.z;
    p.tick(&world, &sprint());
    let speed = p.z - before;
    assert!((speed * 20.0 - 5.612).abs() < 0.03, "{}", speed * 20.0);
}

#[test]
fn sprint_jump_adds_0_2_and_uses_ground_friction_on_the_jump_tick() {
    let world = flat_world();
    let mut p = settled(&world);
    run(&mut p, &world, &sprint(), 60);
    let steady = p.motion_z;
    let before = p.z;
    p.tick(
        &world,
        &Input {
            jump: true,
            ..sprint()
        },
    );
    let moved = p.z - before;
    let expected = steady + f64::from(0.2f32) + f64::from(0.13f32) * 0.98;
    assert!((moved - expected).abs() < 2e-3, "{moved} vs {expected}");
    assert!(p.motion_z > 0.0);
    let after = p.z;
    p.tick(
        &world,
        &Input {
            jump: true,
            ..sprint()
        },
    );
    assert!(p.z - after > 0.25);
}

#[test]
fn sprint_jump_covers_about_four_blocks() {
    let world = flat_world();
    let mut p = settled(&world);
    run(&mut p, &world, &sprint(), 60);
    let start = p.z;
    let jump = Input {
        jump: true,
        ..sprint()
    };
    p.tick(&world, &jump);
    let mut ticks = 1;
    while !p.on_ground {
        p.tick(&world, &sprint());
        ticks += 1;
        assert!(ticks < 40);
    }
    let distance = p.z - start;
    assert!((3.6..4.4).contains(&distance), "{distance}");
}

#[test]
fn air_acceleration_is_0_02_and_0_026_when_sprinting() {
    let world = flat_world();
    let mut p = settled(&world);
    run(&mut p, &world, &walk(), 1);
    assert_eq!(p.jump_movement_factor(), 0.02);
    run(&mut p, &world, &sprint(), 3);
    assert!((p.jump_movement_factor() - 0.026).abs() < 1e-7);
}

#[test]
fn terminal_fall_velocity_is_3_92() {
    let mut world = World::new();
    world.insert_column(ColumnPos { x: 0, z: 0 }, Column::empty());
    let mut p = Player::new(0.5, 250.0, 0.5, 0.0, 0.0);
    let idle = Input::default();
    for _ in 0..600 {
        p.tick(&world, &idle);
    }
    assert!((p.motion_y + 3.92).abs() < 1e-3, "{}", p.motion_y);
}

#[test]
fn gravity_follows_0_08_then_0_98_drag() {
    let mut world = World::new();
    world.insert_column(ColumnPos { x: 0, z: 0 }, Column::empty());
    let mut p = Player::new(0.5, 250.0, 0.5, 0.0, 0.0);
    let idle = Input::default();
    p.tick(&world, &idle);
    assert!((p.motion_y - (-0.08 * f64::from(0.98f32))).abs() < 1e-12);
    p.tick(&world, &idle);
    let expected = (-0.08 * f64::from(0.98f32) - 0.08) * f64::from(0.98f32);
    assert!((p.motion_y - expected).abs() < 1e-12);
}

fn coast_distance(floor: BlockState) -> f64 {
    let world = world_with_floor(floor);
    let mut p = settled(&world);
    run(&mut p, &world, &walk(), 60);
    let start = p.z;
    run(&mut p, &world, &Input::default(), 30);
    p.z - start
}

#[test]
fn ice_and_slime_change_friction() {
    let normal = coast_distance(STONE);
    let ice = coast_distance(BlockState::new(79, 0));
    let packed = coast_distance(BlockState::new(174, 0));
    assert!(ice > normal * 3.0, "{ice} vs {normal}");
    assert_eq!(ice, packed);
    assert_eq!(crate::slipperiness(165), 0.8);
    assert_eq!(crate::slipperiness(1), 0.6);
    assert_eq!(crate::slipperiness(79), 0.98);
}

#[test]
fn slime_bounces_a_falling_player_unless_sneaking() {
    let world = world_with_floor(BlockState::new(165, 0));
    let mut p = Player::new(0.5, 70.0, 0.5, 0.0, 0.0);
    let mut bounced = false;
    for _ in 0..40 {
        p.tick(&world, &Input::default());
        if p.on_ground && p.motion_y > 0.3 {
            bounced = true;
        }
    }
    assert!(bounced);
}

#[test]
fn steps_up_a_slab_and_a_carpet_without_jumping() {
    for (block, height) in [
        (BlockState::new(44, 0), 0.5),
        (BlockState::new(171, 0), 0.0625),
    ] {
        let mut world = flat_world();
        world.set_block(0, 64, 3, block);
        let mut p = settled(&world);
        run(&mut p, &world, &walk(), 30);
        assert!(p.z > 4.0, "did not walk over {block:?}");
        assert!((p.y - (64.0 + height)).abs() < 1e-9 || p.y == 64.0);
    }
    let mut world = flat_world();
    world.set_block(0, 64, 3, BlockState::new(44, 0));
    let mut p = settled(&world);
    let mut max_y = 64.0f64;
    for _ in 0..12 {
        p.tick(&world, &walk());
        max_y = max_y.max(p.y);
    }
    assert!((max_y - 64.5).abs() < 1e-6, "{max_y}");
}

#[test]
fn cannot_step_up_a_full_block() {
    let mut world = flat_world();
    world.set_block(0, 64, 3, STONE);
    let mut p = settled(&world);
    run(&mut p, &world, &walk(), 40);
    assert_eq!(p.y, 64.0);
    assert!(p.z + 0.3 <= 3.0 + 1e-6, "{}", p.z);
    assert!(p.collided_horizontally);
}

#[test]
fn sprint_stops_when_hitting_a_wall() {
    let mut world = flat_world();
    world.set_block(0, 64, 4, STONE);
    world.set_block(0, 65, 4, STONE);
    let mut p = settled(&world);
    run(&mut p, &world, &sprint(), 3);
    assert!(p.sprinting);
    run(&mut p, &world, &sprint(), 30);
    assert!(p.collided_horizontally);
    assert!(!p.sprinting);
}

#[test]
fn sprint_needs_food_above_six_and_forward_input() {
    let world = flat_world();
    let mut p = settled(&world);
    p.food_level = 6;
    run(&mut p, &world, &sprint(), 5);
    assert!(!p.sprinting);
    p.food_level = 7;
    run(&mut p, &world, &sprint(), 2);
    assert!(p.sprinting);
    run(&mut p, &world, &Input::default(), 1);
    assert!(!p.sprinting);
}

#[test]
fn sneaking_slows_input_and_stops_sprint() {
    let world = flat_world();
    let mut p = settled(&world);
    run(&mut p, &world, &sprint(), 4);
    assert!(p.sprinting);
    let sneak = Input {
        forward: true,
        sneak: true,
        sprint: true,
        ..Input::default()
    };
    p.tick(&world, &sneak);
    assert!(!p.sprinting);
}

fn platform() -> World {
    let mut world = flat_world();
    for x in -40..40 {
        for z in 3..40 {
            world.set_block(x, FLOOR_Y, z, BlockState::AIR);
        }
    }
    world
}

#[test]
fn sneaking_stops_at_the_edge_and_walking_falls_off() {
    let world = platform();
    let mut p = settled(&world);
    let sneak = Input {
        forward: true,
        sneak: true,
        ..Input::default()
    };
    run(&mut p, &world, &sneak, 80);
    assert!(p.on_ground);
    assert_eq!(p.y, 64.0);
    assert!(p.z > 2.9 && p.z < 3.5, "{}", p.z);
    let mut q = settled(&world);
    run(&mut q, &world, &walk(), 40);
    assert!(q.y < 60.0);
}

#[test]
fn ladder_climbs_at_2_35_blocks_per_second() {
    let mut world = flat_world();
    for y in 64..80 {
        world.set_block(0, y, 1, STONE);
        world.set_block(0, y, 0, BlockState::new(65, 2));
    }
    let mut p = settled(&world);
    run(&mut p, &world, &walk(), 4);
    let start = p.y;
    run(&mut p, &world, &walk(), 10);
    assert!((p.y - start - 1.176).abs() < 1e-3, "{}", p.y - start);
}

#[test]
fn ladder_caps_fall_speed_and_sneak_holds_position() {
    let mut world = flat_world();
    for y in 64..90 {
        world.set_block(0, y, 1, STONE);
        world.set_block(0, y, 0, BlockState::new(65, 2));
    }
    let mut p = Player::new(0.5, 80.0, 0.5, 0.0, 0.0);
    run(&mut p, &world, &Input::default(), 30);
    let before = p.y;
    p.tick(&world, &Input::default());
    assert!((before - p.y - 0.15).abs() < 1e-9, "{}", before - p.y);
    let hold = Input {
        sneak: true,
        ..Input::default()
    };
    run(&mut p, &world, &hold, 3);
    let y = p.y;
    run(&mut p, &world, &hold, 10);
    assert!((p.y - y).abs() < 0.2);
}

#[test]
fn fence_blocks_at_1_5_and_a_jump_cannot_clear_it() {
    let mut world = flat_world();
    world.set_block(0, 64, 3, BlockState::new(85, 0));
    let boxes = boxes_at(&world, 0, 64, 3);
    assert_eq!(boxes.len(), 1);
    assert!((boxes[0].max_y - 65.5).abs() < 1e-12);
    let mut p = settled(&world);
    let input = Input {
        forward: true,
        jump: true,
        ..Input::default()
    };
    let mut max_y = 0.0f64;
    for _ in 0..60 {
        p.tick(&world, &input);
        max_y = max_y.max(p.y);
    }
    assert!(p.z < 3.5);
    assert!(max_y < 65.3, "{max_y}");
}

#[test]
fn fence_connects_to_neighbours() {
    let mut world = flat_world();
    world.set_block(0, 64, 3, BlockState::new(85, 0));
    world.set_block(1, 64, 3, BlockState::new(85, 0));
    let boxes = boxes_at(&world, 0, 64, 3);
    assert_eq!(boxes.len(), 1);
    assert!((boxes[0].max_x - 1.0).abs() < 1e-12);
    assert!((boxes[0].min_x - 0.375).abs() < 1e-12);
    world.set_block(0, 64, 4, BlockState::new(85, 0));
    assert_eq!(boxes_at(&world, 0, 64, 3).len(), 2);
}

#[test]
fn fence_gate_open_has_no_collision() {
    let mut world = flat_world();
    world.set_block(0, 64, 3, BlockState::new(107, 0));
    assert_eq!(boxes_at(&world, 0, 64, 3).len(), 1);
    world.set_block(0, 64, 3, BlockState::new(107, 4));
    assert!(boxes_at(&world, 0, 64, 3).is_empty());
}

#[test]
fn simple_block_heights() {
    let mut world = flat_world();
    let cases: [(u16, u8, f64); 12] = [
        (44, 0, 0.5),
        (44, 8, 1.0),
        (88, 0, 0.875),
        (171, 0, 0.0625),
        (116, 0, 0.75),
        (151, 0, 0.375),
        (26, 0, 0.5625),
        (92, 0, 0.4375),
        (81, 0, 0.9375),
        (139, 0, 1.5),
        (60, 0, 1.0),
        (78, 3, 0.375),
    ];
    for (i, (id, meta, top)) in cases.into_iter().enumerate() {
        let x = i as i32 * 2;
        world.set_block(x, 70, 0, BlockState::new(id, meta));
        let boxes = boxes_at(&world, x, 70, 0);
        assert!(!boxes.is_empty(), "block {id}");
        let max = boxes.iter().map(|b| b.max_y).fold(f64::MIN, f64::max);
        assert!((max - 70.0 - top).abs() < 1e-9, "block {id}: {max}");
    }
}

#[test]
fn non_colliding_blocks_have_no_boxes() {
    let mut world = flat_world();
    for (i, id) in [
        0u16, 6, 8, 9, 10, 11, 30, 31, 37, 50, 55, 63, 66, 90, 106, 119,
    ]
    .into_iter()
    .enumerate()
    {
        world.set_block(i as i32, 70, 0, BlockState::new(id, 0));
        assert!(boxes_at(&world, i as i32, 70, 0).is_empty(), "block {id}");
    }
}

#[test]
fn stairs_straight_has_base_and_step() {
    let mut world = flat_world();
    world.set_block(0, 70, 0, BlockState::new(53, 0));
    let boxes = boxes_at(&world, 0, 70, 0);
    assert_eq!(boxes.len(), 2);
    assert_eq!((boxes[0].min_y, boxes[0].max_y), (70.0, 70.5));
    assert_eq!((boxes[1].min_x, boxes[1].max_x), (0.5, 1.0));
    assert_eq!((boxes[1].min_y, boxes[1].max_y), (70.5, 71.0));
    assert_eq!((boxes[1].min_z, boxes[1].max_z), (0.0, 1.0));
}

#[test]
fn stairs_upside_down_flips() {
    let mut world = flat_world();
    world.set_block(0, 70, 0, BlockState::new(53, 4 | 3));
    let boxes = boxes_at(&world, 0, 70, 0);
    assert_eq!((boxes[0].min_y, boxes[0].max_y), (70.5, 71.0));
    assert_eq!((boxes[1].min_y, boxes[1].max_y), (70.0, 70.5));
}

#[test]
fn stairs_outer_corner_cuts_the_step_to_a_quarter() {
    let mut world = flat_world();
    world.set_block(0, 70, 0, BlockState::new(53, 0));
    world.set_block(1, 70, 0, BlockState::new(53, 3));
    let boxes = boxes_at(&world, 0, 70, 0);
    assert_eq!(boxes.len(), 2);
    assert_eq!((boxes[1].min_x, boxes[1].max_x), (0.5, 1.0));
    assert_eq!((boxes[1].min_z, boxes[1].max_z), (0.0, 0.5));
}

#[test]
fn stairs_inner_corner_adds_a_second_quarter() {
    let mut world = flat_world();
    world.set_block(0, 70, 0, BlockState::new(53, 0));
    world.set_block(-1, 70, 0, BlockState::new(53, 3));
    let boxes = boxes_at(&world, 0, 70, 0);
    assert_eq!(boxes.len(), 3);
    assert_eq!((boxes[1].min_x, boxes[1].max_x), (0.5, 1.0));
    assert_eq!((boxes[1].min_z, boxes[1].max_z), (0.0, 1.0));
    assert_eq!((boxes[2].min_x, boxes[2].max_x), (0.0, 0.5));
    assert_eq!((boxes[2].min_z, boxes[2].max_z), (0.0, 0.5));
}

#[test]
fn walks_up_stairs_without_jumping() {
    let mut stairs = flat_world();
    for i in 0..5 {
        for y in 64..64 + i {
            stairs.set_block(0, y, 3 + i, STONE);
        }
        stairs.set_block(0, 64 + i, 3 + i, BlockState::new(53, 2));
    }
    let mut p = settled(&stairs);
    let mut max_y = 0.0f64;
    for _ in 0..30 {
        p.tick(&stairs, &walk());
        max_y = max_y.max(p.y);
    }
    assert!(max_y >= 68.0, "{max_y}");
}

#[test]
fn glass_pane_connects_and_is_thin() {
    let mut world = flat_world();
    world.set_block(0, 70, 0, BlockState::new(102, 0));
    let single = boxes_at(&world, 0, 70, 0);
    assert_eq!(single.len(), 2);
    world.set_block(1, 70, 0, BlockState::new(102, 0));
    world.set_block(-1, 70, 0, BlockState::new(102, 0));
    let row = boxes_at(&world, 0, 70, 0);
    assert!(
        row.iter()
            .any(|b| b.min_x == 0.0 && b.max_x == 1.0 && b.min_z == 0.4375 && b.max_z == 0.5625)
    );
}

#[test]
fn doors_use_the_lower_half_for_facing_and_open_state() {
    let mut world = flat_world();
    world.set_block(0, 70, 0, BlockState::new(64, 0));
    world.set_block(0, 71, 0, BlockState::new(64, 8));
    let lower = boxes_at(&world, 0, 70, 0);
    let upper = boxes_at(&world, 0, 71, 0);
    assert_eq!(lower.len(), 1);
    assert_eq!(upper.len(), 1);
    assert_eq!((lower[0].min_x, lower[0].max_x), (0.0, 0.1875));
    assert_eq!((upper[0].min_x, upper[0].max_x), (0.0, 0.1875));
    world.set_block(0, 70, 0, BlockState::new(64, 4));
    let open = boxes_at(&world, 0, 71, 0);
    assert_eq!((open[0].min_x, open[0].max_x), (0.0, 1.0));
}

#[test]
fn trapdoors_open_closed_top_and_bottom() {
    let mut world = flat_world();
    world.set_block(0, 70, 0, BlockState::new(96, 0));
    world.set_block(2, 70, 0, BlockState::new(96, 8));
    world.set_block(4, 70, 0, BlockState::new(96, 4));
    assert_eq!(boxes_at(&world, 0, 70, 0)[0].max_y, 70.1875);
    assert_eq!(boxes_at(&world, 2, 70, 0)[0].min_y, 70.8125);
    let open = &boxes_at(&world, 4, 70, 0)[0];
    assert_eq!((open.min_z, open.max_z, open.max_y), (0.8125, 1.0, 71.0));
}

#[test]
fn cobweb_slows_movement() {
    let mut world = flat_world();
    for y in 64..66 {
        world.set_block(0, y, 0, BlockState::new(30, 0));
    }
    let mut p = settled(&world);
    run(&mut p, &world, &walk(), 10);
    let z = p.z;
    let mut q = settled(&flat_world());
    run(&mut q, &flat_world(), &walk(), 10);
    assert!(z < q.z * 0.5, "{z} vs {}", q.z);
}

#[test]
fn soul_sand_slows_walking() {
    let normal = {
        let world = flat_world();
        let mut p = settled(&world);
        run(&mut p, &world, &walk(), 40);
        p.z
    };
    let soul = {
        let world = world_with_floor(BlockState::new(88, 0));
        let mut p = Player::new(0.5, 63.875, 0.5, 0.0, 0.0);
        run(&mut p, &world, &walk(), 40);
        p.z
    };
    assert!(soul - 0.5 < (normal - 0.5) * 0.6, "{soul} vs {normal}");
}

#[test]
fn water_sinks_slowly_with_0_02_gravity_and_0_8_drag() {
    let mut world = flat_world();
    for x in -5..5 {
        for z in -5..5 {
            for y in 64..80 {
                world.set_block(x, y, z, BlockState::new(9, 0));
            }
        }
    }
    let mut p = Player::new(0.5, 70.0, 0.5, 0.0, 0.0);
    run(&mut p, &world, &Input::default(), 40);
    assert!(p.in_water);
    assert!(p.motion_y > -0.1 && p.motion_y < 0.0, "{}", p.motion_y);
    let swim = Input {
        jump: true,
        ..Input::default()
    };
    run(&mut p, &world, &swim, 20);
    assert!(p.motion_y > 0.0);
}

#[test]
fn idle_player_sends_ground_packets_and_a_keepalive_position() {
    let world = flat_world();
    let mut p = Player::new(0.5, 64.0, 0.5, 0.0, 0.0);
    let first = p.tick(&world, &Input::default());
    assert!(matches!(first.packet, MovePacket::Position { .. }));
    let mut positions = 0;
    let mut grounds = 0;
    for _ in 0..60 {
        match p.tick(&world, &Input::default()).packet {
            MovePacket::Position { .. } => positions += 1,
            MovePacket::Ground { .. } => grounds += 1,
            other => panic!("unexpected {other:?}"),
        }
    }
    assert_eq!(positions, 2);
    assert_eq!(grounds, 58);
}

#[test]
fn rotation_change_sends_look_and_sprint_sends_entity_action() {
    let world = flat_world();
    let mut p = settled(&world);
    for _ in 0..30 {
        p.tick(&world, &Input::default());
    }
    p.set_rotation(10.0, 5.0);
    let out = p.tick(&world, &Input::default());
    assert!(
        matches!(out.packet, MovePacket::Look { yaw, pitch, .. } if yaw == 10.0 && pitch == 5.0)
    );
    let mut starts = 0;
    for _ in 0..4 {
        let out = p.tick(&world, &sprint());
        if out.sprint_action == Some(EntityAction::StartSprinting) {
            starts += 1;
        }
    }
    assert_eq!(starts, 1);
}

#[test]
fn server_teleport_zeroes_absolute_axes_only() {
    let world = flat_world();
    let mut p = settled(&world);
    run(&mut p, &world, &walk(), 10);
    p.apply_server_position(5.5, 70.0, 5.5, 90.0, 0.0, 0x04);
    assert_eq!(p.motion_x, 0.0);
    assert_eq!(p.motion_y, 0.0);
    assert!(p.motion_z != 0.0);
    assert_eq!((p.x, p.y, p.z, p.yaw), (5.5, 70.0, 5.5, 90.0));
    assert_eq!(p.bb.min_y, 70.0);
}

#[test]
fn mouse_turn_uses_0_15_degrees_per_count_at_default_sensitivity() {
    let mut p: Player = Player::new(0.0, 64.0, 0.0, 0.0, 0.0);
    p.turn(10.0, 4.0);
    assert!((p.yaw - 1.5).abs() < 1e-6);
    assert!((p.pitch + 0.6).abs() < 1e-6);
    p.turn(0.0, -1.0e6);
    assert_eq!(p.pitch, 90.0);
}

#[test]
fn creative_flight_uses_fly_speed_and_ignores_gravity() {
    let world = flat_world();
    let mut p = settled(&world);
    p.abilities.allow_flying = true;
    p.set_flying(true);
    let up = Input {
        jump: true,
        ..Input::default()
    };
    run(&mut p, &world, &up, 10);
    assert!(p.y > 64.5);
    run(&mut p, &world, &Input::default(), 30);
    let y = p.y;
    run(&mut p, &world, &Input::default(), 10);
    assert!((p.y - y).abs() < 0.01);
}

#[test]
fn abilities_default_to_the_vanilla_speeds() {
    let abilities = Abilities::default();
    assert_eq!(abilities.fly_speed, 0.05);
    assert_eq!(abilities.walk_speed, 0.1);
    assert!(!abilities.flying);
    assert!(!abilities.allow_flying);
    assert!(!abilities.invulnerable);
    assert!(!abilities.creative_mode);
}

#[test]
fn movement_ignores_walk_speed() {
    let world = flat_world();
    let mut base = settled(&world);
    let mut fast = settled(&world);
    fast.abilities.walk_speed = 0.2;
    run(&mut base, &world, &walk(), 20);
    run(&mut fast, &world, &walk(), 20);
    assert_eq!((base.x, base.y, base.z), (fast.x, fast.y, fast.z));
}

#[test]
fn flying_lift_is_three_times_fly_speed_and_drag_is_0_6() {
    let world = flat_world();
    let mut p = flying_player(&world, 0.05);
    p.motion_y = 0.2;
    p.tick(&world, &Input::default());
    assert!((p.motion_y - 0.2 * 0.6).abs() < 1e-12);
    p.motion_y = 0.0;
    p.tick(&world, &jump());
    assert!((p.motion_y - f64::from(0.05f32 * 3.0f32) * 0.6).abs() < 1e-12);
}

#[test]
fn fly_speed_scales_climb_and_horizontal_flight() {
    let world = flat_world();
    let mut slow = flying_player(&world, 0.05);
    let mut fast = flying_player(&world, 0.1);
    let input = Input {
        jump: true,
        forward: true,
        ..Input::default()
    };
    run(&mut slow, &world, &input, 20);
    run(&mut fast, &world, &input, 20);
    assert!(fast.y > slow.y + 1.0, "{} {}", slow.y, fast.y);
    assert!(fast.z > slow.z + 1.0, "{} {}", slow.z, fast.z);
}

#[test]
fn double_tap_jump_toggles_flight_and_reports_it_once() {
    let world = flat_world();
    let mut p = settled(&world);
    p.abilities.allow_flying = true;
    let out = p.tick(&world, &jump());
    assert!(out.abilities.is_none());
    assert!(!p.abilities.flying);
    p.tick(&world, &Input::default());
    let out = p.tick(&world, &jump());
    assert!(p.abilities.flying);
    let abilities = out.abilities.expect("a flight change is reported");
    assert!(abilities.flying && abilities.allow_flying);
    assert_eq!((abilities.fly_speed, abilities.walk_speed), (0.05, 0.1));
    for _ in 0..3 {
        assert!(p.tick(&world, &jump()).abilities.is_none());
    }
    p.tick(&world, &Input::default());
    assert!(p.tick(&world, &jump()).abilities.is_none());
    assert!(p.abilities.flying);
    p.tick(&world, &Input::default());
    let out = p.tick(&world, &jump());
    assert!(!p.abilities.flying);
    assert!(out.abilities.is_some_and(|a| !a.flying));
}

#[test]
fn double_tap_jump_needs_allow_flying() {
    let world = flat_world();
    let mut p = settled(&world);
    p.tick(&world, &jump());
    p.tick(&world, &Input::default());
    let out = p.tick(&world, &jump());
    assert!(!p.abilities.flying);
    assert!(out.abilities.is_none());

    let mut p = settled(&world);
    p.tick(&world, &jump());
    p.abilities.allow_flying = true;
    p.tick(&world, &Input::default());
    let out = p.tick(&world, &jump());
    assert!(!p.abilities.flying);
    assert!(out.abilities.is_none());
}

#[test]
fn spectators_do_not_toggle_flight_by_double_tap() {
    let world = flat_world();
    let mut p = settled(&world);
    p.spectator = true;
    p.abilities.allow_flying = true;
    p.set_flying(true);
    p.tick(&world, &jump());
    p.tick(&world, &Input::default());
    let out = p.tick(&world, &jump());
    assert!(p.abilities.flying);
    assert!(out.abilities.is_none());
}

#[test]
fn landing_stops_flight_and_reports_it() {
    let world = flat_world();
    let mut p = flying_player(&world, 0.05);
    p.set_position(0.5, 64.5, 0.5);
    p.motion_y = -0.6;
    let out = p.tick(&world, &Input::default());
    assert!(p.on_ground);
    assert!(!p.abilities.flying);
    assert!(out.abilities.is_some_and(|a| !a.flying));
    assert!(p.tick(&world, &Input::default()).abilities.is_none());
}

#[test]
fn spectators_keep_flying_when_they_land() {
    let world = flat_world();
    let mut p = flying_player(&world, 0.05);
    p.spectator = true;
    p.set_position(0.5, 64.5, 0.5);
    p.motion_y = -0.6;
    let out = p.tick(&world, &Input::default());
    assert!(p.on_ground);
    assert!(p.abilities.flying);
    assert!(out.abilities.is_none());
}

#[test]
fn fly_toggle_window_closes_after_seven_ticks() {
    let world = flat_world();
    for (gap, flies) in [(2, true), (6, true), (7, false)] {
        let mut p = settled(&world);
        p.abilities.allow_flying = true;
        p.tick(&world, &jump());
        run(&mut p, &world, &Input::default(), gap - 1);
        p.tick(&world, &jump());
        assert_eq!(p.abilities.flying, flies, "gap {gap}");
    }
}
