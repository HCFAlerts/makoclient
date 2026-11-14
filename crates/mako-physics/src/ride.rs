use crate::player::{MovePacket, Player, TickOutput};
use crate::rules::Ruleset;

const PASSENGER_OFFSET: f64 = -0.35;
const SNEAK_INPUT_SCALE: f32 = 0.3;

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
    pub fn ride(&mut self, input: &crate::Input, anchor: [f64; 3], offset: f64) -> TickOutput {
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
        self.sprinting = false;
        self.fall_distance = 0.0;
        TickOutput {
            send_abilities: false,
            sprint_action: None,
            sneak_action: None,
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
