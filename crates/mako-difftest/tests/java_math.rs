use std::error::Error;
use std::path::Path;
use std::process::Command;

use mako_physics::{CinematicCamera, Player};

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

fn oracle(mode: &str, record_size: usize, records: usize) -> Result<Vec<u8>> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/MathOracle.java");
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
    assert_eq!(output.stdout.len(), record_size * records);
    Ok(output.stdout)
}

#[test]
fn sine_and_cosine_match_java_for_every_table_entry() -> Result {
    let bytes = oracle("trig", 12, 65536 * 2 + 9)?;
    let mut covered = [false; 65536];
    for record in bytes.as_chunks::<12>().0 {
        let angle = f32::from_bits(u32::from_be_bytes(record[0..4].try_into()?));
        let sine = u32::from_be_bytes(record[4..8].try_into()?);
        let cosine = u32::from_be_bytes(record[8..12].try_into()?);
        assert_eq!(mako_physics::sin(angle).to_bits(), sine, "sin({angle:?})");
        assert_eq!(mako_physics::cos(angle).to_bits(), cosine, "cos({angle:?})");
        covered[((angle * 10430.378f32) as i32 & 65535) as usize] = true;
    }
    assert!(covered.iter().all(|&entry| entry));
    Ok(())
}

#[test]
fn square_root_matches_java_across_float_exponents() -> Result {
    let bytes = oracle("sqrt", 8, 8192 + 9)?;
    for record in bytes.as_chunks::<8>().0 {
        let value = f32::from_bits(u32::from_be_bytes(record[0..4].try_into()?));
        let expected = u32::from_be_bytes(record[4..8].try_into()?);
        let actual = mako_physics::sqrt_float(value);
        let bits = if actual.is_nan() {
            0x7fc0_0000
        } else {
            actual.to_bits()
        };
        assert_eq!(bits, expected, "sqrt({value:?})");
    }
    Ok(())
}

#[test]
fn fast_atan2_matches_java_tables_bit_for_bit() -> Result {
    let bytes = oracle("atan2", 24, 81 + 8192)?;
    for record in bytes.as_chunks::<24>().0 {
        let y = f64::from_bits(u64::from_be_bytes(record[0..8].try_into()?));
        let x = f64::from_bits(u64::from_be_bytes(record[8..16].try_into()?));
        let expected = u64::from_be_bytes(record[16..24].try_into()?);
        assert_eq!(
            mako_physics::atan2(y, x).to_bits(),
            expected,
            "atan2({y:?}, {x:?})"
        );
    }
    Ok(())
}

#[test]
fn floor_matches_java_at_integer_boundaries_and_overflow() -> Result {
    let bytes = oracle("floor", 12, 8193 + 21)?;
    for record in bytes.as_chunks::<12>().0 {
        let value = f64::from_bits(u64::from_be_bytes(record[0..8].try_into()?));
        let expected = i32::from_be_bytes(record[8..12].try_into()?);
        assert_eq!(
            mako_physics::floor_double(value),
            expected,
            "floor({value:?})"
        );
    }
    Ok(())
}

#[test]
fn skylight_subtracted_matches_java_for_two_days() -> Result {
    let bytes = oracle("skylight", 12, 48000)?;
    for record in bytes.as_chunks::<12>().0 {
        let time = u64::from_be_bytes(record[0..8].try_into()?);
        let expected = i32::from_be_bytes(record[8..12].try_into()?);
        assert_eq!(
            i32::from(mako_physics::skylight_subtracted(time)),
            expected,
            "time {time}"
        );
    }
    Ok(())
}

#[test]
fn per_frame_mouse_turn_matches_java_for_summed_counts() -> Result {
    let bytes = oracle("mouse", 29, 7 * 2 * 11 * 11 * 4)?;
    for record in bytes.as_chunks::<29>().0 {
        let sensitivity = f32::from_bits(u32::from_be_bytes(record[0..4].try_into()?));
        let invert = record[4] != 0;
        let dx = i32::from_be_bytes(record[5..9].try_into()?);
        let dy = i32::from_be_bytes(record[9..13].try_into()?);
        let yaw = f32::from_bits(u32::from_be_bytes(record[13..17].try_into()?));
        let pitch = f32::from_bits(u32::from_be_bytes(record[17..21].try_into()?));
        let expected_yaw = u32::from_be_bytes(record[21..25].try_into()?);
        let expected_pitch = u32::from_be_bytes(record[25..29].try_into()?);

        let mut accumulated = [0.0f64; 2];
        for (axis, total) in accumulated.iter_mut().zip([dx, dy]) {
            let first = total / 2;
            *axis += f64::from(first);
            *axis += f64::from(total - first);
        }
        let mut camera = CinematicCamera::default();
        let mut player = Player::new(0.0, 64.0, 0.0, yaw, pitch);
        let [turn_yaw, turn_pitch] = camera.frame(accumulated, sensitivity, 0.0, invert);
        player.turn_scaled(turn_yaw, turn_pitch);
        assert_eq!(
            (player.yaw.to_bits(), player.pitch.to_bits()),
            (expected_yaw, expected_pitch),
            "sensitivity {sensitivity:?} invert {invert} counts ({dx}, {dy}) from ({yaw:?}, {pitch:?})"
        );
    }
    Ok(())
}
