use divan::{Bencher, black_box};
use mako_integrated_server::Terrain;

fn main() {
    divan::main();
}

fn sweep(bencher: Bencher, generator: u32) {
    let terrain = Terrain::with_generator(2024, generator);
    let mut next = 0i32;
    bencher.bench_local(|| {
        next += 1;
        black_box(terrain.chunk(next % 64 * 3 - 90, next / 64 % 64 * 3 - 90))
    });
}

#[divan::bench]
fn chunk_generator_1(bencher: Bencher) {
    sweep(bencher, 1);
}

#[divan::bench]
fn chunk_generator_2(bencher: Bencher) {
    sweep(bencher, 2);
}
