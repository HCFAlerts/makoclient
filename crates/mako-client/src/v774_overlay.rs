//! Block feedback in the 1.21.11 world: the destroy-stage crack on the block
//! being mined and the selection outline on the block under the crosshair.

use glam::Vec3;
use mako_render::crack::Crack;

const STAGES: u8 = 10;

/// The destroy-stage texture for a dig progress of 0 to 1: stage 0 to 9 in
/// steps of a tenth. `None` for a progress that is not a number.
pub fn crack_stage(progress: f32) -> Option<u8> {
    if progress.is_nan() {
        return None;
    }
    Some(((progress.clamp(0.0, 1.0) * f32::from(STAGES)) as u8).min(STAGES - 1))
}

/// The full-cube box of a block. Non-full blocks use it too until their
/// outline shapes are read from the models.
pub fn block_bounds(block: [i32; 3]) -> (Vec3, Vec3) {
    let min = Vec3::new(block[0] as f32, block[1] as f32, block[2] as f32);
    (min, min + Vec3::ONE)
}

pub fn outline(target: Option<[i32; 3]>) -> Option<(Vec3, Vec3)> {
    target.map(block_bounds)
}

pub fn crack(dig: Option<([i32; 3], f32)>) -> Option<Crack> {
    let (block, progress) = dig?;
    let stage = crack_stage(progress)?;
    let (min, max) = block_bounds(block);
    Some(Crack {
        block,
        min,
        max,
        stage,
        model: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_is_the_tenth_of_progress_capped_at_nine() {
        assert_eq!(crack_stage(0.0), Some(0));
        assert_eq!(crack_stage(0.099), Some(0));
        assert_eq!(crack_stage(0.1), Some(1));
        assert_eq!(crack_stage(0.55), Some(5));
        assert_eq!(crack_stage(0.999), Some(9));
        assert_eq!(crack_stage(1.0), Some(9));
        assert_eq!(crack_stage(7.0), Some(9));
        assert_eq!(crack_stage(-1.0), Some(0));
        assert_eq!(crack_stage(f32::NAN), None);
    }

    #[test]
    fn bounds_are_the_unit_cube_at_the_block_corner() {
        let (min, max) = block_bounds([-3, 64, 7]);
        assert_eq!(min, Vec3::new(-3.0, 64.0, 7.0));
        assert_eq!(max, Vec3::new(-2.0, 65.0, 8.0));
        assert_eq!(outline(None), None);
        assert_eq!(outline(Some([1, 2, 3])), Some(block_bounds([1, 2, 3])));
    }

    #[test]
    fn crack_covers_the_dug_block_at_its_stage() {
        assert_eq!(crack(None), None);
        let crack = crack(Some(([4, 70, -2], 0.42))).expect("a crack");
        assert_eq!(crack.block, [4, 70, -2]);
        assert_eq!(crack.stage, 4);
        assert_eq!(crack.min, Vec3::new(4.0, 70.0, -2.0));
        assert_eq!(crack.max, Vec3::new(5.0, 71.0, -1.0));
        assert_eq!(crack.model, None);
    }
}
