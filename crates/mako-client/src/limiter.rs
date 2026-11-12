use std::time::{Duration, Instant};

#[derive(Debug, Default)]
pub struct FrameLimiter {
    next: Option<Instant>,
}

impl FrameLimiter {
    pub fn wait_until(&mut self, now: Instant, fps: Option<u32>) -> Option<Instant> {
        let Some(fps) = fps.filter(|f| *f > 0) else {
            self.next = None;
            return None;
        };
        let interval = Duration::from_secs(1) / fps;
        match self.next {
            Some(next) if now < next => Some(next),
            Some(next) if now.saturating_duration_since(next) < interval => {
                self.next = Some(next + interval);
                None
            }
            _ => {
                self.next = Some(now + interval);
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlimited_never_waits() {
        let mut limiter = FrameLimiter::default();
        let now = Instant::now();
        assert_eq!(limiter.wait_until(now, None), None);
        assert_eq!(limiter.wait_until(now, None), None);
        assert_eq!(limiter.wait_until(now, Some(0)), None);
    }

    #[test]
    fn limited_frames_are_spaced_by_the_interval() {
        let mut limiter = FrameLimiter::default();
        let start = Instant::now();
        let step = Duration::from_millis(100);
        assert_eq!(limiter.wait_until(start, Some(10)), None);
        assert_eq!(limiter.wait_until(start, Some(10)), Some(start + step));
        let late = start + step + Duration::from_millis(3);
        assert_eq!(limiter.wait_until(late, Some(10)), None);
        assert_eq!(limiter.wait_until(late, Some(10)), Some(start + step * 2));
        let stalled = start + step * 10;
        assert_eq!(limiter.wait_until(stalled, Some(10)), None);
        assert_eq!(limiter.wait_until(stalled, Some(10)), Some(stalled + step));
    }

    #[test]
    fn frame_count_over_a_second_matches_the_limit() {
        let mut limiter = FrameLimiter::default();
        let start = Instant::now();
        let mut drawn = 0;
        for ms in 0..1000u64 {
            if limiter
                .wait_until(start + Duration::from_millis(ms), Some(60))
                .is_none()
            {
                drawn += 1;
            }
        }
        assert!((59..=61).contains(&drawn), "{drawn}");
    }
}
