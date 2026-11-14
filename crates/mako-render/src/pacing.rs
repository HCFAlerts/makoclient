use std::collections::VecDeque;
use std::time::{Duration, Instant};

const PRESENTS_PER_REFRESH: u32 = 16;
const MIN_INTERVAL: Duration = Duration::from_millis(1);
const DEFAULT_REFRESH_MILLIHERTZ: u32 = 60_000;

pub const MAX_FRAMES_IN_FLIGHT: usize = 3;

fn present_interval(refresh_millihertz: Option<u32>) -> Duration {
    let millihertz = refresh_millihertz
        .filter(|&rate| rate > 0)
        .unwrap_or(DEFAULT_REFRESH_MILLIHERTZ);
    let period = Duration::from_secs_f64(1000.0 / f64::from(millihertz));
    (period / PRESENTS_PER_REFRESH)
        .max(MIN_INTERVAL)
        .min(period / 2)
}

pub struct PresentPacer {
    interval: Duration,
    last: Option<Instant>,
}

impl PresentPacer {
    pub fn new(refresh_millihertz: Option<u32>) -> Self {
        Self {
            interval: present_interval(refresh_millihertz),
            last: None,
        }
    }

    pub fn interval(&self) -> Duration {
        self.interval
    }

    pub fn due(&self, now: Instant) -> bool {
        self.last
            .is_none_or(|last| now.saturating_duration_since(last) >= self.interval)
    }

    pub fn presented(&mut self, now: Instant) {
        self.last = Some(now);
    }
}

pub struct InFlight<T> {
    queue: VecDeque<T>,
    limit: usize,
}

impl<T> InFlight<T> {
    pub fn new(limit: usize) -> Self {
        Self {
            queue: VecDeque::with_capacity(limit + 1),
            limit,
        }
    }

    pub fn push(&mut self, item: T) -> Option<T> {
        self.queue.push_back(item);
        if self.queue.len() > self.limit {
            self.queue.pop_front()
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn micros(interval: Duration) -> u128 {
        interval.as_micros()
    }

    #[test]
    fn interval_is_a_sixteenth_of_the_refresh_period() {
        assert_eq!(micros(present_interval(Some(60_000))), 1_041);
        assert_eq!(micros(present_interval(Some(30_000))), 2_083);
    }

    #[test]
    fn interval_never_drops_below_one_millisecond_on_fast_displays() {
        assert_eq!(micros(present_interval(Some(144_000))), 1_000);
        assert_eq!(micros(present_interval(Some(240_000))), 1_000);
    }

    #[test]
    fn interval_stays_below_half_a_refresh_on_very_fast_displays() {
        let interval = present_interval(Some(2_400_000));
        assert!(interval < Duration::from_micros(210));
        assert!(interval > Duration::from_micros(200));
    }

    #[test]
    fn unknown_or_zero_refresh_rates_assume_sixty_hertz() {
        let sixty = present_interval(Some(60_000));
        assert_eq!(present_interval(None), sixty);
        assert_eq!(present_interval(Some(0)), sixty);
    }

    #[test]
    fn pacer_presents_first_then_waits_for_the_interval() {
        let mut pacer = PresentPacer::new(Some(60_000));
        let start = Instant::now();
        assert!(pacer.due(start));
        pacer.presented(start);
        assert!(!pacer.due(start));
        assert!(!pacer.due(start + Duration::from_micros(1_000)));
        assert!(pacer.due(start + Duration::from_micros(1_050)));
    }

    #[test]
    fn pacer_ignores_a_clock_that_runs_backwards() {
        let mut pacer = PresentPacer::new(Some(60_000));
        let start = Instant::now() + Duration::from_secs(1);
        pacer.presented(start);
        assert!(!pacer.due(start - Duration::from_millis(500)));
    }

    #[test]
    fn in_flight_returns_the_oldest_item_once_over_the_limit() {
        let mut frames = InFlight::new(3);
        assert_eq!(frames.push(1), None);
        assert_eq!(frames.push(2), None);
        assert_eq!(frames.push(3), None);
        assert_eq!(frames.push(4), Some(1));
        assert_eq!(frames.push(5), Some(2));
    }
}
