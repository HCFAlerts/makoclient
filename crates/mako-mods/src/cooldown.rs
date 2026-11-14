use std::time::{Duration, Instant};

use crate::{COOLDOWNS, ModConfig, SettingValue};

pub const ENDER_PEARL: u16 = 368;
pub const GOLDEN_APPLE: u16 = 322;
const MAX_SECONDS: f32 = 60.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cooldown {
    EnderPearl,
    GoldenApple,
}

impl Cooldown {
    fn setting(self) -> &'static str {
        match self {
            Self::EnderPearl => "pearl_seconds",
            Self::GoldenApple => "apple_seconds",
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Cooldowns {
    pearl: Option<Instant>,
    apple: Option<Instant>,
}

impl Cooldowns {
    pub fn use_item(&mut self, item: u16, now: Instant) {
        match item {
            ENDER_PEARL => self.pearl = Some(now),
            GOLDEN_APPLE => self.apple = Some(now),
            _ => {}
        }
    }

    pub fn remaining(
        &self,
        cooldown: Cooldown,
        length: Duration,
        now: Instant,
    ) -> Option<Duration> {
        let started = match cooldown {
            Cooldown::EnderPearl => self.pearl,
            Cooldown::GoldenApple => self.apple,
        }?;
        let left = length.checked_sub(now.saturating_duration_since(started))?;
        (!left.is_zero()).then_some(left)
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

pub fn length(config: &ModConfig, cooldown: Cooldown) -> Duration {
    match config.value(COOLDOWNS, cooldown.setting()) {
        Some(SettingValue::Number(seconds)) if seconds.is_finite() => {
            Duration::from_secs_f32(seconds.clamp(0.0, MAX_SECONDS))
        }
        _ => Duration::ZERO,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pearl_timer_counts_down_and_then_ends() {
        let start = Instant::now();
        let mut cooldowns = Cooldowns::default();
        let length = Duration::from_secs(15);
        assert_eq!(
            cooldowns.remaining(Cooldown::EnderPearl, length, start),
            None
        );
        cooldowns.use_item(ENDER_PEARL, start);
        assert_eq!(
            cooldowns.remaining(Cooldown::EnderPearl, length, start + Duration::from_secs(5)),
            Some(Duration::from_secs(10))
        );
        assert_eq!(
            cooldowns.remaining(
                Cooldown::EnderPearl,
                length,
                start + Duration::from_millis(14_999)
            ),
            Some(Duration::from_millis(1))
        );
        assert_eq!(
            cooldowns.remaining(Cooldown::EnderPearl, length, start + length),
            None
        );
    }

    #[test]
    fn apples_and_pearls_keep_separate_timers() {
        let start = Instant::now();
        let mut cooldowns = Cooldowns::default();
        cooldowns.use_item(GOLDEN_APPLE, start);
        let four = Duration::from_secs(4);
        let later = start + Duration::from_secs(1);
        assert_eq!(cooldowns.remaining(Cooldown::EnderPearl, four, later), None);
        assert_eq!(
            cooldowns.remaining(Cooldown::GoldenApple, four, later),
            Some(Duration::from_secs(3))
        );
    }

    #[test]
    fn a_zero_length_timer_is_off_and_other_items_start_nothing() {
        let start = Instant::now();
        let mut cooldowns = Cooldowns::default();
        cooldowns.use_item(GOLDEN_APPLE, start);
        cooldowns.use_item(1, start);
        assert_eq!(
            cooldowns.remaining(Cooldown::GoldenApple, Duration::ZERO, start),
            None
        );
        assert_eq!(
            cooldowns.remaining(Cooldown::EnderPearl, Duration::from_secs(15), start),
            None
        );
    }

    #[test]
    fn reset_ends_every_timer() {
        let start = Instant::now();
        let mut cooldowns = Cooldowns::default();
        cooldowns.use_item(ENDER_PEARL, start);
        cooldowns.use_item(GOLDEN_APPLE, start);
        cooldowns.reset();
        let long = Duration::from_secs(60);
        assert_eq!(cooldowns.remaining(Cooldown::EnderPearl, long, start), None);
        assert_eq!(
            cooldowns.remaining(Cooldown::GoldenApple, long, start),
            None
        );
    }

    #[test]
    fn the_length_setting_defaults_to_fifteen_seconds_for_pearls_and_off_for_apples() {
        let config = ModConfig::default();
        assert_eq!(
            length(&config, Cooldown::EnderPearl),
            Duration::from_secs(15)
        );
        assert_eq!(length(&config, Cooldown::GoldenApple), Duration::ZERO);
    }
}
