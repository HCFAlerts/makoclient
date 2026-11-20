use mako_physics::Player;
use mako_render::first_person::Bobbing;

const WALK_SCALE: f64 = 0.6;
const BOB_LIMIT: f32 = 0.1;
const BOB_FOLLOW: f32 = 0.4;
const TILT_SCALE: f32 = 0.2;
const TILT_DEGREES: f64 = 15.0;
const TILT_FOLLOW: f32 = 0.8;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ViewBob {
    walked: f32,
    prev_walked: f32,
    bob: f32,
    prev_bob: f32,
    tilt: f32,
    prev_tilt: f32,
}

impl ViewBob {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn tick(&mut self, player: &Player, riding: bool, dead: bool) {
        self.prev_walked = self.walked;
        self.prev_bob = self.bob;
        self.prev_tilt = self.tilt;
        if !riding && !player.spectator && !(player.on_ground && player.sneaking) {
            let dx = player.x - player.prev_x;
            let dz = player.z - player.prev_z;
            self.walked = (f64::from(self.walked) + (dx * dx + dz * dz).sqrt() * WALK_SCALE) as f32;
        }
        let mut target =
            (player.motion_x * player.motion_x + player.motion_z * player.motion_z).sqrt() as f32;
        if target > BOB_LIMIT {
            target = BOB_LIMIT;
        }
        if !player.on_ground || dead {
            target = 0.0;
        }
        let mut tilt = ((-player.motion_y * f64::from(TILT_SCALE)).atan() * TILT_DEGREES) as f32;
        if player.on_ground || dead || riding {
            tilt = 0.0;
        }
        self.bob += (target - self.bob) * BOB_FOLLOW;
        self.tilt += (tilt - self.tilt) * TILT_FOLLOW;
    }

    pub fn sample(&self, partial: f32) -> Bobbing {
        let step = self.walked - self.prev_walked;
        Bobbing {
            walked: self.walked + step * partial,
            amount: self.prev_bob + (self.bob - self.prev_bob) * partial,
            tilt: self.prev_tilt + (self.tilt - self.prev_tilt) * partial,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walking(ticks: usize, step: f64) -> (ViewBob, Player) {
        let mut player = Player::new(0.5, 64.0, 0.5, 0.0, 0.0);
        player.on_ground = true;
        let mut view = ViewBob::default();
        for _ in 0..ticks {
            player.prev_x = player.x;
            player.prev_z = player.z;
            player.z += step;
            player.motion_z = step * 0.546;
            view.tick(&player, false, false);
        }
        (view, player)
    }

    #[test]
    fn steady_walking_advances_the_phase_evenly_between_ticks_and_frames() {
        let (mut view, mut player) = walking(40, 0.2158);
        let per_tick = (0.2158 * WALK_SCALE) as f32;
        let mut previous = view.sample(0.0).walked;
        for _ in 0..20 {
            for frame in 1..=4 {
                let walked = view.sample(frame as f32 / 4.0).walked;
                assert!(
                    (walked - previous - per_tick / 4.0).abs() < 1e-3,
                    "{walked} {previous}"
                );
                previous = walked;
            }
            player.prev_z = player.z;
            player.z += 0.2158;
            view.tick(&player, false, false);
            assert!((view.sample(0.0).walked - previous).abs() < 1e-3);
        }
        assert!((view.sample(0.5).amount - BOB_LIMIT).abs() < 1e-4);
    }

    #[test]
    fn the_bob_eases_like_vanilla_and_stops_in_the_air() {
        let (mut view, mut player) = walking(1, 0.1);
        assert!((view.sample(1.0).amount - 0.1 * 0.546 * 0.4).abs() < 1e-6);
        player.on_ground = false;
        let before = view.sample(1.0).amount;
        view.tick(&player, false, false);
        assert!((view.sample(1.0).amount - before * 0.6).abs() < 1e-6);
    }

    #[test]
    fn sneaking_on_the_ground_riding_and_spectating_do_not_walk() {
        let (mut view, mut player) = walking(5, 0.1);
        let walked = view.sample(0.0).walked;
        player.prev_z = player.z;
        player.z += 0.1;
        player.sneaking = true;
        view.tick(&player, false, false);
        player.sneaking = false;
        view.tick(&player, true, false);
        player.spectator = true;
        view.tick(&player, false, false);
        assert_eq!(view.sample(0.0).walked, walked);
        view.reset();
        assert_eq!(view.sample(0.7), Bobbing::default());
    }

    #[test]
    fn falling_tilts_the_view_down_and_landing_eases_it_back() {
        let mut player = Player::new(0.5, 64.0, 0.5, 0.0, 0.0);
        let mut view = ViewBob::default();
        player.on_ground = false;
        player.motion_y = -0.5;
        view.tick(&player, false, false);
        let target = ((0.5 * f64::from(0.2f32)).atan() * 15.0) as f32;
        assert_eq!(view.sample(1.0).tilt, target * 0.8);
        assert_eq!(view.sample(0.0).tilt, 0.0);
        view.tick(&player, false, false);
        let falling = view.sample(1.0).tilt;
        assert!((falling - target * 0.96).abs() < 1e-5, "{falling}");
        player.on_ground = true;
        view.tick(&player, false, false);
        assert!((view.sample(1.0).tilt - falling * 0.2).abs() < 1e-6);
        player.on_ground = false;
        player.motion_y = 0.42;
        view.tick(&player, false, false);
        assert!(view.sample(1.0).tilt < 0.0);
    }

    #[test]
    fn dead_or_riding_players_do_not_tilt() {
        let mut player = Player::new(0.5, 64.0, 0.5, 0.0, 0.0);
        player.on_ground = false;
        player.motion_y = -1.0;
        let mut view = ViewBob::default();
        view.tick(&player, false, true);
        view.tick(&player, true, false);
        assert_eq!(view.sample(1.0).tilt, 0.0);
    }
}
