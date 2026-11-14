use mako_world::BlockState;

use crate::math::floor_double;

const REDSTONE_ORE: u16 = 73;
const LIT_REDSTONE_ORE: u16 = 74;

const ACTIVATES: &[u16] = &[
    23, 25, 54, 58, 61, 62, 64, 69, 71, 77, 85, 92, 93, 94, 96, 107, 113, 116, 118, 122, 130, 138,
    143, 145, 146, 149, 150, 154, 158, 167, 183, 184, 185, 186, 187, 188, 189, 190, 191, 192, 193,
    194, 195, 196, 197,
];

const WOODEN_DOORS: &[u16] = &[64, 193, 194, 195, 196, 197];
const FENCE_GATES: &[u16] = &[107, 183, 184, 185, 186, 187];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Activation {
    pub swing: bool,
    pub change: Option<BlockState>,
}

pub(crate) fn horizontal_facing(yaw: f32) -> u8 {
    (floor_double(f64::from(yaw) * 4.0 / 360.0 + 0.5) & 3) as u8
}

pub(crate) fn activate(state: BlockState, yaw: f32) -> Activation {
    let (id, meta) = (state.id(), state.meta());
    if id == REDSTONE_ORE {
        return Activation {
            swing: false,
            change: Some(BlockState::new(LIT_REDSTONE_ORE, meta)),
        };
    }
    if !ACTIVATES.contains(&id) {
        return Activation {
            swing: false,
            change: None,
        };
    }
    let change = if (WOODEN_DOORS.contains(&id) && meta & 8 == 0) || id == 96 {
        Some(BlockState::new(id, meta ^ 4))
    } else if FENCE_GATES.contains(&id) {
        if meta & 4 != 0 {
            Some(BlockState::new(id, meta & !4))
        } else {
            let facing = horizontal_facing(yaw);
            let gate = meta & 3;
            let turned = if gate == (facing + 2) % 4 {
                facing
            } else {
                gate
            };
            Some(BlockState::new(id, turned | 4))
        }
    } else if id == 77 || id == 143 {
        (meta & 8 == 0).then(|| BlockState::new(id, meta | 8))
    } else if id == 93 || id == 94 {
        Some(BlockState::new(id, (meta + 4) & 15))
    } else if id == 149 || id == 150 {
        Some(BlockState::new(id, meta ^ 4))
    } else {
        None
    };
    Activation {
        swing: true,
        change,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn facing_from_yaw() {
        assert_eq!(horizontal_facing(0.0), 0);
        assert_eq!(horizontal_facing(90.0), 1);
        assert_eq!(horizontal_facing(180.0), 2);
        assert_eq!(horizontal_facing(-90.0), 3);
        assert_eq!(horizontal_facing(44.0), 0);
        assert_eq!(horizontal_facing(46.0), 1);
    }

    #[test]
    fn measured_client_changes() {
        let a = activate(BlockState::new(64, 0), 0.0);
        assert_eq!((a.swing, a.change), (true, Some(BlockState::new(64, 4))));
        assert_eq!(activate(BlockState::new(64, 8), 0.0).change, None);
        assert_eq!(activate(BlockState::new(71, 0), 0.0).change, None);
        assert_eq!(
            activate(BlockState::new(77, 5), 0.0).change,
            Some(BlockState::new(77, 13))
        );
        assert_eq!(activate(BlockState::new(77, 13), 0.0).change, None);
        assert_eq!(
            activate(BlockState::new(93, 12), 0.0).change,
            Some(BlockState::new(93, 0))
        );
        assert_eq!(
            activate(BlockState::new(149, 4), 0.0).change,
            Some(BlockState::new(149, 0))
        );
        let ore = activate(BlockState::new(73, 0), 0.0);
        assert_eq!(
            (ore.swing, ore.change),
            (false, Some(BlockState::new(74, 0)))
        );
        assert!(!activate(BlockState::new(1, 0), 0.0).swing);
        assert!(activate(BlockState::new(54, 2), 0.0).swing);
    }

    #[test]
    fn gates_open_away_and_close() {
        assert_eq!(
            activate(BlockState::new(107, 0), 180.0).change,
            Some(BlockState::new(107, 6))
        );
        assert_eq!(
            activate(BlockState::new(107, 0), 0.0).change,
            Some(BlockState::new(107, 4))
        );
        assert_eq!(
            activate(BlockState::new(107, 1), 0.0).change,
            Some(BlockState::new(107, 5))
        );
        assert_eq!(
            activate(BlockState::new(107, 6), 0.0).change,
            Some(BlockState::new(107, 2))
        );
    }
}
