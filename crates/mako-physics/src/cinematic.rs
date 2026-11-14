#[derive(Debug, Default)]
pub struct CinematicCamera {
    enabled: bool,
    toggle_pending: bool,
    axes: [Axis; 2],
    last_partial: f32,
}

#[derive(Debug, Default)]
struct Axis {
    input_total: f32,
    output_total: f32,
    momentum: f32,
    input_this_tick: f32,
    rate: f32,
}

impl Axis {
    fn tick(&mut self, gain: f32) {
        self.input_total += std::mem::take(&mut self.input_this_tick);
        let target = (self.input_total - self.output_total) * gain;
        self.momentum += (target - self.momentum) * 0.5;
        self.rate = match target {
            x if x > 0.0 => x.min(self.momentum),
            x if x < 0.0 => x.max(self.momentum),
            x => x,
        };
        self.output_total += self.rate;
    }

    // An unfocused frame skips mouse processing, which normally clears pending input while off.
    fn clear_filter(&mut self) {
        *self = Self {
            input_this_tick: self.input_this_tick,
            ..Self::default()
        };
    }
}

impl CinematicCamera {
    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn buffers_motion(&self) -> bool {
        self.enabled || self.toggle_pending
    }

    pub fn queue_toggle(&mut self) {
        self.toggle_pending = !self.toggle_pending;
    }

    pub fn tick(&mut self, sensitivity: f32) {
        self.enabled ^= std::mem::take(&mut self.toggle_pending);
        if self.enabled {
            let gain = 0.05 * mouse_scale(sensitivity);
            for axis in &mut self.axes {
                axis.tick(gain);
            }
            self.last_partial = 0.0;
        } else {
            for axis in &mut self.axes {
                axis.clear_filter();
            }
        }
    }

    pub fn frame(
        &mut self,
        [dx, dy]: [f64; 2],
        sensitivity: f32,
        partial: f32,
        invert: bool,
    ) -> [f32; 2] {
        let scale = mouse_scale(sensitivity);
        if !self.enabled {
            for axis in &mut self.axes {
                axis.input_this_tick = 0.0;
            }
            return [dx as f32 * scale, orient_y(dy as f32 * scale, invert)];
        }

        let elapsed = partial - self.last_partial;
        self.last_partial = partial;
        for (axis, raw) in self.axes.iter_mut().zip([dx, dy]) {
            axis.input_this_tick += raw as f32 * scale;
        }
        [
            self.axes[0].rate * elapsed,
            orient_y(self.axes[1].rate * elapsed, invert),
        ]
    }
}

pub(crate) fn mouse_scale(sensitivity: f32) -> f32 {
    let base = sensitivity * 0.6 + 0.2;
    base * base * base * 8.0
}

fn orient_y(upward: f32, invert: bool) -> f32 {
    if invert { -upward } else { upward }
}
