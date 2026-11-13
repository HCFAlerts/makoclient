use std::collections::VecDeque;
use std::time::{Duration, Instant};

const WINDOW: Duration = Duration::from_secs(1);
const MAX_TRACKED: usize = 100;

#[derive(Debug, Default, Clone)]
pub struct ClickRate {
    times: VecDeque<Instant>,
}

impl ClickRate {
    pub fn click(&mut self, now: Instant) {
        self.prune(now);
        if self.times.len() == MAX_TRACKED {
            self.times.pop_front();
        }
        self.times.push_back(now);
    }

    pub fn rate(&mut self, now: Instant) -> usize {
        self.prune(now);
        self.times.len()
    }

    pub fn clear(&mut self) {
        self.times.clear();
    }

    fn prune(&mut self, now: Instant) {
        while let Some(&first) = self.times.front() {
            if now.saturating_duration_since(first) < WINDOW {
                break;
            }
            self.times.pop_front();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_clicks_in_the_last_second() {
        let start = Instant::now();
        let mut rate = ClickRate::default();
        for i in 0..10 {
            rate.click(start + Duration::from_millis(i * 90));
        }
        assert_eq!(rate.rate(start + Duration::from_millis(900)), 10);
        assert_eq!(rate.rate(start + Duration::from_millis(1050)), 9);
        assert_eq!(rate.rate(start + Duration::from_secs(5)), 0);
        for _ in 0..500 {
            rate.click(start + Duration::from_secs(6));
        }
        assert_eq!(rate.rate(start + Duration::from_secs(6)), MAX_TRACKED);
        rate.clear();
        assert_eq!(rate.rate(start + Duration::from_secs(6)), 0);
    }
}
