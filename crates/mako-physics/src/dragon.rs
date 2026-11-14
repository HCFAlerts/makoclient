use mako_world::{DragonTrail, Entity};

use crate::aabb::Aabb;
use crate::combat::{Point, entity_box};
use crate::math::{cos, sin};

const PI: f32 = std::f32::consts::PI;
const PART_BORDER: f32 = 0.1;
const NECK_REACH: f32 = 5.5;
const WING_REACH: f32 = 4.5;
const BODY_SHIFT: f32 = 0.5;
const TAIL_ROOT: f32 = 1.5;
const TAIL_STEP: f32 = 2.0;
const TAIL_LIFT: f64 = 1.5;
const WING_LIFT: f64 = 2.0;
const PITCH_SAMPLES: (usize, usize) = (5, 10);
const TAIL_SAMPLE_START: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DragonPart {
    pub id: i32,
    pub origin: Point,
    pub bb: Aabb,
    pub border: f32,
}

fn wrap_degrees(angle: f64) -> f64 {
    let mut a = angle % 360.0;
    if a >= 180.0 {
        a -= 360.0;
    }
    if a < -180.0 {
        a += 360.0;
    }
    a
}

fn part(id: i32, at: Point, width: f32, height: f32) -> DragonPart {
    DragonPart {
        id,
        origin: at,
        bb: entity_box(at[0], at[1], at[2], width, height),
        border: PART_BORDER,
    }
}

pub fn dragon_parts(id: i32, dragon: &Entity, trail: &DragonTrail) -> [DragonPart; 7] {
    let [x, y, z] = dragon.smooth.pos;
    let yaw = dragon.smooth.yaw;
    let recent = trail.ticks_ago(PITCH_SAMPLES.0);
    let older = trail.ticks_ago(PITCH_SAMPLES.1);
    let now = trail.ticks_ago(0);
    let tilt = (recent[1] - older[1]) as f32 * 10.0 / 180.0 * PI;
    let tilt_cos = cos(tilt);
    let tilt_sin = -sin(tilt);
    let turn = yaw * PI / 180.0;
    let turn_sin = sin(turn);
    let turn_cos = cos(turn);

    let body = [
        x + f64::from(turn_sin * BODY_SHIFT),
        y,
        z - f64::from(turn_cos * BODY_SHIFT),
    ];
    let left_wing = [
        x + f64::from(turn_cos * WING_REACH),
        y + WING_LIFT,
        z + f64::from(turn_sin * WING_REACH),
    ];
    let right_wing = [
        x - f64::from(turn_cos * WING_REACH),
        y + WING_LIFT,
        z - f64::from(turn_sin * WING_REACH),
    ];
    let head = [
        x + f64::from(turn_sin * NECK_REACH * tilt_cos),
        y + (now[1] - recent[1]) + f64::from(tilt_sin * NECK_REACH),
        z - f64::from(turn_cos * NECK_REACH * tilt_cos),
    ];
    let tail = |segment: usize| {
        let sample = trail.ticks_ago(TAIL_SAMPLE_START + segment * 2);
        let bend = wrap_degrees(sample[0] - recent[0]) as f32;
        let angle = yaw * PI / 180.0 + bend * PI / 180.0 * 1.0;
        let (a_sin, a_cos) = (sin(angle), cos(angle));
        let reach = (segment + 1) as f32 * TAIL_STEP;
        [
            x - f64::from((turn_sin * TAIL_ROOT + a_sin * reach) * tilt_cos),
            y + (sample[1] - recent[1]) - f64::from((reach + TAIL_ROOT) * tilt_sin) + TAIL_LIFT,
            z + f64::from((turn_cos * TAIL_ROOT + a_cos * reach) * tilt_cos),
        ]
    };
    [
        part(id + 1, head, 3.0, 3.0),
        part(id + 2, body, 5.0, 3.0),
        part(id + 3, tail(0), 2.0, 2.0),
        part(id + 4, tail(1), 2.0, 2.0),
        part(id + 5, tail(2), 2.0, 2.0),
        part(id + 6, left_wing, 4.0, 2.0),
        part(id + 7, right_wing, 4.0, 3.0),
    ]
}

#[cfg(test)]
mod tests {
    use mako_world::{Entities, Entity, EntityKind, FixedPos, MOB_ENDER_DRAGON};

    use super::*;

    fn hovering_dragon() -> Entities {
        let mut entities = Entities::default();
        entities.spawn(
            40,
            Entity::new(
                EntityKind::Mob {
                    kind: MOB_ENDER_DRAGON,
                },
                FixedPos {
                    x: 0,
                    y: 70 * 32,
                    z: 0,
                },
                0,
                0,
            ),
        );
        entities.tick_smoothing();
        entities
    }

    #[test]
    fn a_level_dragon_facing_south_spreads_its_parts_around_the_body() {
        let entities = hovering_dragon();
        let dragon = entities.get(40).unwrap();
        let parts = dragon_parts(40, dragon, entities.dragon_trail(40).unwrap());
        let ids: Vec<i32> = parts.iter().map(|p| p.id).collect();
        assert_eq!(ids, [41, 42, 43, 44, 45, 46, 47]);
        let [head, body, tail1, tail2, tail3, left, right] = parts.map(|p| p.origin);
        assert_eq!(body, [0.0, 70.0, -0.5]);
        assert_eq!(head, [0.0, 70.0, -5.5]);
        assert_eq!(left, [4.5, 72.0, 0.0]);
        assert_eq!(right, [-4.5, 72.0, -0.0]);
        assert_eq!(tail1, [0.0, 71.5, 3.5]);
        assert_eq!(tail2, [0.0, 71.5, 5.5]);
        assert_eq!(tail3, [0.0, 71.5, 7.5]);
        assert_eq!(parts[1].bb, Aabb::new(-2.5, 70.0, -3.0, 2.5, 73.0, 2.0));
        assert_eq!(parts[6].bb.max_y - parts[6].bb.min_y, 3.0);
        assert!(parts.iter().all(|p| p.border == 0.1));
    }

    #[test]
    fn climbing_tilts_the_neck_and_tail() {
        let mut entities = hovering_dragon();
        for _ in 0..6 {
            entities.move_relative(40, [0, 32, 0], false);
            for _ in 0..3 {
                entities.tick_smoothing();
            }
        }
        let dragon = entities.get(40).unwrap();
        let parts = dragon_parts(40, dragon, entities.dragon_trail(40).unwrap());
        assert!(parts[0].origin[2] > -5.5);
        assert!(parts[4].origin[1] < dragon.smooth.pos[1] + 1.5);
    }
}
