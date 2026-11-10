use std::time::Instant;

use mako_protocol::chunk::{decode_column, encode_column};
use mako_render::{Mesher, mesh_sections};
use mako_world::{SectionPos, World};
use serde_json::{Value, json};

const REPS: usize = 5;

fn median(mut samples: Vec<f64>) -> f64 {
    samples.sort_by(f64::total_cmp);
    samples[samples.len() / 2]
}

fn timed<T>(f: impl FnOnce() -> T) -> (T, f64) {
    let start = Instant::now();
    let out = f();
    (out, start.elapsed().as_secs_f64() * 1e3)
}

pub fn run(world: &World, positions: &[SectionPos]) -> anyhow::Result<Value> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());

    let mut quads = 0usize;
    let mut non_empty = 0usize;
    let single: Vec<f64> = (0..REPS)
        .map(|_| {
            let mut mesher = Mesher::new();
            let (counts, ms) = timed(|| {
                let mut quads = 0usize;
                let mut non_empty = 0usize;
                for &pos in positions {
                    let mesh = mesher.mesh_section(world, pos);
                    quads += mesh.quad_count();
                    non_empty += usize::from(!mesh.is_empty());
                }
                (quads, non_empty)
            });
            (quads, non_empty) = counts;
            ms
        })
        .collect();
    let single_ms = median(single);

    let parallel: Vec<f64> = (0..REPS)
        .map(|_| timed(|| mesh_sections(world, positions).len()).1)
        .collect();
    let parallel_ms = median(parallel);

    let columns: Vec<_> = world
        .columns()
        .map(|(_, column)| encode_column(column, true, true))
        .collect();
    let bytes: usize = columns.iter().map(|(_, data)| data.len()).sum();
    let decode: Vec<f64> = (0..REPS)
        .map(|_| {
            let (blocks, ms) = timed(|| {
                let mut blocks = 0usize;
                for (mask, data) in &columns {
                    if let Ok(column) = decode_column(data, *mask, true, true) {
                        blocks += column.sections.iter().flatten().count();
                    }
                }
                blocks
            });
            assert!(blocks > 0, "no sections decoded");
            ms
        })
        .collect();
    let decode_ms = median(decode);

    let n = positions.len() as f64;
    Ok(json!({
        "threads": threads,
        "sections": positions.len(),
        "sections_with_geometry": non_empty,
        "quads": quads,
        "mesh_single_thread_ms": single_ms,
        "mesh_single_thread_us_per_section": single_ms * 1e3 / n,
        "mesh_single_thread_us_per_geometry_section": single_ms * 1e3 / non_empty.max(1) as f64,
        "mesh_parallel_ms": parallel_ms,
        "mesh_parallel_us_per_section": parallel_ms * 1e3 / n,
        "mesh_quads_per_s_single": quads as f64 / (single_ms / 1e3),
        "decode_columns": columns.len(),
        "decode_bytes": bytes,
        "decode_ms": decode_ms,
        "decode_mb_per_s": bytes as f64 / 1e6 / (decode_ms / 1e3),
        "decode_columns_per_s": columns.len() as f64 / (decode_ms / 1e3),
    }))
}
