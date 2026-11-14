pub const DAY_LENGTH: u64 = 24_000;
pub const DAWN: u64 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TickClock {
    ticks: u64,
    paused: bool,
}

impl Default for TickClock {
    fn default() -> Self {
        Self {
            ticks: DAWN,
            paused: false,
        }
    }
}

impl TickClock {
    pub fn tick(&mut self) {
        if !self.paused {
            self.ticks += 1;
        }
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    pub fn time_of_day(&self) -> u64 {
        self.ticks % DAY_LENGTH
    }

    pub fn day(&self) -> u64 {
        self.ticks / DAY_LENGTH
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_tick_is_one_time_unit_and_a_day_wraps_at_24000() {
        let mut clock = TickClock::default();
        assert_eq!(clock.time_of_day(), 0);
        for _ in 0..23_999 {
            clock.tick();
        }
        assert_eq!(clock.time_of_day(), 23_999);
        assert_eq!(clock.day(), 0);
        clock.tick();
        assert_eq!(clock.time_of_day(), 0);
        assert_eq!(clock.day(), 1);
    }

    #[test]
    fn a_paused_clock_stands_still_and_resumes_where_it_stopped() {
        let mut clock = TickClock::default();
        for _ in 0..100 {
            clock.tick();
        }
        clock.set_paused(true);
        for _ in 0..500 {
            clock.tick();
        }
        assert_eq!(clock.time_of_day(), 100);
        clock.set_paused(false);
        clock.tick();
        assert_eq!(clock.time_of_day(), 101);
    }
}
