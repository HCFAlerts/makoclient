pub mod route;

use anyhow::{Result, bail};
use mako_physics::{Input, Player};

const CIRCLE_DEGREES_PER_TICK: f32 = 4.5;
const SWING_INTERVAL_TICKS: u64 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scenario {
    Idle,
    Walk,
    Sprint,
    SprintJump,
    StrafeCircle,
    SneakEdge,
    Stairs,
    JumpSpam,
    Swing,
}

impl Scenario {
    pub const NAMES: &'static str =
        "idle, walk, sprint, sprint-jump, strafe-circle, sneak-edge, stairs, jump-spam, swing";

    pub fn parse(name: &str) -> Result<Self> {
        Ok(match name {
            "idle" => Self::Idle,
            "walk" => Self::Walk,
            "sprint" => Self::Sprint,
            "sprint-jump" => Self::SprintJump,
            "strafe-circle" => Self::StrafeCircle,
            "sneak-edge" => Self::SneakEdge,
            "stairs" => Self::Stairs,
            "jump-spam" => Self::JumpSpam,
            "swing" => Self::Swing,
            other => bail!("unknown bot scenario '{other}' (known: {})", Self::NAMES),
        })
    }

    pub fn input(self, tick: u64, player: &mut Player) -> Input {
        let forward = Input {
            forward: true,
            ..Input::default()
        };
        match self {
            Self::Idle | Self::Swing => Input::default(),
            Self::Walk => forward,
            Self::Sprint | Self::Stairs => Input {
                sprint: true,
                ..forward
            },
            Self::SprintJump => Input {
                sprint: true,
                jump: true,
                ..forward
            },
            Self::StrafeCircle => {
                if tick > 0 {
                    let yaw = player.yaw + CIRCLE_DEGREES_PER_TICK;
                    player.set_rotation(yaw, player.pitch);
                }
                Input {
                    sprint: true,
                    ..forward
                }
            }
            Self::SneakEdge => Input {
                sneak: true,
                ..forward
            },
            Self::JumpSpam => Input {
                jump: true,
                ..forward
            },
        }
    }
}

impl Scenario {
    pub fn swings(self, tick: u64) -> bool {
        self == Self::Swing && tick.is_multiple_of(SWING_INTERVAL_TICKS)
    }
}

#[derive(Debug, Default)]
pub struct Summary {
    pub ticks: u64,
    pub ground_packets: u64,
    pub look_packets: u64,
    pub position_packets: u64,
    pub position_look_packets: u64,
    pub ticks_on_ground: u64,
    pub ticks_sprinting: u64,
    pub max_speed: f64,
    pub start: Option<(f64, f64, f64)>,
}

impl Summary {
    pub fn record(
        &mut self,
        player: &Player,
        output: &mako_physics::TickOutput,
        before: (f64, f64),
    ) {
        use mako_physics::MovePacket;
        if self.start.is_none() {
            self.start = Some((before.0, player.y, before.1));
        }
        self.ticks += 1;
        match output.packet {
            MovePacket::Ground { .. } => self.ground_packets += 1,
            MovePacket::Look { .. } => self.look_packets += 1,
            MovePacket::Position { .. } => self.position_packets += 1,
            MovePacket::PositionLook { .. } => self.position_look_packets += 1,
        }
        if player.on_ground {
            self.ticks_on_ground += 1;
        }
        if player.sprinting {
            self.ticks_sprinting += 1;
        }
        let speed = (player.x - before.0).hypot(player.z - before.1);
        self.max_speed = self.max_speed.max(speed);
    }

    pub fn print(&self, name: &str, player: &Player) {
        println!(
            "bot {name}: {} ticks, packets: {} pos+look, {} pos, {} look, {} ground",
            self.ticks,
            self.position_look_packets,
            self.position_packets,
            self.look_packets,
            self.ground_packets
        );
        println!(
            "on ground {} ticks, sprinting {} ticks, max horizontal speed {:.4} blocks/tick",
            self.ticks_on_ground, self.ticks_sprinting, self.max_speed
        );
        if let Some((x, y, z)) = self.start {
            println!("started at {x:.3} {y:.3} {z:.3}");
        }
        println!(
            "final position {:.4} {:.4} {:.4}, yaw {:.2} pitch {:.2}, on_ground {}",
            player.x, player.y, player.z, player.yaw, player.pitch, player.on_ground
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_documented_scenario_parses() {
        for name in Scenario::NAMES.split(", ") {
            assert!(Scenario::parse(name).is_ok(), "{name}");
        }
        assert!(Scenario::parse("fly").is_err());
    }

    #[test]
    fn strafe_circle_turns_every_tick_after_the_first() {
        let mut player = Player::new(0.0, 64.0, 0.0, 0.0, 0.0);
        Scenario::StrafeCircle.input(0, &mut player);
        assert_eq!(player.yaw, 0.0);
        Scenario::StrafeCircle.input(1, &mut player);
        Scenario::StrafeCircle.input(2, &mut player);
        assert_eq!(player.yaw, 9.0);
    }

    #[test]
    fn swing_stands_still_and_swings_every_ten_ticks() {
        let mut player = Player::new(0.0, 64.0, 0.0, 0.0, 0.0);
        let input = Scenario::Swing.input(3, &mut player);
        assert!(!input.forward && !input.jump && !input.sneak);
        let swings: Vec<u64> = (0..25).filter(|&t| Scenario::Swing.swings(t)).collect();
        assert_eq!(swings, vec![0, 10, 20]);
        assert!(!Scenario::Idle.swings(0));
    }

    #[test]
    fn sneak_edge_sneaks_and_walks_forward() {
        let mut player = Player::new(0.0, 64.0, 0.0, 0.0, 0.0);
        let input = Scenario::SneakEdge.input(0, &mut player);
        assert!(input.sneak && input.forward && !input.sprint);
    }
}
