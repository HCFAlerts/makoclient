use mako_physics::{cos, sin};

use crate::messages::ProtocolVersion;

pub const VANILLA_REACH: f64 = 3.0;
pub const HURT_TICKS: u8 = 10;
pub const SWORD_COOLDOWN_TICKS: f32 = 12.5;
const KB_VERTICAL_CAP: f64 = 0.4000000059604645;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SprintHit {
    pub active: bool,
    pub reset: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SprintTracker {
    held: bool,
    needs_release: bool,
}

impl SprintTracker {
    pub fn observe(&mut self, sprinting: bool) -> SprintHit {
        if !sprinting {
            self.held = false;
            self.needs_release = false;
            return SprintHit {
                active: false,
                reset: false,
            };
        }
        let fresh = !self.held;
        self.held = true;
        if self.needs_release {
            return SprintHit {
                active: false,
                reset: false,
            };
        }
        SprintHit {
            active: true,
            reset: fresh,
        }
    }

    pub fn consume_sprint_hit(&mut self) {
        self.needs_release = true;
        self.held = true;
    }
}

pub fn attack_scale(version: ProtocolVersion, cooldown: f32) -> f32 {
    match version {
        ProtocolVersion::V1_8_9 => 1.0,
        ProtocolVersion::V1_21_11 => {
            let charged = cooldown.clamp(0.0, 1.0);
            0.2 + charged * charged * 0.8
        }
    }
}

pub fn cooldown_progress(ticks_since_hit: u64, first_swing: bool) -> f32 {
    if first_swing {
        1.0
    } else {
        (ticks_since_hit as f32 / SWORD_COOLDOWN_TICKS).min(1.0)
    }
}

pub fn knockback_189(
    victim_vel: [f64; 3],
    victim_pos: [f64; 3],
    attacker_pos: [f64; 3],
    attacker_yaw: f32,
    sprint_hit: bool,
) -> ([f64; 3], [f64; 3]) {
    let mut vx = victim_vel[0];
    let mut vy = victim_vel[1];
    let mut vz = victim_vel[2];
    if sprint_hit {
        let yaw = attacker_yaw * std::f32::consts::PI / 180.0;
        vx += f64::from(-sin(yaw) * 0.5);
        vy += 0.1;
        vz += f64::from(cos(yaw) * 0.5);
    }
    let (dir_x, dir_z) = horizontal_direction(attacker_pos, victim_pos);
    vx *= 0.5;
    vy *= 0.5;
    vz *= 0.5;
    vx -= dir_x * 0.4;
    vy += 0.4;
    vz -= dir_z * 0.4;
    if vy > KB_VERTICAL_CAP {
        vy = KB_VERTICAL_CAP;
    }
    finish(victim_vel, [vx, vy, vz])
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModernHit {
    pub on_ground: bool,
    pub sprint_hit: bool,
    pub cooldown: f32,
    pub resistance: f64,
}

pub fn knockback_121(
    victim_vel: [f64; 3],
    victim_pos: [f64; 3],
    attacker_pos: [f64; 3],
    attacker_yaw: f32,
    hit: ModernHit,
) -> ([f64; 3], [f64; 3]) {
    let resistance = hit.resistance.clamp(0.0, 1.0);
    let (dir_x, dir_z) = horizontal_direction(attacker_pos, victim_pos);
    let mut vel = apply_directional(
        victim_vel,
        dir_x,
        dir_z,
        0.4 * (1.0 - resistance),
        hit.on_ground,
    );
    if hit.sprint_hit && hit.cooldown > 0.9 {
        let yaw = attacker_yaw * std::f32::consts::PI / 180.0;
        vel = apply_directional(
            vel,
            f64::from(sin(yaw)),
            f64::from(-cos(yaw)),
            0.5 * (1.0 - resistance),
            hit.on_ground,
        );
    }
    finish(victim_vel, vel)
}

fn horizontal_direction(attacker_pos: [f64; 3], victim_pos: [f64; 3]) -> (f64, f64) {
    let mut dx = attacker_pos[0] - victim_pos[0];
    let mut dz = attacker_pos[2] - victim_pos[2];
    let mut dist_sq = dx * dx + dz * dz;
    if dist_sq < 1.0e-4 {
        dx = 0.01;
        dz = 0.0;
        dist_sq = 0.0001;
    }
    let dist = dist_sq.sqrt();
    (dx / dist, dz / dist)
}

fn apply_directional(
    vel: [f64; 3],
    dir_x: f64,
    dir_z: f64,
    strength: f64,
    on_ground: bool,
) -> [f64; 3] {
    if strength <= 0.0 {
        return vel;
    }
    let mag = (dir_x * dir_x + dir_z * dir_z).sqrt();
    if mag < 1.0e-8 {
        return vel;
    }
    let nx = dir_x / mag * strength;
    let nz = dir_z / mag * strength;
    let y = if on_ground {
        (vel[1] / 2.0 + strength).min(KB_VERTICAL_CAP)
    } else {
        vel[1]
    };
    [vel[0] / 2.0 - nx, y, vel[2] / 2.0 - nz]
}

fn finish(before: [f64; 3], after: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    (
        after,
        [
            after[0] - before[0],
            after[1] - before[1],
            after[2] - before[2],
        ],
    )
}
