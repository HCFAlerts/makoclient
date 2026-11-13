#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SprintToggle {
    enabled: bool,
    latched: bool,
}

impl SprintToggle {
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

    pub fn is_latched(&self) -> bool {
        self.latched
    }

    pub fn key_down(&self, held: bool) -> bool {
        if self.enabled { self.latched } else { held }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_passes_the_held_key_through() {
        let mut toggle = SprintToggle::default();
        toggle.press();
        assert!(!toggle.is_latched());
        assert!(toggle.key_down(true));
        assert!(!toggle.key_down(false));
    }

    #[test]
    fn on_latches_until_pressed_again() {
        let mut toggle = SprintToggle::default();
        toggle.set_enabled(true);
        assert!(!toggle.key_down(true));
        toggle.press();
        assert!(toggle.key_down(false));
        toggle.press();
        assert!(!toggle.key_down(false));
        toggle.press();
        toggle.set_enabled(false);
        assert!(!toggle.is_latched());
        assert!(!toggle.key_down(false));
    }
}
