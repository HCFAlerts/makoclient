use std::sync::Arc;
use std::time::Instant;

use divan::{Bencher, black_box};
use mako_integrated_server::{PrewarmedArena, SandboxConfig, WOOL, encode_state, restore_cow};

fn main() {
    divan::main();
}

fn baked() -> Arc<PrewarmedArena> {
    match PrewarmedArena::bake(&SandboxConfig::default()) {
        Ok(arena) => arena,
        Err(error) => panic!("bake failed: {error}"),
    }
}

#[divan::bench]
fn decompress(bencher: Bencher) {
    let arena = baked();
    let bytes = arena.compressed().to_vec();
    bencher.bench_local(|| PrewarmedArena::load_compressed(black_box(&bytes)).ok());
}

#[divan::bench]
fn reset_one_chunk(bencher: Bencher) {
    let arena = baked();
    let template = match arena.chunk(0, 0) {
        Some(chunk) => chunk,
        None => panic!("missing chunk"),
    };
    bencher.bench_local(|| {
        let mut live = Arc::clone(&template);
        {
            let chunk = Arc::make_mut(&mut live);
            chunk.set(0, 65, 0, encode_state(WOOL, 0));
        }
        let started = Instant::now();
        restore_cow(&template, &mut live);
        black_box((started.elapsed(), live.get(0, 64, 0)))
    });
}
