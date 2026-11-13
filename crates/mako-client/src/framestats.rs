use std::time::{Duration, Instant};

pub const PHASES: [&str; 12] = [
    "sim+net",
    "hud prep",
    "ui build",
    "skins+mesh",
    "r.acquire",
    "r.prepare",
    "r.encode",
    "r.submit",
    "r.present",
    "r.wait",
    "title",
    "loop gap",
];

pub const LOOP_GAP: usize = 11;

const DEFAULT_SECONDS: u64 = 15;
const DEFAULT_WARMUP_SECONDS: u64 = 4;
const RESERVED_FRAMES: usize = 1 << 18;

pub struct FrameStats {
    phases: Vec<Vec<f32>>,
    intervals: Vec<f32>,
    started: Instant,
    last_begin: Option<Instant>,
    last_end: Option<Instant>,
    warmup: Duration,
    run: Duration,
    recording: bool,
    presented_start: Option<u64>,
    presented_end: u64,
    pub auto_demo: bool,
    pub no_hud: bool,
    pub fullscreen: bool,
    pub window: Option<(u32, u32)>,
}

impl FrameStats {
    pub fn from_env() -> Option<Self> {
        std::env::var_os("MAKO_FRAME_STATS")?;
        let seconds = |key: &str, default: u64| {
            Duration::from_secs(
                std::env::var(key)
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(default),
            )
        };
        let flag = |key: &str| std::env::var_os(key).is_some();
        let window = std::env::var("MAKO_FRAME_STATS_WINDOW").ok().and_then(|v| {
            let (w, h) = v.split_once('x')?;
            Some((w.parse().ok()?, h.parse().ok()?))
        });
        Some(Self {
            phases: PHASES
                .iter()
                .map(|_| Vec::with_capacity(RESERVED_FRAMES))
                .collect(),
            intervals: Vec::with_capacity(RESERVED_FRAMES),
            started: Instant::now(),
            last_begin: None,
            last_end: None,
            warmup: seconds("MAKO_FRAME_STATS_WARMUP", DEFAULT_WARMUP_SECONDS),
            run: seconds("MAKO_FRAME_STATS_SECONDS", DEFAULT_SECONDS),
            recording: false,
            presented_start: None,
            presented_end: 0,
            auto_demo: flag("MAKO_FRAME_STATS_DEMO"),
            no_hud: flag("MAKO_FRAME_STATS_NOHUD"),
            fullscreen: flag("MAKO_FRAME_STATS_FULLSCREEN"),
            window,
        })
    }

    pub fn begin(&mut self, now: Instant) {
        let was_recording = self.recording;
        self.recording = now.duration_since(self.started) >= self.warmup;
        if was_recording {
            if let Some(last) = self.last_begin {
                self.intervals
                    .push(now.saturating_duration_since(last).as_secs_f32() * 1000.0);
            }
            if let Some(end) = self.last_end {
                self.phase(LOOP_GAP, now.saturating_duration_since(end));
            }
        }
        self.last_begin = Some(now);
    }

    pub fn phase(&mut self, index: usize, d: Duration) {
        if self.recording {
            self.phases[index].push(d.as_secs_f32() * 1000.0);
        }
    }

    pub fn end(&mut self, now: Instant, presented: u64) -> bool {
        self.last_end = Some(now);
        if self.recording {
            self.presented_start.get_or_insert(presented);
            self.presented_end = presented;
        }
        if now.duration_since(self.started) < self.warmup + self.run {
            return false;
        }
        self.report();
        true
    }

    fn report(&mut self) {
        let frames = self.intervals.len();
        if frames == 0 {
            eprintln!("frame stats: no frames recorded");
            return;
        }
        let total: f64 = self.intervals.iter().map(|&ms| f64::from(ms)).sum();
        self.intervals.sort_by(|a, b| b.total_cmp(a));
        let worst = &self.intervals[..frames.div_ceil(100)];
        let worst_total: f64 = worst.iter().map(|&ms| f64::from(ms)).sum();
        eprintln!(
            "frame stats: {frames} frames in {:.2} s, avg {:.0} fps ({:.4} ms), 1% low {:.0} fps, worst frame {:.3} ms",
            total / 1000.0,
            frames as f64 * 1000.0 / total,
            total / frames as f64,
            worst.len() as f64 * 1000.0 / worst_total,
            self.intervals[0],
        );
        let presented = self.presented_end - self.presented_start.unwrap_or(self.presented_end);
        eprintln!(
            "drawn {frames} frames, presented {presented} frames ({:.0} per s), the rest are drawn but not shown",
            presented as f64 * 1000.0 / total,
        );
        eprintln!(
            "{:<12} {:>9} {:>9} {:>9} {:>7}",
            "phase", "mean ms", "p50 ms", "p99 ms", "share"
        );
        for (name, samples) in PHASES.iter().zip(&mut self.phases) {
            if samples.is_empty() {
                continue;
            }
            samples.sort_by(f32::total_cmp);
            let at = |q: f64| samples[((samples.len() - 1) as f64 * q) as usize];
            let sum: f64 = samples.iter().map(|&ms| f64::from(ms)).sum();
            eprintln!(
                "{:<12} {:>9.4} {:>9.4} {:>9.4} {:>6.1}%",
                name,
                sum / samples.len() as f64,
                at(0.5),
                at(0.99),
                sum * 100.0 / total,
            );
        }
    }
}
