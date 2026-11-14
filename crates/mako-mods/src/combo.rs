use std::time::{Duration, Instant};

const ATTACK_WINDOW: Duration = Duration::from_secs(1);
const TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Combo {
    count: u32,
    last_hit: Option<Instant>,
    pending: Option<(i32, Instant)>,
}

impl Combo {
    pub fn attack(&mut self, target: i32, now: Instant) {
        self.pending = Some((target, now));
    }

    pub fn hurt(&mut self, id: i32, own: Option<i32>, now: Instant) {
        if own == Some(id) {
            self.reset();
            return;
        }
        let Some((target, at)) = self.pending else {
            return;
        };
        if target != id || now.saturating_duration_since(at) > ATTACK_WINDOW {
            return;
        }
        self.pending = None;
        self.expire(now);
        self.count = self.count.saturating_add(1);
        self.last_hit = Some(now);
    }

    pub fn value(&mut self, now: Instant) -> u32 {
        self.expire(now);
        self.count
    }

    pub fn reset(&mut self) {
        self.count = 0;
        self.last_hit = None;
    }

    fn expire(&mut self, now: Instant) {
        if let Some(last) = self.last_hit
            && now.saturating_duration_since(last) >= TIMEOUT
        {
            self.reset();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consecutive_hits_build_the_combo() {
        let start = Instant::now();
        let mut combo = Combo::default();
        for i in 0..3 {
            let at = start + Duration::from_millis(i * 300);
            combo.attack(7, at);
            combo.hurt(7, Some(1), at + Duration::from_millis(50));
        }
        assert_eq!(combo.value(start + Duration::from_millis(700)), 3);
    }

    #[test]
    fn a_hurt_entity_without_our_attack_is_not_a_hit() {
        let start = Instant::now();
        let mut combo = Combo::default();
        combo.hurt(7, Some(1), start);
        combo.attack(8, start);
        combo.hurt(7, Some(1), start + Duration::from_millis(10));
        assert_eq!(combo.value(start), 0);
        combo.hurt(8, Some(1), start + Duration::from_secs(2));
        assert_eq!(combo.value(start + Duration::from_secs(2)), 0);
        combo.attack(8, start + Duration::from_secs(3));
        combo.hurt(
            8,
            Some(1),
            start + Duration::from_secs(3) + Duration::from_millis(100),
        );
        assert_eq!(combo.value(start + Duration::from_secs(3)), 1);
    }

    #[test]
    fn one_attack_counts_one_hit() {
        let start = Instant::now();
        let mut combo = Combo::default();
        combo.attack(7, start);
        combo.hurt(7, Some(1), start);
        combo.hurt(7, Some(1), start);
        assert_eq!(combo.value(start), 1);
    }

    #[test]
    fn being_hurt_resets_the_combo() {
        let start = Instant::now();
        let mut combo = Combo::default();
        combo.attack(7, start);
        combo.hurt(7, Some(1), start);
        combo.attack(7, start);
        combo.hurt(7, Some(1), start);
        assert_eq!(combo.value(start), 2);
        combo.hurt(1, Some(1), start);
        assert_eq!(combo.value(start), 0);
        combo.attack(7, start);
        combo.hurt(7, Some(1), start);
        assert_eq!(combo.value(start), 1);
    }

    #[test]
    fn two_seconds_without_a_hit_reset_the_combo() {
        let start = Instant::now();
        let mut combo = Combo::default();
        combo.attack(7, start);
        combo.hurt(7, Some(1), start);
        assert_eq!(combo.value(start + Duration::from_millis(1999)), 1);
        assert_eq!(combo.value(start + Duration::from_secs(2)), 0);
        combo.attack(7, start + Duration::from_secs(5));
        combo.hurt(7, Some(1), start + Duration::from_secs(5));
        assert_eq!(combo.value(start + Duration::from_secs(5)), 1);
    }

    #[test]
    fn a_late_hurt_does_not_count() {
        let start = Instant::now();
        let mut combo = Combo::default();
        combo.attack(7, start);
        combo.hurt(7, Some(1), start + Duration::from_millis(1500));
        assert_eq!(combo.value(start), 0);
    }
}
