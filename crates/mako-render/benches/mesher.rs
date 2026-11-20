use divan::{Bencher, black_box};
use mako_render::biome_colors::BiomeColors;
use mako_render::{Mesher, mesh_sections};
use mako_world::{BlockState, Column, ColumnPos, SECTION_VOLUME, Section, SectionPos, World};

fn main() {
    divan::main();
}

fn section_from(f: impl Fn(usize, usize, usize) -> BlockState) -> Section {
    let mut blocks = Box::new([BlockState::AIR; SECTION_VOLUME]);
    for y in 0..16 {
        for z in 0..16 {
            for x in 0..16 {
                blocks[Section::index(x, y, z)] = f(x, y, z);
            }
        }
    }
    Section::from_states(blocks)
}

fn terrain(cx: i32, cz: i32) -> Section {
    section_from(|x, y, z| {
        let wx = (cx * 16 + x as i32) as f32;
        let wz = (cz * 16 + z as i32) as f32;
        let h = (8.0 + 2.5 * (wx * 0.31).sin() + 2.0 * (wz * 0.23).cos()) as usize;
        match y.cmp(&h) {
            std::cmp::Ordering::Greater => BlockState::AIR,
            std::cmp::Ordering::Equal => {
                if (x * 7 + z * 13) % 11 == 0 {
                    BlockState::new(38, 0)
                } else {
                    BlockState::new(2, 0)
                }
            }
            std::cmp::Ordering::Less if y + 4 > h => BlockState::new(3, 0),
            std::cmp::Ordering::Less => BlockState::new(1, 0),
        }
    })
}

fn world_with(sections: impl Fn(i32, i32) -> Section, radius: i32) -> World {
    let mut world = World::new();
    for cx in -radius..=radius {
        for cz in -radius..=radius {
            let mut column = Column::empty();
            column.sections[0] = Some(sections(cx, cz));
            world.insert_column(ColumnPos { x: cx, z: cz }, column);
        }
    }
    world.compute_light();
    world
}

const ORIGIN: SectionPos = SectionPos { x: 0, y: 0, z: 0 };

#[divan::bench]
fn full_random_solid_section(bencher: Bencher) {
    let world = world_with(
        |_, _| {
            section_from(|x, y, z| {
                let h = ((x * 73856093) ^ (y * 19349663) ^ (z * 83492791)) >> 3;
                let id = [1u16, 3, 4, 5, 12][h % 5];
                BlockState::new(id, 0)
            })
        },
        1,
    );
    let mut mesher = Mesher::new();
    bencher.bench_local(|| mesher.mesh_section(black_box(&world), ORIGIN));
}

#[divan::bench]
fn terrain_section(bencher: Bencher) {
    let world = world_with(terrain, 1);
    let mut mesher = Mesher::new();
    bencher.bench_local(|| mesher.mesh_section(black_box(&world), ORIGIN));
}

#[divan::bench]
fn terrain_section_with_biome_colors(bencher: Bencher) {
    let map = || mako_assets::Image {
        width: 256,
        height: 256,
        rgba: (0..256 * 256 * 4).map(|i| (i % 251) as u8).collect(),
    };
    let Some(colors) = BiomeColors::from_images(&map(), &map()) else {
        return;
    };
    let colors: &'static BiomeColors = Box::leak(Box::new(colors));
    let world = world_with(terrain, 1);
    let mut mesher = Mesher::new().with_biome_colors(colors);
    bencher.bench_local(|| mesher.mesh_section(black_box(&world), ORIGIN));
}

#[divan::bench]
fn all_air_section(bencher: Bencher) {
    let world = world_with(|_, _| Section::empty(), 1);
    let mut mesher = Mesher::new();
    bencher.bench_local(|| mesher.mesh_section(black_box(&world), ORIGIN));
}

#[divan::bench]
fn mesh_256_terrain_sections_parallel(bencher: Bencher) {
    let world = world_with(terrain, 8);
    let positions: Vec<SectionPos> = (-8..8)
        .flat_map(|x| (-8..8).map(move |z| SectionPos { x, y: 0, z }))
        .collect();
    assert_eq!(positions.len(), 256);
    bencher.bench_local(|| mesh_sections(black_box(&world), black_box(&positions)));
}
