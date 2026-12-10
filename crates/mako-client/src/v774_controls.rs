// Keyboard and mouse state for the windowed 1.21.11 client.
//
// The binds, mouse sensitivity, mouse inversion and field of view come from the
// same options.txt the 1.8.9 client writes, so a player's controls carry over
// between versions. Movement keys are held state; everything else is reported
// back to the game loop as the actions a press or release triggered.

use std::time::{Duration, Instant};

use mako_physics_v774::Input;
use mako_render::MoveInput;

use crate::game_options::GameOptions;
use crate::keybinds::{Action, Bind, KeyBinds};

// Vanilla starts sprinting when forward is pressed again within 7 ticks.
const SPRINT_DOUBLE_TAP: Duration = Duration::from_millis(350);
// Vanilla look scale: (sensitivity * 0.6 + 0.2)^3 * 8, times 0.15 degrees per pixel.
const DEGREES_PER_UNIT: f32 = 0.15;

#[derive(Debug, Clone)]
pub struct Controls {
    binds: KeyBinds,
    sensitivity: f32,
    invert: bool,
    forward: bool,
    back: bool,
    left: bool,
    right: bool,
    jump: bool,
    sneak: bool,
    sprint_key: bool,
    sprint_latch: bool,
    last_forward: Option<Instant>,
}

impl Controls {
    pub fn new(options: &GameOptions) -> Self {
        let mut controls = Self {
            binds: KeyBinds::default(),
            sensitivity: 0.5,
            invert: false,
            forward: false,
            back: false,
            left: false,
            right: false,
            jump: false,
            sneak: false,
            sprint_key: false,
            sprint_latch: false,
            last_forward: None,
        };
        controls.apply_options(options);
        controls
    }

    pub fn apply_options(&mut self, options: &GameOptions) {
        self.binds = options.keys.clone();
        self.sensitivity = options.sensitivity;
        self.invert = options.invert_mouse;
    }

    /// Releases every held key, for example when a screen takes the input.
    pub fn clear(&mut self) {
        self.forward = false;
        self.back = false;
        self.left = false;
        self.right = false;
        self.jump = false;
        self.sneak = false;
        self.sprint_key = false;
        self.sprint_latch = false;
    }

    /// Records a key or mouse button change and returns the actions bound to it.
    /// Held movement keys update the state here; the caller handles the rest.
    pub fn bind_changed(
        &mut self,
        bind: Bind,
        pressed: bool,
        repeat: bool,
        now: Instant,
    ) -> Vec<Action> {
        if bind == Bind::None {
            return Vec::new();
        }
        let actions: Vec<Action> = Action::ALL
            .into_iter()
            .filter(|action| self.binds.get(*action) == bind)
            .collect();
        for action in &actions {
            match action {
                Action::Forward => self.set_forward(pressed, repeat, now),
                Action::Back => self.back = pressed,
                Action::Left => self.left = pressed,
                Action::Right => self.right = pressed,
                Action::Jump => self.jump = pressed,
                Action::Sneak => self.sneak = pressed,
                Action::Sprint => self.sprint_key = pressed,
                _ => {}
            }
        }
        actions
    }

    fn set_forward(&mut self, pressed: bool, repeat: bool, now: Instant) {
        if repeat {
            return;
        }
        if pressed {
            if !self.forward
                && self
                    .last_forward
                    .is_some_and(|last| now.duration_since(last) <= SPRINT_DOUBLE_TAP)
            {
                self.sprint_latch = true;
            }
            self.last_forward = Some(now);
        } else {
            self.sprint_latch = false;
        }
        self.forward = pressed;
    }

    pub fn input(&self) -> Input {
        Input {
            forward: self.forward,
            backward: self.back,
            left: self.left,
            right: self.right,
            jump: self.jump,
            shift: self.sneak,
            sprint: self.sprint_key || self.sprint_latch,
            using_item: false,
        }
    }

    pub fn movement(&self) -> MoveInput {
        let axis = |positive: bool, negative: bool| f32::from(positive) - f32::from(negative);
        MoveInput {
            forward: axis(self.forward, self.back),
            right: axis(self.right, self.left),
            up: axis(self.jump, self.sneak),
        }
    }

    pub fn fast(&self) -> bool {
        self.sprint_key
    }

    pub fn degrees_per_pixel(&self) -> f32 {
        let f = self.sensitivity * 0.6 + 0.2;
        f * f * f * 8.0 * DEGREES_PER_UNIT
    }

    /// Yaw and pitch change in degrees for a raw mouse movement in pixels.
    pub fn look(&self, dx: f64, dy: f64) -> (f32, f32) {
        let scale = self.degrees_per_pixel();
        let dy = if self.invert { -dy } else { dy };
        (dx as f32 * scale, dy as f32 * scale)
    }
}

#[cfg(test)]
mod tests {
    use winit::keyboard::KeyCode;

    use super::*;

    fn controls() -> Controls {
        Controls::new(&GameOptions::default())
    }

    #[test]
    fn default_binds_drive_movement() {
        let mut c = controls();
        let now = Instant::now();
        let actions = c.bind_changed(Bind::Key(KeyCode::KeyW), true, false, now);
        assert_eq!(actions, vec![Action::Forward]);
        c.bind_changed(Bind::Key(KeyCode::Space), true, false, now);
        c.bind_changed(Bind::Key(KeyCode::ShiftLeft), true, false, now);
        let input = c.input();
        assert!(input.forward && input.jump && input.shift && !input.sprint);
    }

    #[test]
    fn clear_releases_everything() {
        let mut c = controls();
        let now = Instant::now();
        c.bind_changed(Bind::Key(KeyCode::KeyW), true, false, now);
        c.bind_changed(Bind::Key(KeyCode::ControlLeft), true, false, now);
        c.clear();
        assert_eq!(c.input(), Input::default());
    }

    #[test]
    fn double_tap_forward_sprints_until_forward_is_released() {
        let mut c = controls();
        let w = Bind::Key(KeyCode::KeyW);
        let start = Instant::now();
        c.bind_changed(w, true, false, start);
        c.bind_changed(w, false, false, start + Duration::from_millis(80));
        assert!(!c.input().sprint);
        c.bind_changed(w, true, false, start + Duration::from_millis(200));
        assert!(c.input().sprint);
        c.bind_changed(w, true, true, start + Duration::from_millis(600));
        assert!(c.input().sprint, "key repeat keeps sprinting");
        c.bind_changed(w, false, false, start + Duration::from_millis(900));
        assert!(!c.input().sprint);
    }

    #[test]
    fn slow_second_tap_does_not_sprint() {
        let mut c = controls();
        let w = Bind::Key(KeyCode::KeyW);
        let start = Instant::now();
        c.bind_changed(w, true, false, start);
        c.bind_changed(w, false, false, start + Duration::from_millis(50));
        c.bind_changed(w, true, false, start + Duration::from_millis(500));
        assert!(!c.input().sprint);
    }

    #[test]
    fn default_sensitivity_matches_vanilla() {
        let c = controls();
        assert!((c.degrees_per_pixel() - 0.15).abs() < 1e-6);
        assert_eq!(c.look(10.0, 4.0), (1.5, 0.6));
    }

    #[test]
    fn inverted_mouse_flips_pitch_only() {
        let mut options = GameOptions::default();
        options.invert_mouse = true;
        let c = Controls::new(&options);
        let (yaw, pitch) = c.look(10.0, 4.0);
        assert!((yaw - 1.5).abs() < 1e-6 && (pitch + 0.6).abs() < 1e-6);
    }

    #[test]
    fn rebinding_moves_the_action() {
        let mut options = GameOptions::default();
        options
            .keys
            .set(Action::Jump, Bind::Key(KeyCode::KeyJ))
            .unwrap();
        let mut c = Controls::new(&options);
        let now = Instant::now();
        assert!(
            c.bind_changed(Bind::Key(KeyCode::Space), true, false, now)
                .is_empty()
        );
        assert_eq!(
            c.bind_changed(Bind::Key(KeyCode::KeyJ), true, false, now),
            vec![Action::Jump]
        );
        assert!(c.input().jump);
    }

    #[test]
    fn mouse_binds_report_attack_and_use() {
        let mut c = controls();
        let now = Instant::now();
        assert_eq!(
            c.bind_changed(Bind::Mouse(0), true, false, now),
            vec![Action::Attack]
        );
        assert_eq!(
            c.bind_changed(Bind::Mouse(1), true, false, now),
            vec![Action::Use]
        );
        assert_eq!(
            c.bind_changed(Bind::Mouse(2), true, false, now),
            vec![Action::PickBlock]
        );
    }
}
