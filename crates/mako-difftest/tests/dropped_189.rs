use std::error::Error;
use std::path::Path;
use std::process::Command;

use mako_physics::{
    Aabb, DroppedItem, copy_offsets, item_bob, item_spin_degrees, orb_color, stack_copies,
};
use mako_world::World;

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

const TICKS: usize = 160;

fn oracle(mode: &str) -> Result<Vec<u8>> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/DropOracle.java");
    let output = Command::new("java")
        .arg("--source")
        .arg("17")
        .arg(source)
        .arg(mode)
        .output()
        .map_err(|error| format!("Java 17+ JDK is required for differential tests: {error}"))?;
    assert!(
        output.status.success(),
        "Java oracle failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(output.stdout)
}

fn word<const N: usize>(bytes: &[u8]) -> [u8; N] {
    let mut out = [0; N];
    out.copy_from_slice(&bytes[..N]);
    out
}

fn float(bytes: &[u8]) -> f32 {
    f32::from_bits(u32::from_be_bytes(word(bytes)))
}

fn int(bytes: &[u8]) -> i32 {
    i32::from_be_bytes(word(bytes))
}

fn double(bytes: &[u8]) -> f64 {
    f64::from_bits(u64::from_be_bytes(word(bytes)))
}

#[test]
fn item_bob_and_spin_match_java_bit_for_bit() -> Result {
    let bytes = oracle("look")?;
    assert_eq!(bytes.len(), 4096 * 16);
    for record in bytes.as_chunks::<16>().0.iter() {
        let (age, hover) = (float(&record[0..]), float(&record[4..]));
        assert_eq!(
            item_bob(age, hover).to_bits(),
            float(&record[8..]).to_bits(),
            "bob at age {age} hover {hover}"
        );
        assert_eq!(
            item_spin_degrees(age, hover).to_bits(),
            float(&record[12..]).to_bits(),
            "spin at age {age} hover {hover}"
        );
    }
    Ok(())
}

#[test]
fn stack_copies_and_block_offsets_match_java() -> Result {
    let bytes = oracle("copies")?;
    let (counts, offsets) = bytes.split_at(65 * 8);
    for record in counts.as_chunks::<8>().0.iter() {
        let size = int(&record[0..]);
        assert_eq!(
            stack_copies(size as u8) as i32,
            int(&record[4..]),
            "copies for a stack of {size}"
        );
    }
    assert_eq!(offsets.len(), 5 * 5 * 3 * 4);
    for (index, block) in offsets.as_chunks::<60>().0.iter().enumerate() {
        let copies = index + 1;
        let ours = copy_offsets(copies, false);
        for (copy, row) in block.as_chunks::<12>().0.iter().enumerate() {
            for axis in 0..3 {
                assert_eq!(
                    ours[copy][axis].to_bits(),
                    float(&row[axis * 4..]).to_bits(),
                    "{copies} copies, copy {copy}, axis {axis}"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn orb_colour_matches_java() -> Result {
    let bytes = oracle("color")?;
    assert_eq!(bytes.len(), 2048 * 12);
    for record in bytes.as_chunks::<12>().0.iter() {
        let age = float(&record[0..]);
        let [red, green, blue] = orb_color(age);
        assert_eq!(i32::from(red), int(&record[4..]), "red at age {age}");
        assert_eq!(green, 255);
        assert_eq!(i32::from(blue), int(&record[8..]), "blue at age {age}");
    }
    Ok(())
}

#[test]
fn item_and_orb_flight_with_the_player_pull_matches_java() -> Result {
    let bytes = oracle("flight")?;
    let starts: [([f64; 3], [i16; 3]); 4] = [
        ([1.5, 70.0, 1.5], [800, 1200, -400]),
        ([0.5, 64.0, 0.5], [-8000, 0, 8000]),
        ([10.25, 80.5, -3.75], [0, -3000, 0]),
        ([-5.0, 66.0, 5.0], [12000, 6000, -12000]),
    ];
    let targets: [[f64; 3]; 5] = [
        [4.5, 70.8, 1.5],
        [0.5, 64.8, 3.5],
        [10.0, 80.0, -3.0],
        [-5.0, 60.0, 5.5],
        [200.0, 70.0, 200.0],
    ];
    let world = World::new();
    let mut scratch: Vec<Aabb> = Vec::new();
    let record = 1 + TICKS * 48;
    assert_eq!(bytes.len(), starts.len() * targets.len() * 2 * record);
    let mut at = 0;
    for (position, velocity) in starts {
        for target in targets {
            for orb in [false, true] {
                let block = &bytes[at..at + record];
                at += record;
                assert_eq!(block[0], u8::from(orb));
                let mut item = if orb {
                    DroppedItem::spawn_orb(position)
                } else {
                    DroppedItem::spawn(position, None)
                };
                item.set_velocity(velocity);
                for tick in 0..TICKS {
                    item.tick_pulled(&world, &mut scratch, orb.then_some(target));
                    let row = &block[1 + tick * 48..];
                    let got = [item.position(), item.motion()].concat();
                    for (index, value) in got.iter().enumerate() {
                        assert_eq!(
                            value.to_bits(),
                            double(&row[index * 8..]).to_bits(),
                            "orb {orb} from {position:?} to {target:?}: tick {tick} field {index}: {value} != {}",
                            double(&row[index * 8..])
                        );
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
fn the_pickup_reach_box_matches_java_at_every_edge() -> Result {
    let bytes = oracle("grab")?;
    assert_eq!(bytes.len(), 2 * 81 * 57 * 21 * 5);
    let player = Aabb::new(-0.3, 0.0, -0.3, 0.3, 1.8, 0.3);
    let reach = player.expand(1.0, 0.5, 1.0);
    let mut touching = 0;
    for record in bytes.as_chunks::<5>().0.iter() {
        let orb = record[0] == 1;
        let [x, y, z] = [record[1], record[2], record[3]].map(|v| f64::from(v as i8) * 0.0625);
        let (half, height) = if orb { (0.25, 0.5) } else { (0.125, 0.25) };
        let item = Aabb::new(x - half, y, z - half, x + half, y + height, z + half);
        let expected = record[4] == 1;
        assert_eq!(
            reach.intersects(&item),
            expected,
            "orb {orb} at {x} {y} {z}"
        );
        touching += usize::from(expected);
    }
    assert!(touching > 1000);
    Ok(())
}
