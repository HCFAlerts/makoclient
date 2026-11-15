use std::time::{Duration, Instant};

pub struct WorldStart {
    started: Instant,
    opened: Option<Duration>,
    first_frame: Option<Duration>,
}

impl WorldStart {
    pub fn new(started: Instant) -> Self {
        Self {
            started,
            opened: None,
            first_frame: None,
        }
    }

    pub fn opened(&mut self, now: Instant) {
        self.opened = Some(now.saturating_duration_since(self.started));
    }

    pub fn frame(&mut self, now: Instant, terrain_ready: bool) -> bool {
        let elapsed = now.saturating_duration_since(self.started);
        if self.first_frame.is_none() {
            self.first_frame = Some(elapsed);
            log::info!(
                "world start: opened in {:.1} ms, first frame after {:.1} ms",
                ms(self.opened.unwrap_or_default()),
                ms(elapsed),
            );
        }
        if terrain_ready {
            log::info!(
                "world start: terrain around the player ready after {:.1} ms",
                ms(elapsed)
            );
        }
        terrain_ready
    }
}

fn ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_timer_finishes_only_when_the_terrain_is_ready() {
        let start = Instant::now();
        let mut timer = WorldStart::new(start);
        timer.opened(start + Duration::from_millis(5));
        assert!(!timer.frame(start + Duration::from_millis(10), false));
        assert_eq!(timer.first_frame, Some(Duration::from_millis(10)));
        assert!(timer.frame(start + Duration::from_millis(30), true));
        assert_eq!(timer.first_frame, Some(Duration::from_millis(10)));
    }
}
