use winit::event::MouseScrollDelta;

const RATE: f32 = 14.0;
const SETTLE: f32 = 0.05;
const MAX_STEP: f32 = 0.25;
pub const PIXELS_PER_LINE: f32 = 40.0;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SmoothScroll {
    offset: f32,
    target: f32,
    max: f32,
}

impl SmoothScroll {
    pub fn offset(&self) -> f32 {
        self.offset
    }

    pub fn max(&self) -> f32 {
        self.max
    }

    pub fn set_max(&mut self, max: f32) {
        self.max = if max.is_finite() { max.max(0.0) } else { 0.0 };
        self.target = self.target.clamp(0.0, self.max);
        self.offset = self.offset.clamp(0.0, self.max);
    }

    pub fn by(&mut self, delta: f32) {
        if delta.is_finite() {
            self.target = (self.target + delta).clamp(0.0, self.max);
        }
    }

    pub fn reveal(&mut self, start: f32, end: f32, view: f32) {
        if start < self.target {
            self.target = start.clamp(0.0, self.max);
        } else if end > self.target + view {
            self.target = (end - view).clamp(0.0, self.max);
        }
    }

    pub fn reset(&mut self) {
        self.offset = 0.0;
        self.target = 0.0;
    }

    pub fn finish(&mut self) {
        self.offset = self.target;
    }

    pub fn step(&mut self, seconds: f32) {
        let seconds = if seconds.is_finite() {
            seconds.clamp(0.0, MAX_STEP)
        } else {
            0.0
        };
        let rest = (self.target - self.offset) * (-RATE * seconds).exp();
        self.offset = if rest.abs() < SETTLE {
            self.target
        } else {
            self.target - rest
        };
    }
}

pub fn wheel_lines(delta: MouseScrollDelta) -> f32 {
    match delta {
        MouseScrollDelta::LineDelta(_, y) => y,
        MouseScrollDelta::PixelDelta(p) => p.y as f32 / PIXELS_PER_LINE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::dpi::PhysicalPosition;

    fn run(fps: u32, seconds: f32) -> SmoothScroll {
        let mut scroll = SmoothScroll::default();
        scroll.set_max(500.0);
        scroll.by(200.0);
        let frames = (seconds * fps as f32).round() as u32;
        for _ in 0..frames {
            scroll.step(1.0 / fps as f32);
        }
        scroll
    }

    #[test]
    fn easing_converges_to_the_target() {
        let scroll = run(60, 1.0);
        assert_eq!(scroll.offset(), 200.0);
        let mut later = scroll;
        later.step(1.0 / 60.0);
        assert_eq!(later, scroll);
        let early = run(60, 0.05);
        assert!(early.offset() > 0.0 && early.offset() < 200.0);
    }

    #[test]
    fn easing_is_frame_rate_independent() {
        for seconds in [0.1, 0.2, 0.5] {
            let slow = run(30, seconds).offset();
            let fast = run(240, seconds).offset();
            assert!((slow - fast).abs() < 0.01, "{seconds}: {slow} vs {fast}");
        }
    }

    fn target(mut scroll: SmoothScroll) -> f32 {
        scroll.finish();
        scroll.offset()
    }

    #[test]
    fn target_stays_inside_the_content() {
        let mut scroll = SmoothScroll::default();
        scroll.set_max(100.0);
        scroll.by(-50.0);
        assert_eq!(target(scroll), 0.0);
        scroll.by(400.0);
        assert_eq!(target(scroll), 100.0);
        scroll.set_max(40.0);
        assert_eq!(target(scroll), 40.0);
        scroll.by(f32::NAN);
        assert_eq!(target(scroll), 40.0);
        scroll.reveal(10.0, 20.0, 15.0);
        assert_eq!(target(scroll), 10.0);
        scroll.reveal(30.0, 38.0, 15.0);
        assert_eq!(target(scroll), 23.0);
    }

    #[test]
    fn line_and_pixel_deltas_both_count() {
        assert_eq!(wheel_lines(MouseScrollDelta::LineDelta(0.0, -1.0)), -1.0);
        assert_eq!(wheel_lines(MouseScrollDelta::LineDelta(0.0, 0.25)), 0.25);
        let pixels = MouseScrollDelta::PixelDelta(PhysicalPosition::new(0.0, 20.0));
        assert_eq!(wheel_lines(pixels), 0.5);
    }
}
