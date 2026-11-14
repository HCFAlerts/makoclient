use anyhow::Result;
use glam::Vec3;
use mako_physics::{Input, Player, TickOutput};
use mako_render::Camera;
use mako_world::{ColumnPos, World};

use crate::net::{PlayerUpdate, Teleport};

pub const TICK_SECONDS: f64 = 0.05;
const MAX_CATCH_UP: f64 = 0.5;

pub enum Phase<'a> {
    Tick,
    Before(&'a mut Player, &'a mut World, &'a mut Input),
    After(&'a TickOutput, &'a Player, &'a World),
}

pub struct Sim {
    pub player: Player,
    pub ride: Option<(i32, f64, bool)>,
    accumulator: f64,
    active: bool,
}

pub fn camera_yaw(mc_yaw_degrees: f32) -> f32 {
    std::f32::consts::PI - mc_yaw_degrees.to_radians()
}

pub fn camera_pitch(mc_pitch_degrees: f32) -> f32 {
    -mc_pitch_degrees.to_radians()
}

impl Sim {
    pub fn new() -> Self {
        Self {
            player: Player::new(0.0, 0.0, 0.0, 0.0, 0.0),
            ride: None,
            accumulator: 0.0,
            active: false,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn spawn(&mut self, x: f64, y: f64, z: f64, yaw: f32, pitch: f32) {
        self.player.apply_server_position(x, y, z, yaw, pitch, 0);
        self.active = true;
        self.accumulator = 0.0;
    }

    pub fn teleport(&mut self, t: &Teleport) {
        self.player
            .apply_server_position(t.x, t.y, t.z, t.yaw, t.pitch, t.flags);
        self.active = true;
    }

    pub fn apply(&mut self, update: &PlayerUpdate) {
        match update {
            PlayerUpdate::Teleport(t) => self.teleport(t),
            PlayerUpdate::SetMotion([x, y, z]) => {
                self.player.motion_x = *x;
                self.player.motion_y = *y;
                self.player.motion_z = *z;
            }
            PlayerUpdate::AddMotion([x, y, z]) => {
                self.player.motion_x += *x;
                self.player.motion_y += *y;
                self.player.motion_z += *z;
            }
            PlayerUpdate::Abilities(abilities) => self.player.abilities = *abilities,
        }
    }

    pub fn deactivate(&mut self) {
        self.active = false;
        self.accumulator = 0.0;
    }

    pub fn respawn(&mut self) {
        let sensitivity = self.player.sensitivity;
        self.player = Player::new(0.0, 0.0, 0.0, 0.0, 0.0);
        self.player.sensitivity = sensitivity;
        self.ride = None;
        self.deactivate();
    }

    pub fn set_gamemode(&mut self, gamemode: u8) {
        let mode = gamemode & 7;
        self.player.spectator = mode == 3;
        self.player.abilities.allow_flying = mode == 1 || mode == 3;
        self.player.abilities.flying = mode == 3;
    }

    pub fn place_feet_at(&mut self, position: Vec3) {
        self.player.apply_server_position(
            f64::from(position.x),
            f64::from(position.y),
            f64::from(position.z),
            self.player.yaw,
            self.player.pitch,
            0,
        );
    }

    fn ready(&self, world: &World) -> bool {
        let chunk = ColumnPos {
            x: mako_physics::floor_double(self.player.x) >> 4,
            z: mako_physics::floor_double(self.player.z) >> 4,
        };
        self.active && world.column(chunk).is_some()
    }

    pub fn tick(&mut self, world: &World, input: &Input) -> Option<TickOutput> {
        self.ready(world).then(|| self.player.tick(world, input))
    }

    pub fn advance(
        &mut self,
        world: &mut World,
        dt: f32,
        input: &Input,
        mut each: impl FnMut(Phase) -> Result<()>,
    ) -> Result<()> {
        self.accumulator = (self.accumulator + f64::from(dt)).min(MAX_CATCH_UP);
        while self.accumulator >= TICK_SECONDS {
            self.accumulator -= TICK_SECONDS;
            each(Phase::Tick)?;
            if self.ready(world) {
                let mut tick_input = *input;
                each(Phase::Before(&mut self.player, world, &mut tick_input))?;
                let anchor = self.ride.and_then(|(id, offset, horse)| {
                    let (x, y, z) = world.entities.get(id)?.smoothed_position();
                    Some(([x, y, z], offset, horse))
                });
                let output = match anchor {
                    Some((anchor, offset, horse)) => {
                        self.player.ride(&tick_input, anchor, offset, horse)
                    }
                    None => self.player.tick(world, &tick_input),
                };
                each(Phase::After(&output, &self.player, world))?;
            }
        }
        Ok(())
    }

    pub fn alpha(&self) -> f64 {
        (self.accumulator / TICK_SECONDS).clamp(0.0, 1.0)
    }

    pub fn eye_position(&self) -> Vec3 {
        let (x, y, z) = self.player.interpolated_position(self.alpha());
        Vec3::new(x as f32, y as f32 + self.player.eye_height(), z as f32)
    }

    pub fn sync_camera(&self, camera: &mut Camera) {
        camera.position = self.eye_position();
        self.sync_angles(camera);
    }

    pub fn sync_angles(&self, camera: &mut Camera) {
        camera.yaw = camera_yaw(self.player.yaw);
        camera.pitch = camera_pitch(self.player.pitch);
    }
}

#[cfg(test)]
mod tests {
    use mako_physics::Abilities;

    use super::*;

    #[test]
    fn minecraft_yaw_zero_faces_plus_z_and_minus_ninety_faces_plus_x() {
        let mut camera = Camera::new(Vec3::ZERO, 0.0, 0.0);
        camera.yaw = camera_yaw(0.0);
        assert!(camera.forward().z > 0.99);
        camera.yaw = camera_yaw(-90.0);
        assert!(camera.forward().x > 0.99);
    }

    #[test]
    fn pitch_down_is_negative_camera_pitch() {
        assert!(camera_pitch(45.0) < 0.0);
    }

    #[test]
    fn runs_whole_ticks_only_and_caps_catch_up() {
        let mut world = World::new();
        world.insert_column(ColumnPos { x: 0, z: 0 }, mako_world::Column::empty());
        let mut sim = Sim::new();
        sim.spawn(0.5, 100.0, 0.5, 0.0, 0.0);
        let mut ticks = 0;
        let input = Input::default();
        sim.advance(&mut world, 0.12, &input, |phase| {
            ticks += u32::from(matches!(phase, Phase::After(..)));
            Ok(())
        })
        .unwrap();
        assert_eq!(ticks, 2);
        assert!((sim.alpha() - 0.4).abs() < 1e-6);
        sim.advance(&mut world, 10.0, &input, |phase| {
            ticks += u32::from(matches!(phase, Phase::After(..)));
            Ok(())
        })
        .unwrap();
        assert!((11..=12).contains(&ticks), "{ticks}");
    }

    #[test]
    fn updates_apply_in_order() {
        let mut sim = Sim::new();
        sim.spawn(0.5, 64.0, 0.5, 0.0, 0.0);
        let teleport = Teleport {
            x: 1.0,
            y: 70.0,
            z: 1.0,
            yaw: 0.0,
            pitch: 0.0,
            flags: 0,
        };
        sim.apply(&PlayerUpdate::SetMotion([0.4, 0.36, -0.4]));
        sim.apply(&PlayerUpdate::AddMotion([0.1, 0.0, 0.0]));
        let p = &sim.player;
        assert_eq!((p.motion_x, p.motion_y, p.motion_z), (0.5, 0.36, -0.4));
        sim.apply(&PlayerUpdate::Teleport(teleport));
        let p = &sim.player;
        assert_eq!((p.motion_x, p.motion_y, p.motion_z), (0.0, 0.0, 0.0));
        sim.apply(&PlayerUpdate::SetMotion([0.0, 0.5, 0.0]));
        assert_eq!(sim.player.motion_y, 0.5);
    }

    #[test]
    fn respawn_starts_a_fresh_player_and_keeps_the_settings() {
        let mut sim = Sim::new();
        sim.spawn(0.5, 64.0, 0.5, 0.0, 0.0);
        sim.player.sensitivity = 0.9;
        sim.player.motion_x = 0.4;
        sim.player.fall_distance = 3.0;
        sim.player.food_level = 4;
        sim.player.movement_speed.base = 0.3;
        sim.player.set_sprinting(true);
        sim.ride = Some((7, 1.0, false));
        sim.respawn();
        assert!(!sim.is_active());
        assert!(sim.ride.is_none());
        let p = &sim.player;
        assert_eq!(p.sensitivity, 0.9);
        assert_eq!((p.motion_x, p.fall_distance, p.food_level), (0.0, 0.0, 20));
        assert!(!p.sprinting);
        assert_eq!(p.movement_speed, mako_physics::Attribute::movement_speed());
    }

    #[test]
    fn inactive_sim_does_not_tick() {
        let world = World::new();
        let mut sim = Sim::new();
        assert!(sim.tick(&world, &Input::default()).is_none());
    }

    #[test]
    fn gamemode_derives_flying_until_abilities_arrive() {
        let mut sim = Sim::new();
        sim.set_gamemode(1);
        assert!(sim.player.abilities.allow_flying);
        assert!(!sim.player.abilities.flying);
        assert!(!sim.player.spectator);
        sim.set_gamemode(3);
        assert!(sim.player.abilities.flying);
        assert!(sim.player.spectator);
        sim.set_gamemode(0);
        assert!(!sim.player.abilities.allow_flying);
        assert!(!sim.player.abilities.flying);
        assert!(!sim.player.spectator);
        assert_eq!(sim.player.abilities.fly_speed, 0.05);
        assert_eq!(sim.player.abilities.walk_speed, 0.1);
    }

    #[test]
    fn server_abilities_keep_the_spectator_flag() {
        let mut sim = Sim::new();
        sim.set_gamemode(3);
        sim.apply(&PlayerUpdate::Abilities(Abilities {
            invulnerable: true,
            flying: true,
            allow_flying: true,
            creative_mode: false,
            fly_speed: 0.05,
            walk_speed: 0.1,
        }));
        assert!(sim.player.spectator);
    }

    #[test]
    fn server_abilities_replace_the_gamemode_defaults() {
        let mut sim = Sim::new();
        sim.spawn(0.5, 64.0, 0.5, 0.0, 0.0);
        sim.set_gamemode(0);
        sim.apply(&PlayerUpdate::Abilities(Abilities {
            invulnerable: true,
            flying: true,
            allow_flying: true,
            creative_mode: false,
            fly_speed: 0.1,
            walk_speed: 0.2,
        }));
        let abilities = sim.player.abilities;
        assert!(abilities.invulnerable && abilities.flying && abilities.allow_flying);
        assert!(!abilities.creative_mode);
        assert_eq!((abilities.fly_speed, abilities.walk_speed), (0.1, 0.2));
    }
}
