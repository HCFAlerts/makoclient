use std::f64::consts::PI;
use std::sync::LazyLock;

static SIN_TABLE: LazyLock<Box<[f32; 65536]>> = LazyLock::new(|| {
    let mut table = Box::new([0.0f32; 65536]);
    for (i, slot) in table.iter_mut().enumerate() {
        *slot = (i as f64 * PI * 2.0 / 65536.0).sin() as f32;
    }
    table
});

pub fn sin(value: f32) -> f32 {
    SIN_TABLE[((value * 10430.378f32) as i32 & 65535) as usize]
}

pub fn cos(value: f32) -> f32 {
    SIN_TABLE[((value * 10430.378f32 + 16384.0f32) as i32 & 65535) as usize]
}

pub fn skylight_subtracted(world_time: u64) -> u8 {
    let ticks = (world_time % 24_000) as f32;
    let mut fraction = (ticks + 1.0) / 24_000.0 - 0.25;
    if fraction < 0.0 {
        fraction += 1.0;
    }
    if fraction > 1.0 {
        fraction -= 1.0;
    }
    let curved = 1.0 - ((f64::from(fraction) * PI).cos() + 1.0) / 2.0;
    let angle = fraction + (curved as f32 - fraction) / 3.0;
    let dark = (1.0 - (cos(angle * std::f32::consts::PI * 2.0) * 2.0 + 0.5)).clamp(0.0, 1.0);
    let day = 1.0 - dark;
    ((1.0 - day) * 11.0) as u8
}

pub fn sqrt_float(value: f32) -> f32 {
    f64::from(value).sqrt() as f32
}

pub fn floor_double(value: f64) -> i32 {
    let i = value as i32;
    if value < f64::from(i) {
        i.wrapping_sub(1)
    } else {
        i
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_has_exact_quadrant_values() {
        assert_eq!(sin(0.0), 0.0);
        assert_eq!(cos(0.0), 1.0);
        assert_eq!(SIN_TABLE[16384], 1.0);
        assert_eq!(SIN_TABLE[49152], -1.0);
        assert_eq!(cos(std::f32::consts::PI).signum(), -1.0);
    }

    #[test]
    fn table_index_follows_the_10430_scale() {
        let v = 1.0f32;
        let index = (v * 10430.378f32) as i32 & 65535;
        assert_eq!(index, 10430);
        assert_eq!(sin(v), SIN_TABLE[10430]);
        assert!((sin(v) - v.sin()).abs() < 1e-3);
    }

    #[test]
    fn negative_inputs_wrap() {
        assert_eq!(sin(-1.0), SIN_TABLE[(-10430i32 & 65535) as usize]);
        assert!(sin(-1.0) < 0.0);
    }

    #[test]
    fn sqrt_goes_through_double() {
        assert_eq!(sqrt_float(4.0), 2.0);
        assert_eq!(sqrt_float(2.0), std::f32::consts::SQRT_2);
    }

    #[test]
    fn floor_matches_java_semantics() {
        assert_eq!(floor_double(-0.5), -1);
        assert_eq!(floor_double(-1.0), -1);
        assert_eq!(floor_double(1.999), 1);
        assert_eq!(floor_double(0.0), 0);
    }
}
