use std::time::{Duration, Instant};

const MENU_FPS: u32 = 30;

pub fn effective_limit(option: Option<u32>, menu_without_world: bool) -> Option<u32> {
    if menu_without_world {
        Some(MENU_FPS)
    } else {
        option
    }
}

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
    fn menus_without_a_world_are_capped_to_thirty_like_vanilla() {
        assert_eq!(effective_limit(None, true), Some(30));
        assert_eq!(effective_limit(Some(10), true), Some(30));
        assert_eq!(effective_limit(Some(240), true), Some(30));
        assert_eq!(effective_limit(None, false), None);
        assert_eq!(effective_limit(Some(60), false), Some(60));
    }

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
