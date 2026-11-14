pub const FLAME_HEIGHT: i32 = 13;
pub const ARROW_WIDTH: i32 = 24;
pub const BREW_ARROW_HEIGHT: i32 = 28;
pub const BREW_TIME: i32 = 400;
pub const ANVIL_TOO_EXPENSIVE: i32 = 40;
const DEFAULT_BURN_TIME: i32 = 200;
const BUBBLE_FRAMES: [i32; 7] = [29, 24, 20, 16, 11, 6, 0];

pub fn furnace_flame(burn_left: i16, burn_total: i16) -> i32 {
    let total = match i32::from(burn_total) {
        0 => DEFAULT_BURN_TIME,
        other => other,
    };
    (i32::from(burn_left) * FLAME_HEIGHT / total).clamp(0, FLAME_HEIGHT)
}

pub fn furnace_arrow(cook: i16, cook_total: i16) -> i32 {
    if cook_total != 0 && cook != 0 {
        (i32::from(cook) * ARROW_WIDTH / i32::from(cook_total)).clamp(0, ARROW_WIDTH)
    } else {
        0
    }
}

pub fn brewing_arrow(brew_time: i16) -> i32 {
    let time = i32::from(brew_time);
    if time > 0 {
        (BREW_ARROW_HEIGHT as f32 * (1.0 - time as f32 / BREW_TIME as f32)) as i32
    } else {
        0
    }
}

pub fn brewing_bubbles(brew_time: i16) -> i32 {
    let time = i32::from(brew_time);
    if time > 0 {
        BUBBLE_FRAMES[(time / 2 % 7) as usize]
    } else {
        0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnvilCost {
    Hidden,
    Affordable(i32),
    Unaffordable(i32),
    TooExpensive,
}

pub fn anvil_cost(max_cost: i16, player_level: i32, creative: bool, has_output: bool) -> AnvilCost {
    let cost = i32::from(max_cost);
    if cost <= 0 {
        return AnvilCost::Hidden;
    }
    if cost >= ANVIL_TOO_EXPENSIVE && !creative {
        return AnvilCost::TooExpensive;
    }
    if !has_output {
        return AnvilCost::Hidden;
    }
    if creative || player_level >= cost {
        AnvilCost::Affordable(cost)
    } else {
        AnvilCost::Unaffordable(cost)
    }
}

pub fn enchant_row_state(
    row: usize,
    cost: i16,
    player_level: i32,
    creative: bool,
    lapis: i32,
) -> RowState {
    let cost = i32::from(cost);
    if cost == 0 {
        RowState::Empty
    } else if creative || (lapis > row as i32 && player_level >= cost) {
        RowState::Available
    } else {
        RowState::Disabled
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowState {
    Empty,
    Available,
    Disabled,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flame_scales_to_thirteen_and_defaults_the_total() {
        assert_eq!(furnace_flame(1600, 1600), 13);
        assert_eq!(furnace_flame(800, 1600), 6);
        assert_eq!(furnace_flame(0, 1600), 0);
        assert_eq!(furnace_flame(100, 0), 6);
    }

    #[test]
    fn arrow_scales_to_twenty_four() {
        assert_eq!(furnace_arrow(0, 200), 0);
        assert_eq!(furnace_arrow(100, 200), 12);
        assert_eq!(furnace_arrow(199, 200), 23);
        assert_eq!(furnace_arrow(10, 0), 0);
    }

    #[test]
    fn brewing_arrow_grows_as_time_runs_down() {
        assert_eq!(brewing_arrow(0), 0);
        assert_eq!(brewing_arrow(400), 0);
        assert_eq!(brewing_arrow(200), 14);
        assert_eq!(brewing_arrow(1), 27);
    }

    #[test]
    fn bubbles_cycle_every_seven_steps() {
        assert_eq!(brewing_bubbles(0), 0);
        assert_eq!(brewing_bubbles(2), 24);
        assert_eq!(brewing_bubbles(14), 29);
        assert_eq!(brewing_bubbles(12), 0);
    }

    #[test]
    fn anvil_cost_follows_the_level_rules() {
        assert_eq!(anvil_cost(0, 30, false, true), AnvilCost::Hidden);
        assert_eq!(anvil_cost(5, 30, false, false), AnvilCost::Hidden);
        assert_eq!(anvil_cost(5, 4, false, true), AnvilCost::Unaffordable(5));
        assert_eq!(anvil_cost(5, 5, false, true), AnvilCost::Affordable(5));
        assert_eq!(anvil_cost(40, 99, false, true), AnvilCost::TooExpensive);
        assert_eq!(anvil_cost(45, 0, true, true), AnvilCost::Affordable(45));
    }

    #[test]
    fn enchant_rows_need_lapis_and_levels() {
        assert_eq!(enchant_row_state(0, 0, 30, false, 3), RowState::Empty);
        assert_eq!(enchant_row_state(0, 10, 9, false, 3), RowState::Disabled);
        assert_eq!(enchant_row_state(0, 10, 10, false, 0), RowState::Disabled);
        assert_eq!(enchant_row_state(0, 10, 10, false, 1), RowState::Available);
        assert_eq!(enchant_row_state(2, 10, 10, false, 2), RowState::Disabled);
        assert_eq!(enchant_row_state(2, 10, 10, false, 3), RowState::Available);
        assert_eq!(enchant_row_state(1, 10, 0, true, 0), RowState::Available);
    }
}
