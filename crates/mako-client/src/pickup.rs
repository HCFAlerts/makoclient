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

#[derive(Debug)]
struct Flight {
    pickup: Pickup,
    age: f32,
    collector: Option<i32>,
}

#[derive(Debug, Default)]
pub struct Flights {
    list: Vec<Flight>,
}

pub fn flight_position(from: [f64; 3], to: [f64; 3], age: f32) -> [f64; 3] {
    let t = f64::from((age / LIFE_TICKS).clamp(0.0, 1.0));
    let t = t * t;
    [0, 1, 2].map(|axis| from[axis] + (to[axis] - from[axis]) * t)
}

impl Flights {
    pub fn add(&mut self, pickups: Vec<Pickup>) {
        for pickup in pickups {
            self.push(pickup, None);
        }
    }

    pub fn add_for(&mut self, collector: i32, pickup: Pickup) {
        self.push(pickup, Some(collector));
    }

    fn push(&mut self, pickup: Pickup, collector: Option<i32>) {
        if self.list.len() < MAX_FLIGHTS {
            self.list.push(Flight {
                pickup,
                age: 0.0,
                collector,
            });
        }
    }

    pub fn advance(&mut self, dt: f32) {
        let ticks = dt.max(0.0) * TICKS_PER_SECOND;
        for flight in &mut self.list {
            flight.age += ticks;
        }
        self.list.retain(|flight| flight.age < LIFE_TICKS);
    }

    pub fn clear(&mut self) {
        self.list.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn frames(
        &self,
        player: [f64; 3],
        position_of: impl Fn(i32) -> Option<[f64; 3]>,
    ) -> Vec<Frame> {
        self.list
            .iter()
            .filter_map(|flight| {
                let feet = match flight.collector {
                    None => player,
                    Some(id) => position_of(id)?,
                };
                let target = [feet[0], feet[1] + TARGET_LIFT, feet[2]];
                let age = flight.age;
                Some(match &flight.pickup {
                    Pickup::Item { at, worn, count } => Frame {
                        at: flight_position(*at, target, age),
                        item: Some((worn.clone(), *count)),
                        orb: None,
                        age,
                    },
                    Pickup::Orb { at, value } => Frame {
                        at: flight_position(*at, target, age),
                        item: None,
                        orb: Some(*value),
                        age,
                    },
                })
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
        assert_eq!(flights.frames([0.0, 64.0, 0.0], |_| None).len(), 1);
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
        let frames = flights.frames([0.0, 64.0, 0.0], |_| None);
        assert_eq!(frames[0].item.as_ref().map(|(_, count)| *count), Some(3));
        assert_eq!(frames[1].orb, Some(7));
        assert!(frames[1].at[1] > 64.0 && frames[1].at[0] < 2.0);
    }

    #[test]
    fn a_server_pickup_flies_to_the_collector_and_waits_for_a_missing_one() {
        let mut flights = Flights::default();
        flights.add_for(7, item([4.0, 64.0, 0.0]));
        flights.advance(0.1);
        let frames = flights.frames([100.0, 64.0, 100.0], |id| {
            (id == 7).then_some([0.0, 64.0, 0.0])
        });
        assert_eq!(frames.len(), 1);
        assert!(frames[0].at[0] < 4.0 && frames[0].at[0] >= 0.0);
        assert!(flights.frames([0.0; 3], |_| None).is_empty());
    }

    #[test]
    fn the_list_is_capped() {
        let mut flights = Flights::default();
        flights.add(vec![item([0.0; 3]); 200]);
        assert_eq!(flights.frames([0.0; 3], |_| None).len(), MAX_FLIGHTS);
    }
}
