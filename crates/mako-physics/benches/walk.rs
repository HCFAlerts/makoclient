use divan::{Bencher, black_box};
use mako_physics::{Input, Player};
use mako_world::{BlockState, Column, ColumnPos, World};

fn main() {
    divan::main();
}

fn terrain() -> World {
    let mut world = World::new();
    for cx in -4..4 {
        for cz in -4..4 {
            world.insert_column(ColumnPos { x: cx, z: cz }, Column::empty());
        }
    }
    for x in -60..60 {
        for z in -60..60 {
            let h = 63 + (((x * 7 + z * 13) & 15) > 11) as i32;
            for y in 50..=h {
                world.set_block(x, y, z, BlockState::new(1, 0));
            }
        }
    }
    world.set_block(5, 65, 5, BlockState::new(44, 0));
    world.set_block(6, 65, 6, BlockState::new(53, 0));
    world.set_block(7, 65, 7, BlockState::new(85, 0));
    world
}

#[divan::bench]
fn walk_1000_ticks_over_terrain(bencher: Bencher) {
    let world = terrain();
    let input = Input {
        forward: true,
        sprint: true,
        jump: true,
        ..Input::default()
    };
    bencher.bench_local(|| {
        let mut p = Player::new(0.5, 70.0, -50.0, 0.0, 0.0);
        for i in 0..1000 {
            p.set_rotation((i % 360) as f32, 0.0);
            black_box(p.tick(black_box(&world), black_box(&input)));
        }
        black_box(p.x)
    });
}

#[divan::bench]
fn idle_tick(bencher: Bencher) {
    let world = terrain();
    let input = Input::default();
    let mut p = Player::new(0.5, 70.0, 0.5, 0.0, 0.0);
    bencher.bench_local(|| black_box(p.tick(black_box(&world), black_box(&input))));
}
