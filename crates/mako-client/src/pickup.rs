use mako_world::Worn;

use crate::survival::Pickup;

const LIFE_TICKS: f32 = 3.0;
const TICKS_PER_SECOND: f32 = 20.0;
const MAX_FLIGHTS: usize = 64;
const TARGET_LIFT: f64 = 0.5;

#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub at: [f64; 3],
    pub item: Option<(Worn, u8)>,
    pub orb: Option<i16>,
    pub age: f32,
}

#[derive(Debug, Default)]
pub struct Flights {
    list: Vec<(Pickup, f32)>,
}

pub fn flight_position(from: [f64; 3], to: [f64; 3], age: f32) -> [f64; 3] {
    let t = f64::from((age / LIFE_TICKS).clamp(0.0, 1.0));
    let t = t * t;
    [0, 1, 2].map(|axis| from[axis] + (to[axis] - from[axis]) * t)
}

impl Flights {
    pub fn add(&mut self, pickups: Vec<Pickup>) {
        for pickup in pickups {
            if self.list.len() < MAX_FLIGHTS {
                self.list.push((pickup, 0.0));
            }
        }
    }

    pub fn advance(&mut self, dt: f32) {
        let ticks = dt.max(0.0) * TICKS_PER_SECOND;
        for (_, age) in &mut self.list {
            *age += ticks;
        }
        self.list.retain(|(_, age)| *age < LIFE_TICKS);
    }

    pub fn clear(&mut self) {
        self.list.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn frames(&self, player: [f64; 3]) -> Vec<Frame> {
        let target = [player[0], player[1] + TARGET_LIFT, player[2]];
        self.list
            .iter()
            .map(|(pickup, age)| match pickup {
                Pickup::Item { at, worn, count } => Frame {
                    at: flight_position(*at, target, *age),
                    item: Some((*worn, *count)),
                    orb: None,
                    age: *age,
                },
                Pickup::Orb { at, value } => Frame {
                    at: flight_position(*at, target, *age),
                    item: None,
                    orb: Some(*value),
                    age: *age,
                },
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(at: [f64; 3]) -> Pickup {
        Pickup::Item {
            at,
            worn: Worn::plain(4),
            count: 3,
        }
    }

    #[test]
    fn the_item_slides_to_the_player_with_a_squared_ease() {
        let from = [0.0, 64.0, 0.0];
        let to = [3.0, 65.0, 0.0];
        assert_eq!(flight_position(from, to, 0.0), from);
        assert_eq!(flight_position(from, to, 3.0), to);
        let mid = flight_position(from, to, 1.5);
        assert!((mid[0] - 0.75).abs() < 1e-9);
        assert!((mid[1] - 64.25).abs() < 1e-9);
    }

    #[test]
    fn a_flight_lasts_three_ticks() {
        let mut flights = Flights::default();
        flights.add(vec![item([1.0, 64.0, 1.0])]);
        assert_eq!(flights.frames([0.0, 64.0, 0.0]).len(), 1);
        flights.advance(0.1);
        assert!(!flights.is_empty());
        flights.advance(0.06);
        assert!(flights.is_empty());
    }

    #[test]
    fn orbs_and_items_make_their_own_frames_aimed_half_a_block_above_the_feet() {
        let mut flights = Flights::default();
        flights.add(vec![
            item([1.0, 64.0, 1.0]),
            Pickup::Orb {
                at: [2.0, 64.0, 2.0],
                value: 7,
            },
        ]);
        flights.advance(0.1);
        let frames = flights.frames([0.0, 64.0, 0.0]);
        assert_eq!(frames[0].item.map(|(_, count)| count), Some(3));
        assert_eq!(frames[1].orb, Some(7));
        assert!(frames[1].at[1] > 64.0 && frames[1].at[0] < 2.0);
    }

    #[test]
    fn the_list_is_capped() {
        let mut flights = Flights::default();
        flights.add(vec![item([0.0; 3]); 200]);
        assert_eq!(flights.frames([0.0; 3]).len(), MAX_FLIGHTS);
    }
}
