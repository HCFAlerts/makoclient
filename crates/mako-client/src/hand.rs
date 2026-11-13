use mako_physics::UseTicks;
use mako_render::first_person::{HandPose, HandUse};
use mako_world::Worn;
use mako_world::item_data::{ITEM_BOW, is_sword, max_damage};

const TICK: f32 = 0.05;
const EQUIP_STEP: f32 = 0.4;
const EQUIP_SWAP: f32 = 0.1;
const CONTINUOUS_USE_LIMIT: i32 = 1000;
const BOW_PULL_SMALL: f32 = 13.0;
const BOW_PULL_LARGE: f32 = 18.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Carried {
    pub slot: u8,
    pub worn: Worn,
}

fn same_item(a: &Option<Carried>, b: &Option<Carried>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => {
            a.slot == b.slot
                && a.worn.item == b.worn.item
                && (max_damage(a.worn.item) > 0 || a.worn.damage == b.worn.damage)
        }
        _ => false,
    }
}

#[derive(Debug, Clone, Default)]
pub struct HandState {
    shown: Option<Carried>,
    previous: f32,
    current: f32,
    pending: f32,
}

impl HandState {
    pub fn advance(&mut self, dt: f32, carried: Option<Carried>) {
        self.pending += dt.clamp(0.0, 1.0);
        while self.pending >= TICK {
            self.pending -= TICK;
            self.previous = self.current;
            let target = if same_item(&self.shown, &carried) {
                1.0
            } else {
                0.0
            };
            self.current += (target - self.current).clamp(-EQUIP_STEP, EQUIP_STEP);
            if self.current < EQUIP_SWAP {
                self.shown = carried;
            }
        }
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn partial(&self) -> f32 {
        self.pending / TICK
    }

    pub fn lowered(&self) -> f32 {
        1.0 - (self.previous + (self.current - self.previous) * self.partial())
    }

    pub fn shown(&self) -> Option<&Worn> {
        self.shown.as_ref().map(|c| &c.worn)
    }
}

pub fn bow_model(drawn: f32) -> &'static str {
    if drawn >= BOW_PULL_LARGE {
        "bow_pulling_2"
    } else if drawn > BOW_PULL_SMALL {
        "bow_pulling_1"
    } else if drawn > 0.0 {
        "bow_pulling_0"
    } else {
        "bow"
    }
}

pub fn hand_use(worn: Option<&Worn>, ticks: Option<UseTicks>, partial: f32) -> HandUse {
    let (Some(worn), Some(ticks)) = (worn, ticks) else {
        return HandUse::None;
    };
    if is_sword(worn.item) {
        HandUse::Block
    } else if worn.item == ITEM_BOW {
        HandUse::Bow {
            drawn: (ticks.max - ticks.remaining) as f32 + partial,
        }
    } else if ticks.max < CONTINUOUS_USE_LIMIT {
        HandUse::Eat {
            remaining: ticks.remaining as f32 - partial + 1.0,
            total: ticks.max as f32,
        }
    } else {
        HandUse::None
    }
}

pub fn pose(
    state: &HandState,
    swing: f32,
    walked: f32,
    bob: f32,
    ticks: Option<UseTicks>,
) -> HandPose {
    HandPose {
        lowered: state.lowered(),
        swing,
        walked,
        bob,
        using: hand_use(state.shown(), ticks, state.partial()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn carried(slot: u8, item: u16) -> Option<Carried> {
        Some(Carried {
            slot,
            worn: Worn::plain(item),
        })
    }

    fn run(state: &mut HandState, ticks: u32, carried: Option<Carried>) {
        for _ in 0..ticks {
            state.advance(TICK, carried);
        }
    }

    #[test]
    fn a_new_hand_raises_the_item_in_three_ticks() {
        let mut state = HandState::default();
        state.advance(TICK, carried(0, 276));
        assert_eq!(state.shown().map(|w| w.item), Some(276));
        run(&mut state, 3, carried(0, 276));
        assert!((state.current - 1.0).abs() < 1e-5, "{}", state.current);
        run(&mut state, 1, carried(0, 276));
        assert!(state.lowered().abs() < 1e-5, "{}", state.lowered());
    }

    #[test]
    fn changing_the_item_lowers_it_before_the_new_one_shows() {
        let mut state = HandState::default();
        run(&mut state, 10, carried(0, 276));
        assert!(state.lowered().abs() < 1e-5);
        state.advance(TICK, carried(1, 261));
        assert_eq!(state.shown().map(|w| w.item), Some(276));
        assert!((state.current - 0.6).abs() < 1e-5);
        state.advance(TICK, carried(1, 261));
        assert!((state.current - 0.2).abs() < 1e-5);
        assert_eq!(state.shown().map(|w| w.item), Some(276));
        state.advance(TICK, carried(1, 261));
        assert_eq!(state.shown().map(|w| w.item), Some(261));
        run(&mut state, 5, carried(1, 261));
        assert!(state.lowered().abs() < 1e-5);
    }

    #[test]
    fn the_equip_animation_interpolates_between_ticks() {
        let mut state = HandState::default();
        run(&mut state, 1, carried(0, 276));
        run(&mut state, 1, carried(0, 276));
        state.advance(TICK / 2.0, carried(0, 276));
        let lowered = state.lowered();
        assert!(lowered > 0.0 && lowered < 1.0, "{lowered}");
        assert!((state.partial() - 0.5).abs() < 1e-4);
    }

    #[test]
    fn an_empty_hand_stays_raised_and_damage_alone_does_not_re_equip() {
        let mut state = HandState::default();
        run(&mut state, 5, None);
        assert!(state.lowered().abs() < 1e-5);
        assert!(state.shown().is_none());
        let mut worn = carried(0, 276);
        run(&mut state, 6, worn);
        worn.as_mut().unwrap().worn.damage = 40;
        state.advance(TICK, worn);
        assert!((state.current - 1.0).abs() < 1e-5);
        let mut block = carried(0, 35);
        run(&mut state, 6, block);
        block.as_mut().unwrap().worn.damage = 3;
        state.advance(TICK, block);
        assert!(state.current < 1.0);
    }

    #[test]
    fn use_poses_follow_the_item_kind() {
        let sword = Worn::plain(276);
        let bow = Worn::plain(ITEM_BOW);
        let apple = Worn::plain(260);
        let long = Some(UseTicks {
            remaining: 71_990,
            max: 72_000,
        });
        let short = Some(UseTicks {
            remaining: 20,
            max: 32,
        });
        assert_eq!(hand_use(Some(&sword), long, 0.0), HandUse::Block);
        assert_eq!(
            hand_use(Some(&bow), long, 0.5),
            HandUse::Bow { drawn: 10.5 }
        );
        assert_eq!(
            hand_use(Some(&apple), short, 0.25),
            HandUse::Eat {
                remaining: 20.75,
                total: 32.0
            }
        );
        assert_eq!(hand_use(Some(&apple), long, 0.0), HandUse::None);
        assert_eq!(hand_use(Some(&sword), None, 0.0), HandUse::None);
        assert_eq!(hand_use(None, short, 0.0), HandUse::None);
    }

    #[test]
    fn the_bow_sprite_follows_the_draw_time() {
        assert_eq!(bow_model(0.0), "bow");
        assert_eq!(bow_model(3.0), "bow_pulling_0");
        assert_eq!(bow_model(14.0), "bow_pulling_1");
        assert_eq!(bow_model(18.0), "bow_pulling_2");
    }
}
