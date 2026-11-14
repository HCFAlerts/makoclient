#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SneakToggle {
    enabled: bool,
    latched: bool,
}

impl SneakToggle {
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.latched = false;
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn press(&mut self) {
        if self.enabled {
            self.latched = !self.latched;
        }
    }

    pub fn release(&mut self) {
        self.latched = false;
    }

    pub fn is_latched(&self) -> bool {
        self.latched
    }

    pub fn key_down(&self, held: bool, flying: bool) -> bool {
        if self.enabled && !flying {
            self.latched
        } else {
            held
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_passes_the_held_key_through() {
        let mut toggle = SneakToggle::default();
        toggle.press();
        assert!(!toggle.is_latched());
        assert!(toggle.key_down(true, false));
        assert!(!toggle.key_down(false, false));
    }

    #[test]
    fn on_latches_until_pressed_again() {
        let mut toggle = SneakToggle::default();
        toggle.set_enabled(true);
        assert!(!toggle.key_down(true, false));
        assert!(!toggle.key_down(false, false));
        toggle.press();
        assert!(toggle.key_down(false, false));
        toggle.press();
        assert!(!toggle.key_down(false, false));
        toggle.press();
        toggle.set_enabled(false);
        assert!(!toggle.is_latched());
        assert!(!toggle.key_down(false, false));
    }

    #[test]
    fn release_and_flight_return_control_to_the_key() {
        let mut toggle = SneakToggle::default();
        toggle.set_enabled(true);
        toggle.press();
        toggle.release();
        assert!(!toggle.key_down(false, false));
        toggle.press();
        assert!(toggle.key_down(false, false));
        assert!(!toggle.key_down(false, true));
        assert!(toggle.key_down(true, true));
        assert!(toggle.is_latched());
    }
}
