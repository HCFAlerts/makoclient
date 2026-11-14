const SAFE_FALL_DISTANCE: f32 = 3.0;
const SLIME: u16 = 165;
const HAY_BALE: u16 = 170;
const HAY_MULTIPLIER: f32 = 0.2;

pub fn landing_multiplier(block: u16, sneaking: bool) -> f32 {
    match block {
        SLIME if !sneaking => 0.0,
        HAY_BALE => HAY_MULTIPLIER,
        _ => 1.0,
    }
}

pub fn fall_damage(distance: f32, jump_boost: i32, multiplier: f32) -> i32 {
    let value = (distance - SAFE_FALL_DISTANCE - jump_boost as f32) * multiplier;
    let whole = value as i32;
    if value > whole as f32 {
        whole + 1
    } else {
        whole
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_blocks_are_safe_and_each_extra_part_costs_a_heart_half() {
        assert_eq!(fall_damage(3.0, 0, 1.0), 0);
        assert_eq!(fall_damage(3.01, 0, 1.0), 1);
        assert_eq!(fall_damage(5.0, 0, 1.0), 2);
        assert_eq!(fall_damage(23.0, 0, 1.0), 20);
    }

    #[test]
    fn jump_boost_levels_forgive_that_many_blocks() {
        assert_eq!(fall_damage(5.0, 2, 1.0), 0);
        assert_eq!(fall_damage(5.5, 2, 1.0), 1);
    }

    #[test]
    fn hay_takes_a_fifth_and_slime_takes_nothing_unless_sneaking() {
        assert_eq!(landing_multiplier(HAY_BALE, false), 0.2);
        assert_eq!(fall_damage(13.0, 0, landing_multiplier(HAY_BALE, false)), 2);
        assert_eq!(fall_damage(40.0, 0, landing_multiplier(SLIME, false)), 0);
        assert_eq!(landing_multiplier(SLIME, true), 1.0);
        assert_eq!(landing_multiplier(1, false), 1.0);
    }

    #[test]
    fn negative_distance_never_hurts() {
        assert!(fall_damage(-5.0, 0, 1.0) <= 0);
        assert!(fall_damage(0.0, 0, 1.0) <= 0);
    }
}
