use crate::player::{MovePacket, Player, TickOutput};
use crate::rules::Ruleset;

const PASSENGER_OFFSET: f64 = -0.35;
const SNEAK_INPUT_SCALE: f32 = 0.3;
const JUMP_COOLDOWN: i32 = -10;
const JUMP_RAMP_TICKS: i32 = 10;
const JUMP_RAMP_STEP: f32 = 0.1;
const JUMP_PEAK: f32 = 0.8;
const JUMP_FADE: f32 = 2.0;
const JUMP_BOOST_SCALE: f32 = 100.0;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct HorseJump {
    counter: i32,
    power: f32,
}

impl HorseJump {
    pub fn power(&self) -> f32 {
        self.power
    }

    pub(crate) fn dismount(&mut self) {
        self.power = 0.0;
    }

    fn tick(&mut self, was_jumping: bool, jumping: bool) -> Option<i32> {
        if self.counter < 0 {
            self.counter += 1;
            if self.counter == 0 {
                self.power = 0.0;
            }
        }
        if was_jumping && !jumping {
            self.counter = JUMP_COOLDOWN;
            return Some((self.power * JUMP_BOOST_SCALE) as i32);
        }
        if !was_jumping && jumping {
            self.counter = 0;
            self.power = 0.0;
        } else if was_jumping {
            self.counter += 1;
            self.power = if self.counter < JUMP_RAMP_TICKS {
                self.counter as f32 * JUMP_RAMP_STEP
            } else {
                JUMP_PEAK + JUMP_FADE / (self.counter - 9) as f32 * JUMP_RAMP_STEP
            };
        }
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Steer {
    pub sideways: f32,
    pub forward: f32,
    pub jump: bool,
    pub sneak: bool,
}

pub fn mounted_offset(object_kind: Option<u8>, mob_kind: Option<u8>) -> f64 {
    match (object_kind, mob_kind) {
        (Some(1), _) => -0.30000001192092896,
        (Some(10), _) => 0.0,
        (_, Some(100)) => 0.95,
        _ => 0.0,
    }
}

impl<R: Ruleset> Player<R> {
    pub fn ride(
        &mut self,
        input: &crate::Input,
        anchor: [f64; 3],
        offset: f64,
        horse: bool,
    ) -> TickOutput {
        let was_jumping = self.jump_input;
        self.jump_input = input.jump;
        let horse_jump = if horse {
            self.horse_jump.tick(was_jumping, input.jump)
        } else {
            self.horse_jump.dismount();
            None
        };
        self.head_yaw = self.yaw;
        self.prev_x = self.x;
        self.prev_y = self.y;
        self.prev_z = self.z;
        self.motion_x = 0.0;
        self.motion_y = 0.0;
        self.motion_z = 0.0;
        self.set_position(anchor[0], anchor[1] + offset + PASSENGER_OFFSET, anchor[2]);
        let mut sideways = 0.0f32;
        let mut forward = 0.0f32;
        if input.forward {
            forward += 1.0;
        }
        if input.back {
            forward -= 1.0;
        }
        if input.left {
            sideways += 1.0;
        }
        if input.right {
            sideways -= 1.0;
        }
        if input.sneak {
            sideways *= SNEAK_INPUT_SCALE;
            forward *= SNEAK_INPUT_SCALE;
        }
        self.sneaking = input.sneak;
        self.set_sprinting(false);
        self.fall_distance = 0.0;
        TickOutput {
            abilities: None,
            sprint_action: None,
            sneak_action: None,
            horse_jump,
            packet: MovePacket::Look {
                yaw: self.yaw,
                pitch: self.pitch,
                on_ground: self.on_ground,
            },
            steer: Some(Steer {
                sideways,
                forward,
                jump: input.jump,
                sneak: input.sneak,
            }),
        }
    }
}
