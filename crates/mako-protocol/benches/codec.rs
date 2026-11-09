use divan::{Bencher, black_box};
use mako_protocol::FrameCodec;
use mako_protocol::chunk::{decode_column, encode_column};
use mako_protocol::codec::{read_var_int, write_var_int};
use mako_world::{BlockState, Column, Section};

fn main() {
    divan::main();
}

#[divan::bench(args = [1, 300, 70_000, i32::MAX, -1])]
fn var_int_write(bencher: Bencher, value: i32) {
    let mut out = Vec::with_capacity(8);
    bencher.bench_local(|| {
        out.clear();
        write_var_int(&mut out, black_box(value));
    });
}

#[divan::bench(args = [1, 300, 70_000, i32::MAX, -1])]
fn var_int_read(bencher: Bencher, value: i32) {
    let mut bytes = Vec::new();
    write_var_int(&mut bytes, value);
    bencher.bench_local(|| read_var_int(&mut black_box(bytes.as_slice())));
}

fn chunk_like_payload() -> Vec<u8> {
    (0..64 * 1024).map(|i| ((i * 7) % 13) as u8).collect()
}

fn full_column() -> Column {
    let mut column = Column::empty();
    for (index, slot) in column.sections.iter_mut().enumerate() {
        let mut states = Box::new([BlockState::AIR; 4096]);
        for (i, state) in states.iter_mut().enumerate() {
            *state = BlockState::new(((i * 7 + index) % 200) as u16, (i % 16) as u8);
        }
        *slot = Some(Section::from_states(states));
    }
    column.biomes = Some(Box::new([1; 256]));
    column
}

#[divan::bench]
fn chunk_decode_full_column(bencher: Bencher) {
    let (mask, data) = encode_column(&full_column(), true, true);
    bencher.bench_local(|| decode_column(black_box(&data), mask, true, true));
}

#[divan::bench]
fn chunk_decode_full_column_no_sky(bencher: Bencher) {
    let (mask, data) = encode_column(&full_column(), true, false);
    bencher.bench_local(|| decode_column(black_box(&data), mask, true, false));
}

#[divan::bench]
fn frame_roundtrip_uncompressed(bencher: Bencher) {
    let codec = FrameCodec::new();
    let payload = chunk_like_payload();
    let mut wire = Vec::new();
    bencher.bench_local(|| {
        wire.clear();
        codec.encode(black_box(&payload), &mut wire)?;
        codec.read_frame(&mut wire.as_slice())
    });
}

#[divan::bench]
fn frame_roundtrip_compressed(bencher: Bencher) {
    let mut codec = FrameCodec::new();
    codec.set_compression(256);
    let payload = chunk_like_payload();
    let mut wire = Vec::new();
    bencher.bench_local(|| {
        wire.clear();
        codec.encode(black_box(&payload), &mut wire)?;
        codec.read_frame(&mut wire.as_slice())
    });
}
