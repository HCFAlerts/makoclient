use std::time::{Duration, Instant};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Stopwatch {
    kept: Duration,
    since: Option<Instant>,
}

impl Stopwatch {
    pub fn press(&mut self, now: Instant) {
        match self.since.take() {
            Some(since) => self.kept += now.saturating_duration_since(since),
            None if self.kept.is_zero() => self.since = Some(now),
            None => self.kept = Duration::ZERO,
        }
    }

    pub fn elapsed(&self, now: Instant) -> Duration {
        self.kept
            + self
                .since
                .map_or(Duration::ZERO, |since| now.saturating_duration_since(since))
    }

    pub fn is_running(&self) -> bool {
        self.since.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presses_start_stop_and_then_reset() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut watch = Stopwatch::default();
        assert_eq!(watch.elapsed(at(500)), Duration::ZERO);
        watch.press(at(1000));
        assert!(watch.is_running());
        assert_eq!(watch.elapsed(at(3500)), Duration::from_millis(2500));
        watch.press(at(4000));
        assert!(!watch.is_running());
        assert_eq!(watch.elapsed(at(9000)), Duration::from_millis(3000));
        watch.press(at(9000));
        assert_eq!(watch, Stopwatch::default());
        watch.press(at(10_000));
        assert_eq!(watch.elapsed(at(10_250)), Duration::from_millis(250));
    }
}
