use mako_render::MoveInput;

use crate::keybinds::Action;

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
    pub fn set(&mut self, action: Action, pressed: bool) -> bool {
        let flag = match action {
            Action::Forward => &mut self.forward,
            Action::Back => &mut self.back,
            Action::Left => &mut self.left,
            Action::Right => &mut self.right,
            Action::Jump => &mut self.up,
            Action::Sneak => &mut self.down,
            Action::Sprint => &mut self.fast,
            _ => return false,
        };
        *flag = pressed;
        true
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn fast(&self) -> bool {
        self.fast
    }

    pub fn hud_keys(&self, attack: bool, use_item: bool) -> crate::hud_mods::Keys {
        crate::hud_mods::Keys {
            forward: self.forward,
            back: self.back,
            left: self.left,
            right: self.right,
            jump: self.up,
            attack,
            use_item,
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mouse_down_looks_down_like_vanilla() {
        let mut player: mako_physics::Player = mako_physics::Player::new(0.0, 64.0, 0.0, 0.0, 0.0);
        let options = crate::game_options::GameOptions::default();
        let (dx, dy) = options.mouse_delta((0.0, 10.0));
        player.turn(dx, dy);
        assert!(player.pitch > 0.0);
        let (dx, dy) = options.mouse_delta((0.0, -20.0));
        player.turn(dx, dy);
        assert!(player.pitch < 0.0);
    }

    #[test]
    fn opposite_keys_cancel() {
        let mut input = Input::default();
        assert!(input.set(Action::Forward, true));
        input.set(Action::Back, true);
        input.set(Action::Right, true);
        assert!(!input.set(Action::Chat, true));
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
        input.set(Action::Jump, true);
        input.set(Action::Sprint, true);
        input.clear();
        assert_eq!(input.movement(), MoveInput::default());
        assert!(!input.fast());
    }
}
