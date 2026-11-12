use mako_render::MoveInput;
use winit::keyboard::KeyCode;

#[derive(Debug, Default)]
pub struct Input {
    forward: bool,
    back: bool,
    left: bool,
    right: bool,
    up: bool,
    down: bool,
    fast: bool,
}

impl Input {
    pub fn set(&mut self, key: KeyCode, pressed: bool) {
        match key {
            KeyCode::KeyW => self.forward = pressed,
            KeyCode::KeyS => self.back = pressed,
            KeyCode::KeyA => self.left = pressed,
            KeyCode::KeyD => self.right = pressed,
            KeyCode::Space => self.up = pressed,
            KeyCode::ShiftLeft => self.down = pressed,
            KeyCode::ControlLeft | KeyCode::ControlRight => self.fast = pressed,
            _ => {}
        }
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn fast(&self) -> bool {
        self.fast
    }

    pub fn physics(&self) -> mako_physics::Input {
        mako_physics::Input {
            forward: self.forward,
            back: self.back,
            left: self.left,
            right: self.right,
            jump: self.up,
            sneak: self.down,
            sprint: self.fast,
            using_item: false,
        }
    }

    pub fn movement(&self) -> MoveInput {
        let axis = |plus: bool, minus: bool| f32::from(u8::from(plus)) - f32::from(u8::from(minus));
        MoveInput {
            forward: axis(self.forward, self.back),
            right: axis(self.right, self.left),
            up: axis(self.up, self.down),
        }
    }
}

pub fn vanilla_mouse_delta((x, y): (f64, f64)) -> (f64, f64) {
    (x, -y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mouse_down_looks_down_like_vanilla() {
        let mut player: mako_physics::Player = mako_physics::Player::new(0.0, 64.0, 0.0, 0.0, 0.0);
        let (dx, dy) = vanilla_mouse_delta((0.0, 10.0));
        player.turn(dx, dy);
        assert!(player.pitch > 0.0);
        let (dx, dy) = vanilla_mouse_delta((0.0, -20.0));
        player.turn(dx, dy);
        assert!(player.pitch < 0.0);
    }

    #[test]
    fn opposite_keys_cancel() {
        let mut input = Input::default();
        input.set(KeyCode::KeyW, true);
        input.set(KeyCode::KeyS, true);
        input.set(KeyCode::KeyD, true);
        assert_eq!(
            input.movement(),
            MoveInput {
                forward: 0.0,
                right: 1.0,
                up: 0.0
            }
        );
    }

    #[test]
    fn clear_releases_everything() {
        let mut input = Input::default();
        input.set(KeyCode::Space, true);
        input.set(KeyCode::ControlLeft, true);
        input.clear();
        assert_eq!(input.movement(), MoveInput::default());
        assert!(!input.fast());
    }
}
