use std::collections::VecDeque;
use std::time::{Duration, Instant};

const PRESENTS_PER_REFRESH: u32 = 32;
const WINDOWED_MIN_INTERVAL: Duration = if cfg!(windows) {
    Duration::from_millis(1)
} else {
    Duration::from_micros(500)
};
const FULLSCREEN_MIN_INTERVAL: Duration = Duration::from_micros(500);
const DEFAULT_REFRESH_MILLIHERTZ: u32 = 60_000;
const PRESENT_SPIN: Duration = Duration::from_micros(300);

pub const MAX_FRAMES_IN_FLIGHT: usize = 3;
pub const LOW_LATENCY_FRAMES_IN_FLIGHT: usize = 1;

pub fn frames_in_flight(low_latency: bool) -> usize {
    if low_latency {
        LOW_LATENCY_FRAMES_IN_FLIGHT
    } else {
        MAX_FRAMES_IN_FLIGHT
    }
}

fn present_interval(refresh_millihertz: Option<u32>, fullscreen: bool) -> Duration {
    let millihertz = refresh_millihertz
        .filter(|&rate| rate > 0)
        .unwrap_or(DEFAULT_REFRESH_MILLIHERTZ);
    let period = Duration::from_secs_f64(1000.0 / f64::from(millihertz));
    let min = if fullscreen {
        FULLSCREEN_MIN_INTERVAL
    } else {
        WINDOWED_MIN_INTERVAL
    };
    (period / PRESENTS_PER_REFRESH).max(min).min(period / 2)
}

pub struct PresentPacer {
    interval: Duration,
    last: Option<Instant>,
    began: Option<Instant>,
    work: Option<Duration>,
    prep: Option<Duration>,
}

fn average(old: Option<Duration>, sample: Duration) -> Duration {
    old.map_or(sample, |old| (old * 7 + sample) / 8)
}

impl PresentPacer {
    pub fn new(refresh_millihertz: Option<u32>, fullscreen: bool) -> Self {
        Self::with_interval(present_interval(refresh_millihertz, fullscreen))
    }

    fn with_interval(interval: Duration) -> Self {
        Self {
            interval,
            last: None,
            began: None,
            work: None,
            prep: None,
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

    pub fn reached(&mut self, now: Instant) {
        if let Some(began) = self.began {
            self.prep = Some(average(self.prep, now.saturating_duration_since(began)));
        }
    }

    pub fn spin_until(&self, now: Instant) -> Option<Instant> {
        let due = self.last? + self.interval;
        let wait = due.checked_duration_since(now)?;
        (!wait.is_zero() && wait <= PRESENT_SPIN.min(self.interval / 2)).then_some(due)
    }

    pub fn hold(&mut self, now: Instant) -> Option<Instant> {
        if let Some(began) = self.began.take() {
            self.work = Some(average(self.work, now.saturating_duration_since(began)));
        }
        let prep = self.prep.unwrap_or_default();
        let start = self
            .last
            .map(|last| last + self.interval)
            .map(|due| due.checked_sub(prep).unwrap_or(due));
        let slack = start.and_then(|start| start.checked_duration_since(now));
        match (start, slack, self.work) {
            (Some(start), Some(slack), Some(work)) if !slack.is_zero() && slack < work => {
                Some(start)
            }
            _ => {
                self.began = Some(now);
                None
            }
        }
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
    fn interval_is_a_thirty_second_of_the_refresh_period_on_slow_displays() {
        assert_eq!(micros(present_interval(Some(30_000), false)), 1_041);
        assert_eq!(micros(present_interval(Some(60_000), true)), 520);
    }

    #[test]
    fn windowed_interval_never_drops_below_the_window_minimum() {
        let min = WINDOWED_MIN_INTERVAL.as_micros();
        assert_eq!(micros(present_interval(Some(144_000), false)), min);
        assert_eq!(micros(present_interval(Some(240_000), false)), min);
        assert!(micros(present_interval(Some(60_000), false)) >= min);
    }

    #[test]
    fn fullscreen_interval_never_drops_below_half_a_millisecond() {
        assert_eq!(micros(present_interval(Some(144_000), true)), 500);
        assert_eq!(micros(present_interval(Some(240_000), true)), 500);
    }

    #[test]
    fn interval_stays_below_half_a_refresh_on_very_fast_displays() {
        let interval = present_interval(Some(2_400_000), false);
        assert!(interval < Duration::from_micros(210));
        assert!(interval > Duration::from_micros(200));
    }

    #[test]
    fn unknown_or_zero_refresh_rates_assume_sixty_hertz() {
        let sixty = present_interval(Some(60_000), true);
        assert_eq!(present_interval(None, true), sixty);
        assert_eq!(present_interval(Some(0), true), sixty);
    }

    #[test]
    fn pacer_presents_first_then_waits_for_the_interval() {
        let mut pacer = PresentPacer::with_interval(Duration::from_millis(1));
        let start = Instant::now();
        assert!(pacer.due(start));
        pacer.presented(start);
        assert!(!pacer.due(start));
        assert!(!pacer.due(start + Duration::from_micros(999)));
        assert!(pacer.due(start + Duration::from_micros(1_000)));
    }

    #[test]
    fn pacer_ignores_a_clock_that_runs_backwards() {
        let mut pacer = PresentPacer::with_interval(us(1_000));
        let start = Instant::now() + Duration::from_secs(1);
        pacer.presented(start);
        assert!(!pacer.due(start - Duration::from_millis(500)));
    }

    fn us(micros: u64) -> Duration {
        Duration::from_micros(micros)
    }

    #[test]
    fn pacer_holds_a_frame_that_would_finish_after_the_present_is_due() {
        let mut pacer = PresentPacer::with_interval(us(1_000));
        let start = Instant::now();
        assert_eq!(pacer.hold(start), None);
        pacer.presented(start);
        assert_eq!(pacer.hold(start + us(800)), Some(start + us(1_000)));
        assert_eq!(pacer.hold(start + us(900)), Some(start + us(1_000)));
        assert_eq!(pacer.hold(start + us(1_000)), None);
    }

    #[test]
    fn pacer_draws_hidden_frames_while_one_fits_before_the_present() {
        let mut pacer = PresentPacer::with_interval(us(1_000));
        let start = Instant::now();
        assert_eq!(pacer.hold(start), None);
        pacer.presented(start);
        assert_eq!(pacer.hold(start + us(200)), None);
        assert_eq!(pacer.hold(start + us(400)), None);
        assert_eq!(pacer.hold(start + us(600)), None);
        assert_eq!(pacer.hold(start + us(800)), None);
        assert_eq!(pacer.hold(start + us(900)), Some(start + us(1_000)));
    }

    #[test]
    fn pacer_starts_early_by_the_preparation_time() {
        let mut pacer = PresentPacer::with_interval(us(1_000));
        let start = Instant::now();
        assert_eq!(pacer.hold(start), None);
        pacer.reached(start + us(400));
        pacer.presented(start + us(400));
        assert_eq!(pacer.hold(start + us(900)), Some(start + us(1_000)));
        assert_eq!(pacer.hold(start + us(1_000)), None);
        pacer.reached(start + us(1_400));
        assert!(pacer.due(start + us(1_400)));
    }

    #[test]
    fn pacer_spins_only_for_the_last_moment_before_the_present() {
        let mut pacer = PresentPacer::with_interval(us(1_000));
        let start = Instant::now();
        pacer.presented(start);
        assert_eq!(pacer.spin_until(start + us(500)), None);
        assert_eq!(pacer.spin_until(start + us(800)), Some(start + us(1_000)));
        assert_eq!(pacer.spin_until(start + us(1_000)), None);
    }

    #[test]
    fn pacer_never_holds_slow_frames() {
        let mut pacer = PresentPacer::with_interval(us(1_000));
        let start = Instant::now();
        assert_eq!(pacer.hold(start), None);
        pacer.presented(start);
        assert_eq!(pacer.hold(start + us(1_600)), None);
        pacer.presented(start + us(1_600));
        assert_eq!(pacer.hold(start + us(3_200)), None);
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
