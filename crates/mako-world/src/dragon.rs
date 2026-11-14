pub const MOB_ENDER_DRAGON: u8 = 63;
const TRAIL_LENGTH: usize = 64;

#[derive(Debug, Clone, PartialEq)]
pub struct DragonTrail {
    samples: [[f64; 2]; TRAIL_LENGTH],
    index: Option<usize>,
}

impl Default for DragonTrail {
    fn default() -> Self {
        Self {
            samples: [[0.0; 2]; TRAIL_LENGTH],
            index: None,
        }
    }
}

pub fn wrap_degrees_f32(angle: f32) -> f32 {
    let mut a = angle % 360.0;
    if a >= 180.0 {
        a -= 360.0;
    }
    if a < -180.0 {
        a += 360.0;
    }
    a
}

impl DragonTrail {
    pub fn record(&mut self, yaw: f32, y: f64) {
        let sample = [f64::from(yaw), y];
        let index = match self.index {
            None => {
                self.samples = [sample; TRAIL_LENGTH];
                0
            }
            Some(i) => (i + 1) % TRAIL_LENGTH,
        };
        self.samples[index] = sample;
        self.index = Some(index);
    }

    pub fn ticks_ago(&self, ticks: usize) -> [f64; 2] {
        let index = self.index.unwrap_or(0);
        self.samples[(index + TRAIL_LENGTH - ticks % TRAIL_LENGTH) % TRAIL_LENGTH]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_sample_fills_the_whole_trail() {
        let mut trail = DragonTrail::default();
        trail.record(10.0, 70.0);
        assert_eq!(trail.ticks_ago(0), [10.0, 70.0]);
        assert_eq!(trail.ticks_ago(63), [10.0, 70.0]);
        trail.record(20.0, 71.0);
        assert_eq!(trail.ticks_ago(0), [20.0, 71.0]);
        assert_eq!(trail.ticks_ago(1), [10.0, 70.0]);
        for i in 0..70 {
            trail.record(i as f32, f64::from(i));
        }
        assert_eq!(trail.ticks_ago(5), [64.0, 64.0]);
    }

    #[test]
    fn yaw_wraps_into_minus_one_eighty_to_one_eighty() {
        assert_eq!(wrap_degrees_f32(190.0), -170.0);
        assert_eq!(wrap_degrees_f32(-540.0), -180.0);
        assert_eq!(wrap_degrees_f32(180.0), -180.0);
    }
}
