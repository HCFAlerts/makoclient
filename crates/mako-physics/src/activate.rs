use mako_world::{BlockState, ItemStack};

use crate::math::floor_double;

const REDSTONE_ORE: u16 = 73;
const LIT_REDSTONE_ORE: u16 = 74;
const TNT: u16 = 46;
const CAKE: u16 = 92;
const CAKE_LAST_BITE: u8 = 6;
const JUKEBOX: u16 = 84;
const COMMAND_BLOCK: u16 = 137;
const FLINT_AND_STEEL: u16 = 259;
const FIRE_CHARGE: u16 = 385;
const FOOD_FULL: i32 = 20;

const ACTIVATES: &[u16] = &[
    23, 25, 26, 54, 58, 61, 62, 63, 64, 68, 69, 71, 77, 85, 92, 93, 94, 96, 107, 113, 116, 117,
    118, 122, 130, 138, 143, 145, 146, 149, 150, 151, 154, 158, 167, 178, 183, 184, 185, 186, 187,
    188, 189, 190, 191, 192, 193, 194, 195, 196, 197,
];

const WOODEN_DOORS: &[u16] = &[64, 193, 194, 195, 196, 197];
const FENCE_GATES: &[u16] = &[107, 183, 184, 185, 186, 187];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Activation {
    pub swing: bool,
    pub change: Option<BlockState>,
    pub ignited: bool,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Activator<'a> {
    pub yaw: f32,
    pub held: Option<&'a ItemStack>,
    pub creative: bool,
    pub food: i32,
}

const NOTHING: Activation = Activation {
    swing: false,
    change: None,
    ignited: false,
};

pub(crate) fn horizontal_facing(yaw: f32) -> u8 {
    (floor_double(f64::from(yaw) * 4.0 / 360.0 + 0.5) & 3) as u8
}

fn used(change: Option<BlockState>) -> Activation {
    Activation {
        swing: true,
        change,
        ignited: false,
    }
}

pub(crate) fn activate(state: BlockState, by: &Activator) -> Activation {
    let (id, meta) = (state.id(), state.meta());
    let yaw = by.yaw;
    match id {
        REDSTONE_ORE => {
            return Activation {
                change: Some(BlockState::new(LIT_REDSTONE_ORE, meta)),
                ..NOTHING
            };
        }
        TNT => {
            let lights = by
                .held
                .is_some_and(|stack| matches!(stack.item, FLINT_AND_STEEL | FIRE_CHARGE));
            if !lights {
                return NOTHING;
            }
            return Activation {
                ignited: true,
                ..used(Some(BlockState::AIR))
            };
        }
        JUKEBOX if meta & 1 != 0 => return used(Some(BlockState::new(id, meta & !1))),
        COMMAND_BLOCK if by.creative => return used(None),
        CAKE if !by.creative && by.food < FOOD_FULL => {
            let bitten = if meta < CAKE_LAST_BITE {
                BlockState::new(id, meta + 1)
            } else {
                BlockState::AIR
            };
            return used(Some(bitten));
        }
        _ => {}
    }
    if !ACTIVATES.contains(&id) {
        return NOTHING;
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
    used(change)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn by(yaw: f32) -> Activator<'static> {
        Activator {
            yaw,
            held: None,
            creative: false,
            food: 20,
        }
    }

    #[test]
    fn beds_brewing_stands_and_daylight_sensors_swing() {
        for id in [26, 117, 151, 178] {
            assert_eq!(activate(BlockState::new(id, 0), &by(0.0)), used(None));
        }
        assert_eq!(activate(BlockState::new(137, 0), &by(0.0)), NOTHING);
        let creative = Activator {
            creative: true,
            ..by(0.0)
        };
        assert_eq!(activate(BlockState::new(137, 0), &creative), used(None));
    }

    #[test]
    fn jukebox_ejects_only_with_a_record() {
        assert_eq!(activate(BlockState::new(84, 0), &by(0.0)), NOTHING);
        assert_eq!(
            activate(BlockState::new(84, 1), &by(0.0)),
            used(Some(BlockState::new(84, 0)))
        );
    }

    #[test]
    fn cake_is_bitten_only_when_hungry_in_survival() {
        let hungry = Activator {
            food: 19,
            ..by(0.0)
        };
        assert_eq!(
            activate(BlockState::new(92, 0), &hungry),
            used(Some(BlockState::new(92, 1)))
        );
        assert_eq!(
            activate(BlockState::new(92, 6), &hungry),
            used(Some(BlockState::AIR))
        );
        assert_eq!(activate(BlockState::new(92, 2), &by(0.0)), used(None));
        let creative = Activator {
            creative: true,
            ..hungry
        };
        assert_eq!(activate(BlockState::new(92, 2), &creative), used(None));
    }

    #[test]
    fn tnt_is_lit_by_flint_and_steel_and_fire_charges() {
        assert_eq!(activate(BlockState::new(46, 0), &by(0.0)), NOTHING);
        for item in [259, 385] {
            let stack = ItemStack::new(item, 1, 0);
            let lit = activate(
                BlockState::new(46, 0),
                &Activator {
                    held: Some(&stack),
                    ..by(0.0)
                },
            );
            assert_eq!(
                lit,
                Activation {
                    swing: true,
                    change: Some(BlockState::AIR),
                    ignited: true,
                }
            );
        }
        let stone = ItemStack::new(1, 1, 0);
        let held = Activator {
            held: Some(&stone),
            ..by(0.0)
        };
        assert_eq!(activate(BlockState::new(46, 0), &held), NOTHING);
    }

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
        let a = activate(BlockState::new(64, 0), &by(0.0));
        assert_eq!((a.swing, a.change), (true, Some(BlockState::new(64, 4))));
        assert_eq!(activate(BlockState::new(64, 8), &by(0.0)).change, None);
        assert_eq!(activate(BlockState::new(71, 0), &by(0.0)).change, None);
        assert_eq!(
            activate(BlockState::new(77, 5), &by(0.0)).change,
            Some(BlockState::new(77, 13))
        );
        assert_eq!(activate(BlockState::new(77, 13), &by(0.0)).change, None);
        assert_eq!(
            activate(BlockState::new(93, 12), &by(0.0)).change,
            Some(BlockState::new(93, 0))
        );
        assert_eq!(
            activate(BlockState::new(149, 4), &by(0.0)).change,
            Some(BlockState::new(149, 0))
        );
        let ore = activate(BlockState::new(73, 0), &by(0.0));
        assert_eq!(
            (ore.swing, ore.change),
            (false, Some(BlockState::new(74, 0)))
        );
        assert!(!activate(BlockState::new(1, 0), &by(0.0)).swing);
        assert!(activate(BlockState::new(54, 2), &by(0.0)).swing);
    }

    #[test]
    fn gates_open_away_and_close() {
        assert_eq!(
            activate(BlockState::new(107, 0), &by(180.0)).change,
            Some(BlockState::new(107, 6))
        );
        assert_eq!(
            activate(BlockState::new(107, 0), &by(0.0)).change,
            Some(BlockState::new(107, 4))
        );
        assert_eq!(
            activate(BlockState::new(107, 1), &by(0.0)).change,
            Some(BlockState::new(107, 5))
        );
        assert_eq!(
            activate(BlockState::new(107, 6), &by(0.0)).change,
            Some(BlockState::new(107, 2))
        );
    }
}
