//! `MAKO_TRACE_TURNS=1`: one log line per frame while the camera turns, for issue #40 ("world sections see-through
//! for a moment while turning the mouse"). Each line says how many sections were drawn, hidden by occlusion culling
//! and outside the view, how many sections still wait for a mesh, and whether culling ran on the GPU. A frame whose
//! drawn count drops sharply against the frames before it is marked `DIP`, so one recording of a turn shows which
//! of the three causes it is: occlusion, meshes still loading, or GPU culling.

use std::collections::VecDeque;

/// Degrees per frame that count as turning.
const TURNING_DEG: f32 = 0.5;
/// Frames still logged after the turn stops, to see the picture settle.
const SETTLE_FRAMES: u32 = 20;
/// Frames the drawn count is compared against.
const WINDOW: usize = 8;
/// A drop of more than this share of the recent average is a dip.
const DIP_SHARE: f32 = 0.2;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    pub yaw: f32,
    pub pitch: f32,
    pub visible: u32,
    pub occluded: u32,
    pub culled: u32,
    pub pending_meshes: usize,
    pub gpu_culling: bool,
}

#[derive(Default)]
pub struct TurnTrace {
    frame: u64,
    last: Option<Sample>,
    settle: u32,
    recent: VecDeque<u32>,
}

impl TurnTrace {
    pub fn from_env() -> Option<Self> {
        std::env::var_os("MAKO_TRACE_TURNS")
            .is_some_and(|v| !v.is_empty() && v != "0")
            .then(Self::default)
    }

    /// Records one frame and returns the log line, if this frame is part of a turn.
    pub fn observe(&mut self, now: Sample) -> Option<String> {
        self.frame += 1;
        let last = self.last.replace(now);
        let (dyaw, dpitch) = last.map_or((0.0, 0.0), |l| {
            (
                wrap_degrees((now.yaw - l.yaw).to_degrees()),
                (now.pitch - l.pitch).to_degrees(),
            )
        });
        let turning = dyaw.abs().max(dpitch.abs()) >= TURNING_DEG;
        let average = (!self.recent.is_empty())
            .then(|| self.recent.iter().map(|&v| v as f32).sum::<f32>() / self.recent.len() as f32);
        self.recent.push_back(now.visible);
        if self.recent.len() > WINDOW {
            self.recent.pop_front();
        }
        if turning {
            self.settle = SETTLE_FRAMES;
        } else if self.settle == 0 {
            return None;
        } else {
            self.settle -= 1;
        }
        let dip =
            average.is_some_and(|avg| avg > 0.0 && (now.visible as f32) < avg * (1.0 - DIP_SHARE));
        Some(format!(
            "turn-trace frame={} dyaw={dyaw:+.2} dpitch={dpitch:+.2} drawn={} occluded={} outside={} pending_meshes={} gpu_cull={}{}",
            self.frame,
            now.visible,
            now.occluded,
            now.culled,
            now.pending_meshes,
            now.gpu_culling,
            if dip { " DIP" } else { "" },
        ))
    }
}

fn wrap_degrees(d: f32) -> f32 {
    (d + 180.0).rem_euclid(360.0) - 180.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(yaw_deg: f32, visible: u32) -> Sample {
        Sample {
            yaw: yaw_deg.to_radians(),
            visible,
            ..Sample::default()
        }
    }

    #[test]
    fn standing_still_logs_nothing() {
        let mut t = TurnTrace::default();
        for _ in 0..30 {
            assert_eq!(t.observe(sample(10.0, 100)), None);
        }
    }

    #[test]
    fn a_turn_logs_until_the_picture_settles() {
        let mut t = TurnTrace::default();
        assert_eq!(t.observe(sample(0.0, 100)), None);
        let line = t.observe(sample(5.0, 100)).unwrap_or_default();
        assert!(
            line.contains("dyaw=+5.00") && line.contains("drawn=100"),
            "{line}"
        );
        let after: Vec<_> = (0..SETTLE_FRAMES + 5)
            .map(|_| t.observe(sample(5.0, 100)))
            .collect();
        assert_eq!(
            after.iter().filter(|l| l.is_some()).count(),
            SETTLE_FRAMES as usize
        );
    }

    #[test]
    fn a_sharp_drop_while_turning_is_marked() {
        let mut t = TurnTrace::default();
        for i in 0..WINDOW {
            t.observe(sample(i as f32 * 3.0, 200));
        }
        let line = t.observe(sample(40.0, 120)).unwrap_or_default();
        assert!(line.ends_with(" DIP"), "{line}");
        let steady = t.observe(sample(43.0, 190)).unwrap_or_default();
        assert!(!steady.ends_with(" DIP"), "{steady}");
    }

    #[test]
    fn yaw_wraps_around_a_full_circle() {
        let mut t = TurnTrace::default();
        t.observe(sample(179.0, 50));
        let line = t.observe(sample(-179.0, 50)).unwrap_or_default();
        assert!(line.contains("dyaw=+2.00"), "{line}");
    }
}
