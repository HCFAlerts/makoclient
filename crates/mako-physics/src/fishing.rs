use crate::math::{cos, sin};
use crate::player::Player;

const SIDE_OFFSET: f32 = 0.16;
const DROP: f64 = 0.1;
const AIM_SPEED: f32 = 0.4;
const CAST_SPEED: f64 = 1.5;
const CAST_SPREAD: f64 = 0.007499999832361937;

pub fn hook_cast_start(player: &Player) -> [f64; 3] {
    let yaw = player.yaw / 180.0 * std::f32::consts::PI;
    let [x, y, z] = player.eye_position();
    [
        x - f64::from(cos(yaw) * SIDE_OFFSET),
        y - DROP,
        z - f64::from(sin(yaw) * SIDE_OFFSET),
    ]
}

pub fn hook_cast_motion(player: &Player, gaussians: [f64; 3]) -> [f64; 3] {
    let yaw = player.yaw / 180.0 * std::f32::consts::PI;
    let pitch = player.pitch / 180.0 * std::f32::consts::PI;
    let aim = [
        f64::from(-sin(yaw) * cos(pitch) * AIM_SPEED),
        f64::from(-sin(pitch) * AIM_SPEED),
        f64::from(cos(yaw) * cos(pitch) * AIM_SPEED),
    ];
    let length = f64::from((aim[0] * aim[0] + aim[1] * aim[1] + aim[2] * aim[2]).sqrt() as f32);
    [0, 1, 2].map(|i| (aim[i] / length + gaussians[i] * CAST_SPREAD) * CAST_SPEED)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(yaw: f32, pitch: f32) -> Player {
        Player::new(0.5, 64.0, 0.5, yaw, pitch)
    }

    #[test]
    fn a_level_cast_flies_forward_at_one_and_a_half_blocks_per_tick() {
        let motion = hook_cast_motion(&player(0.0, 0.0), [0.0; 3]);
        assert!(motion[0].abs() < 1e-6, "{motion:?}");
        assert!(motion[1].abs() < 1e-6, "{motion:?}");
        assert!((motion[2] - 1.5).abs() < 1e-6, "{motion:?}");
        let up = hook_cast_motion(&player(90.0, -45.0), [0.0; 3]);
        assert!(up[0] < -1.0 && up[1] > 1.0 && up[2].abs() < 1e-3, "{up:?}");
    }

    #[test]
    fn the_hook_starts_below_the_eyes_and_off_to_the_side() {
        let p = player(0.0, 0.0);
        let [x, y, z] = hook_cast_start(&p);
        assert!((x - (0.5 - 0.16)).abs() < 1e-6);
        assert!((y - (p.eye_position()[1] - 0.1)).abs() < 1e-9);
        assert!((z - 0.5).abs() < 1e-6);
    }
}
