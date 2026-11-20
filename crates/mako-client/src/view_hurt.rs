use std::f32::consts::PI;

const HURT_TICKS: i32 = 10;
const DEATH_TICKS: i32 = 20;
const HURT_ROLL: f32 = 14.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ViewHurt {
    hurt_time: i32,
    death_time: i32,
}

impl ViewHurt {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn hurt(&mut self) {
        self.hurt_time = HURT_TICKS;
    }

    pub fn tick(&mut self, dead: bool) {
        if self.hurt_time > 0 {
            self.hurt_time -= 1;
        }
        if dead {
            self.death_time = (self.death_time + 1).min(DEATH_TICKS);
        } else {
            self.death_time = 0;
        }
    }

    pub fn death_ticks(&self) -> Option<i32> {
        (self.death_time > 0).then_some(self.death_time)
    }

    pub fn roll(&self, partial: f32) -> f32 {
        roll_degrees(self.hurt_time, self.death_time, partial)
    }
}

pub fn roll_degrees(hurt_time: i32, death_time: i32, partial: f32) -> f32 {
    let mut roll = 0.0;
    if death_time > 0 {
        roll += 40.0 - 8000.0 / (death_time as f32 + partial + 200.0);
    }
    let f = (hurt_time as f32 - partial) / HURT_TICKS as f32;
    if f >= 0.0 {
        roll += -(f.powi(4) * PI).sin() * HURT_ROLL;
    }
    roll
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_view_has_no_roll() {
        assert_eq!(roll_degrees(0, 0, 0.0), 0.0);
        assert_eq!(roll_degrees(0, 0, 0.9), 0.0);
        assert_eq!(ViewHurt::default().roll(0.5), 0.0);
    }

    #[test]
    fn hurt_roll_peaks_inside_the_window_and_fades_out() {
        let start = roll_degrees(10, 0, 0.0);
        assert!(start.abs() < 1e-4, "{start}");
        let mid = roll_degrees(5, 0, 0.0);
        let expected = -(0.5f32.powi(4) * PI).sin() * 14.0;
        assert!((mid - expected).abs() < 1e-5);
        assert!(mid < 0.0);
        let near_end = roll_degrees(1, 0, 0.5);
        assert!(near_end.abs() < mid.abs());
        assert_eq!(roll_degrees(0, 0, 0.5), 0.0);
    }

    #[test]
    fn death_roll_grows_towards_forty_degrees() {
        let first = roll_degrees(0, 1, 0.0);
        assert!((first - (40.0 - 8000.0 / 201.0)).abs() < 1e-4);
        let later = roll_degrees(0, 20, 0.0);
        assert!(later > first);
        assert!(later < 40.0);
    }

    #[test]
    fn ticks_count_down_and_death_counts_up_to_the_cap() {
        let mut view = ViewHurt::default();
        view.hurt();
        for _ in 0..10 {
            view.tick(false);
        }
        assert_eq!(view.roll(0.0), 0.0);
        for _ in 0..30 {
            view.tick(true);
        }
        assert_eq!(view.death_time, DEATH_TICKS);
        view.tick(false);
        assert_eq!(view.death_time, 0);
        view.hurt();
        view.reset();
        assert_eq!(view, ViewHurt::default());
    }
}
