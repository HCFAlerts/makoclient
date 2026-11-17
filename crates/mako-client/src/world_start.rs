use std::time::{Duration, Instant};

pub const NEAR_RADII: [i32; 2] = [8, 12];

#[derive(Debug, Clone, Copy)]
pub struct Report {
    pub near: [(i32, Option<Duration>); 2],
    pub terrain: Option<Duration>,
}

pub struct WorldStart {
    started: Instant,
    opened: Option<Duration>,
    first_frame: Option<Duration>,
    near: [(i32, Option<Duration>); 2],
    terrain: Option<Duration>,
}

impl WorldStart {
    pub fn new(started: Instant) -> Self {
        Self {
            started,
            opened: None,
            first_frame: None,
            near: NEAR_RADII.map(|radius| (radius, None)),
            terrain: None,
        }
    }

    pub fn opened(&mut self, now: Instant) {
        self.opened = Some(now.saturating_duration_since(self.started));
    }

    pub fn finished(&self) -> bool {
        self.terrain.is_some()
    }

    pub fn next_near(&self) -> Option<i32> {
        self.near
            .iter()
            .find(|(_, at)| at.is_none())
            .map(|&(radius, _)| radius)
    }

    pub fn near_ready(&mut self, now: Instant) {
        let elapsed = now.saturating_duration_since(self.started);
        if let Some(slot) = self.near.iter_mut().find(|(_, at)| at.is_none()) {
            slot.1 = Some(elapsed);
            log::info!(
                "world start: chunks within {} of the player meshed and uploaded after {:.1} ms",
                slot.0,
                ms(elapsed)
            );
        }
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
        if terrain_ready && self.terrain.is_none() {
            self.terrain = Some(elapsed);
            log::info!(
                "world start: terrain around the player ready after {:.1} ms",
                ms(elapsed)
            );
        }
        self.finished()
    }

    pub fn report(&self) -> Report {
        Report {
            near: self.near,
            terrain: self.terrain,
        }
    }
}

pub fn ms(duration: Duration) -> f64 {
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
        assert_eq!(timer.report().terrain, Some(Duration::from_millis(30)));
    }

    #[test]
    fn near_squares_are_timed_smallest_first() {
        let start = Instant::now();
        let mut timer = WorldStart::new(start);
        assert_eq!(timer.next_near(), Some(8));
        timer.near_ready(start + Duration::from_millis(400));
        assert_eq!(timer.next_near(), Some(12));
        timer.near_ready(start + Duration::from_millis(700));
        assert_eq!(timer.next_near(), None);
        let report = timer.report();
        assert_eq!(report.near[0], (8, Some(Duration::from_millis(400))));
        assert_eq!(report.near[1], (12, Some(Duration::from_millis(700))));
        assert!(!timer.finished());
    }
}
