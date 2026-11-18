use std::time::{Duration, Instant};

pub const NEAR_RADII: [i32; 2] = [8, 12];
pub const FAR_COVERAGE: f32 = 0.95;
const FRAME_TIMES: usize = 4096;
const FRONT_CHECK_EVERY: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoadFrames {
    pub frames: usize,
    pub median: Duration,
    pub p99: Duration,
    pub worst: Duration,
}

impl LoadFrames {
    fn from_times(times: &mut [Duration]) -> Option<Self> {
        let last = times.len().checked_sub(1)?;
        times.sort_unstable();
        let at = |quantile: f64| times[(last as f64 * quantile).round() as usize];
        Some(Self {
            frames: times.len(),
            median: at(0.5),
            p99: at(0.99),
            worst: times[last],
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Report {
    pub near: [(i32, Option<Duration>); 2],
    pub front: Option<Duration>,
    pub terrain: Option<Duration>,
    pub load: Option<LoadFrames>,
    pub far_covered: Option<Duration>,
    pub far_settled: Option<Duration>,
}

pub struct WorldStart {
    started: Instant,
    opened: Option<Duration>,
    first_frame: Option<Duration>,
    near: [(i32, Option<Duration>); 2],
    front: Option<Duration>,
    front_checked: Option<Instant>,
    terrain: Option<Duration>,
    last_frame: Option<Instant>,
    frame_times: Vec<Duration>,
    load: Option<LoadFrames>,
    far_active: bool,
    far_covered: Option<Duration>,
    far_settled: Option<Duration>,
}

impl WorldStart {
    pub fn new(started: Instant) -> Self {
        Self {
            started,
            opened: None,
            first_frame: None,
            near: NEAR_RADII.map(|radius| (radius, None)),
            front: None,
            front_checked: None,
            terrain: None,
            last_frame: None,
            frame_times: Vec::with_capacity(FRAME_TIMES),
            load: None,
            far_active: false,
            far_covered: None,
            far_settled: None,
        }
    }

    pub fn opened(&mut self, now: Instant) {
        self.opened = Some(now.saturating_duration_since(self.started));
    }

    pub fn finished(&self) -> bool {
        self.terrain.is_some() && (!self.far_active || self.far_settled.is_some())
    }

    pub fn far_frame(&mut self, now: Instant, coverage: f32, settled: bool) {
        self.far_active = true;
        let elapsed = now.saturating_duration_since(self.started);
        if self.far_covered.is_none() && (coverage >= FAR_COVERAGE || settled) {
            self.far_covered = Some(elapsed);
            log::info!(
                "world start: {:.0} % of the far terrain in view drawn after {:.1} ms",
                FAR_COVERAGE * 100.0,
                ms(elapsed)
            );
        }
        if self.far_settled.is_none() && settled {
            self.far_settled = Some(elapsed);
            log::info!(
                "world start: far terrain built and uploaded after {:.1} ms",
                ms(elapsed)
            );
        }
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
        if self.next_near().is_none() && self.load.is_none() {
            self.load = LoadFrames::from_times(&mut self.frame_times);
            self.frame_times = Vec::new();
            if let Some(load) = self.load {
                log::info!(
                    "world start: {} frames until chunks within {} were ready, median {:.1} ms, 99th percentile {:.1} ms, worst {:.1} ms",
                    load.frames,
                    NEAR_RADII[NEAR_RADII.len() - 1],
                    ms(load.median),
                    ms(load.p99),
                    ms(load.worst),
                );
            }
        }
    }

    pub fn front_pending(&self) -> bool {
        self.front.is_none()
    }

    pub fn front_due(&mut self, now: Instant) -> bool {
        let due = self
            .front_checked
            .is_none_or(|at| now.saturating_duration_since(at) >= FRONT_CHECK_EVERY);
        if due {
            self.front_checked = Some(now);
        }
        due
    }

    pub fn front_ready(&mut self, now: Instant) {
        let elapsed = now.saturating_duration_since(self.started);
        self.front = Some(elapsed);
        log::info!(
            "world start: chunks in front of the camera meshed and uploaded after {:.1} ms",
            ms(elapsed)
        );
    }

    pub fn frame(&mut self, now: Instant, terrain_ready: bool) -> bool {
        let elapsed = now.saturating_duration_since(self.started);
        if self.next_near().is_some()
            && let Some(last) = self.last_frame.replace(now)
        {
            self.frame_times.push(now.saturating_duration_since(last));
        }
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
            self.front.get_or_insert(elapsed);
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
            front: self.front,
            terrain: self.terrain,
            load: self.load,
            far_covered: self.far_covered,
            far_settled: self.far_settled,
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
    fn far_terrain_keeps_the_timer_running_until_it_settles() {
        let start = Instant::now();
        let mut timer = WorldStart::new(start);
        timer.far_frame(start + Duration::from_millis(100), 0.5, false);
        assert!(!timer.frame(start + Duration::from_millis(200), true));
        timer.far_frame(start + Duration::from_millis(300), 0.96, false);
        assert!(!timer.finished());
        timer.far_frame(start + Duration::from_millis(400), 1.0, true);
        timer.far_frame(start + Duration::from_millis(500), 1.0, true);
        assert!(timer.finished());
        let report = timer.report();
        assert_eq!(report.far_covered, Some(Duration::from_millis(300)));
        assert_eq!(report.far_settled, Some(Duration::from_millis(400)));
        let mut quick = WorldStart::new(start);
        quick.far_frame(start + Duration::from_millis(50), 0.1, true);
        assert_eq!(quick.report().far_covered, Some(Duration::from_millis(50)));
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

    #[test]
    fn frames_until_the_last_near_square_are_summarised() {
        let start = Instant::now();
        let mut timer = WorldStart::new(start);
        for at in [0, 10, 20, 50, 60] {
            timer.frame(start + Duration::from_millis(at), false);
        }
        timer.near_ready(start + Duration::from_millis(60));
        assert_eq!(timer.report().load, None);
        timer.near_ready(start + Duration::from_millis(60));
        timer.frame(start + Duration::from_millis(500), false);
        let load = timer
            .report()
            .load
            .unwrap_or_else(|| panic!("no load frames"));
        assert_eq!(load.frames, 4);
        assert_eq!(load.median, Duration::from_millis(10));
        assert_eq!(load.worst, Duration::from_millis(30));
    }
}
