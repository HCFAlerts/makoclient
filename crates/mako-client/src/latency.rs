use std::collections::VecDeque;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use mako_render::{Presented, RenderTimings};

use crate::framelog::env_number;

const EXPECTED_PRESENTS_PER_SECOND: usize = 2000;
const MAX_RESERVED_SECONDS: u64 = 60;
const COLUMNS: &str = "at_s,frame_ms,input_to_present_ms,input_age_ms,camera_to_present_ms,pump_ms,acquire_ms,draw_ms,wait_ms,submit_ms,present_ms,unshown_frames,mesh_pending";

type Column = (&'static str, fn(&Row) -> Option<f32>);

const SUMMARIES: [Column; 7] = [
    ("frame_ms", |r| Some(r.frame_ms)),
    ("input_to_present_ms", |r| r.input_ms),
    ("camera_to_present_ms", |r| Some(r.camera_ms)),
    ("pump_ms", |r| Some(r.pump_ms)),
    ("acquire_ms", |r| Some(r.acquire_ms)),
    ("submit_ms", |r| Some(r.submit_ms)),
    ("present_ms", |r| Some(r.present_ms)),
];

#[derive(Debug, Clone, Copy)]
pub struct Stamps {
    pub camera: Instant,
    pub sent: Instant,
}

#[derive(Debug, Clone, Copy)]
struct Frame {
    at: Option<Duration>,
    stamps: Stamps,
    pump: Duration,
    unshown: u32,
    timings: RenderTimings,
    mesh_pending: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Row {
    at_s: f32,
    frame_ms: f32,
    input_ms: Option<f32>,
    input_age_ms: Option<f32>,
    camera_ms: f32,
    pump_ms: f32,
    acquire_ms: f32,
    draw_ms: f32,
    wait_ms: f32,
    submit_ms: f32,
    present_ms: f32,
    unshown: u32,
    mesh_pending: usize,
}

impl Row {
    fn loading(&self) -> bool {
        self.mesh_pending > 0 || self.pump_ms > 0.0
    }
}

pub struct LatencyLog {
    out: PathBuf,
    warmup: Duration,
    measure: Duration,
    entered: Option<Instant>,
    pump: Duration,
    unshown: u32,
    waiting: VecDeque<Frame>,
    last_present: Option<Instant>,
    rows: Vec<Row>,
    header: String,
}

fn ms(d: Duration) -> f32 {
    d.as_secs_f32() * 1e3
}

fn percentile(sorted: &[f32], p: f32) -> f32 {
    if sorted.is_empty() {
        return f32::NAN;
    }
    let i = ((sorted.len() - 1) as f32 * p).round() as usize;
    sorted[i.min(sorted.len() - 1)]
}

fn summary(text: &mut String, name: &str, mut values: Vec<f32>) {
    values.sort_by(f32::total_cmp);
    let mean = values.iter().sum::<f32>() / values.len().max(1) as f32;
    let _ = writeln!(
        text,
        "# {name}: n={} mean={mean:.3} median={:.3} p99={:.3} max={:.3}",
        values.len(),
        percentile(&values, 0.5),
        percentile(&values, 0.99),
        values.last().copied().unwrap_or(f32::NAN)
    );
}

fn row(frame: &Frame, at: Duration, last: Instant, shown: &Presented) -> Row {
    let until_shown = |from: Instant| ms(shown.returned.saturating_duration_since(from));
    let input = shown.inputs.iter().min().copied();
    let stamps = frame.stamps;
    Row {
        at_s: at.as_secs_f32(),
        frame_ms: until_shown(last),
        input_ms: input.map(until_shown),
        input_age_ms: input.map(|input| ms(stamps.camera.saturating_duration_since(input))),
        camera_ms: until_shown(stamps.camera),
        pump_ms: ms(frame.pump),
        acquire_ms: ms(frame.timings.acquire),
        draw_ms: ms(frame.timings.prepare + frame.timings.encode),
        wait_ms: ms(frame.timings.wait),
        submit_ms: ms(shown.submitted.saturating_duration_since(stamps.sent)),
        present_ms: until_shown(shown.submitted),
        unshown: frame.unshown,
        mesh_pending: frame.mesh_pending,
    }
}

fn report(header: &str, rows: &[Row]) -> String {
    let mut text = String::new();
    let _ = writeln!(text, "{header}");
    for (name, loading) in [
        ("all", None),
        ("loading", Some(true)),
        ("idle", Some(false)),
    ] {
        let rows: Vec<&Row> = rows
            .iter()
            .filter(|r| loading.is_none_or(|l| r.loading() == l))
            .collect();
        if rows.is_empty() {
            continue;
        }
        for (column, value) in SUMMARIES {
            let values: Vec<f32> = rows.iter().filter_map(|r| value(r)).collect();
            if !values.is_empty() {
                summary(&mut text, &format!("{name} {column}"), values);
            }
        }
    }
    let _ = writeln!(text, "{COLUMNS}");
    let opt = |v: Option<f32>| v.map_or(String::new(), |v| format!("{v:.4}"));
    for r in rows {
        let _ = writeln!(
            text,
            "{:.4},{:.4},{},{},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{},{}",
            r.at_s,
            r.frame_ms,
            opt(r.input_ms),
            opt(r.input_age_ms),
            r.camera_ms,
            r.pump_ms,
            r.acquire_ms,
            r.draw_ms,
            r.wait_ms,
            r.submit_ms,
            r.present_ms,
            r.unshown,
            r.mesh_pending
        );
    }
    text
}

impl LatencyLog {
    pub fn from_env() -> Option<Self> {
        let out = std::env::var_os("MAKO_LATENCY_OUT")?;
        Some(Self::new(
            PathBuf::from(out),
            Duration::from_secs(env_number("MAKO_LATENCY_WARMUP", 0)),
            Duration::from_secs(env_number("MAKO_LATENCY_SECONDS", 20)),
        ))
    }

    fn new(out: PathBuf, warmup: Duration, measure: Duration) -> Self {
        let reserved = measure.as_secs().min(MAX_RESERVED_SECONDS) as usize;
        Self {
            out,
            warmup,
            measure,
            entered: None,
            pump: Duration::ZERO,
            unshown: 0,
            waiting: VecDeque::new(),
            last_present: None,
            rows: Vec::with_capacity(reserved * EXPECTED_PRESENTS_PER_SECOND),
            header: String::new(),
        }
    }

    pub fn has_header(&self) -> bool {
        !self.header.is_empty()
    }

    pub fn set_header(&mut self, header: String) {
        self.header = header;
    }

    pub fn pumped(&mut self, took: Duration) {
        self.pump += took;
    }

    pub fn frame(
        &mut self,
        stamps: Stamps,
        in_game: bool,
        shown: bool,
        timings: RenderTimings,
        mesh_pending: usize,
    ) -> bool {
        let since = in_game.then(|| {
            let entered = *self.entered.get_or_insert(stamps.sent);
            stamps.sent.saturating_duration_since(entered)
        });
        if shown {
            self.waiting.push_back(Frame {
                at: since.and_then(|since| since.checked_sub(self.warmup)),
                stamps,
                pump: std::mem::take(&mut self.pump),
                unshown: std::mem::take(&mut self.unshown),
                timings,
                mesh_pending,
            });
        } else {
            self.unshown += 1;
        }
        since.is_some_and(|since| since >= self.warmup + self.measure)
    }

    pub fn presented(&mut self, shown: &Presented) {
        let Some(frame) = self.waiting.pop_front() else {
            return;
        };
        let last = self.last_present.replace(shown.returned);
        if let (Some(at), Some(last)) = (frame.at, last) {
            self.rows.push(row(&frame, at, last, shown));
        }
    }

    pub fn write(&self) {
        if let Err(error) = std::fs::write(&self.out, report(&self.header, &self.rows)) {
            log::error!(
                "cannot write the latency log {}: {error}",
                self.out.display()
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn millis(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn log(warmup: u64, measure: u64) -> LatencyLog {
        LatencyLog::new(PathBuf::new(), millis(warmup), millis(measure))
    }

    fn stamps(start: Instant, camera: u64, sent: u64) -> Stamps {
        Stamps {
            camera: start + millis(camera),
            sent: start + millis(sent),
        }
    }

    fn shown(start: Instant, submitted: u64, returned: u64, inputs: &[u64]) -> Presented {
        Presented {
            submitted: start + millis(submitted),
            returned: start + millis(returned),
            inputs: inputs.iter().map(|&at| start + millis(at)).collect(),
        }
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn a_row_measures_from_the_first_input_and_the_camera_to_present_returning() {
        let start = Instant::now();
        let frame = Frame {
            at: None,
            stamps: stamps(start, 10, 12),
            pump: millis(2),
            unshown: 3,
            timings: RenderTimings {
                acquire: Duration::from_micros(250),
                prepare: Duration::from_micros(500),
                encode: Duration::from_micros(750),
                wait: Duration::from_micros(125),
                ..RenderTimings::default()
            },
            mesh_pending: 7,
        };
        let row = row(
            &frame,
            millis(1500),
            start + millis(4),
            &shown(start, 13, 16, &[9, 6, 8]),
        );
        assert!(close(row.at_s, 1.5));
        assert!(close(row.frame_ms, 12.0));
        assert!(close(row.input_ms.unwrap(), 10.0));
        assert!(close(row.input_age_ms.unwrap(), 4.0));
        assert!(close(row.camera_ms, 6.0));
        assert!(close(row.pump_ms, 2.0));
        assert!(close(row.acquire_ms, 0.25));
        assert!(close(row.draw_ms, 1.25));
        assert!(close(row.wait_ms, 0.125));
        assert!(close(row.submit_ms, 1.0));
        assert!(close(row.present_ms, 3.0));
        assert_eq!((row.unshown, row.mesh_pending), (3, 7));
        assert!(row.loading());
    }

    #[test]
    fn a_frame_without_input_has_no_input_columns() {
        let start = Instant::now();
        let mut log = log(0, 1000);
        let timings = RenderTimings::default();
        log.frame(stamps(start, 0, 1), true, true, timings, 0);
        log.frame(stamps(start, 2, 3), true, true, timings, 0);
        log.presented(&shown(start, 1, 2, &[]));
        log.presented(&shown(start, 3, 4, &[]));
        assert_eq!(log.rows.len(), 1);
        assert_eq!(log.rows[0].input_ms, None);
        assert_eq!(log.rows[0].input_age_ms, None);
        assert!(!log.rows[0].loading());
    }

    #[test]
    fn frames_that_were_not_shown_carry_their_work_to_the_next_shown_frame() {
        let start = Instant::now();
        let mut log = log(0, 1000);
        let timings = RenderTimings::default();
        log.frame(stamps(start, 0, 1), true, true, timings, 0);
        log.presented(&shown(start, 1, 2, &[]));
        log.pumped(millis(1));
        log.frame(stamps(start, 3, 4), true, false, timings, 5);
        log.pumped(millis(2));
        log.frame(stamps(start, 5, 6), true, false, timings, 5);
        log.frame(stamps(start, 7, 8), true, true, timings, 4);
        log.presented(&shown(start, 9, 10, &[3]));
        let row = log.rows[0];
        assert_eq!(log.rows.len(), 1);
        assert_eq!(row.unshown, 2);
        assert!(close(row.pump_ms, 3.0));
        assert!(close(row.input_ms.unwrap(), 7.0));
        assert!(close(row.input_age_ms.unwrap(), 4.0));
        assert!(close(row.camera_ms, 3.0));
        assert!(close(row.frame_ms, 8.0));
        assert_eq!((log.unshown, log.pump), (0, Duration::ZERO));
    }

    #[test]
    fn presents_match_shown_frames_in_order_and_skip_the_menu_and_the_warm_up() {
        let start = Instant::now();
        let mut log = log(10, 20);
        let timings = RenderTimings::default();
        assert!(!log.frame(stamps(start, 0, 1), false, true, timings, 0));
        assert!(!log.frame(stamps(start, 2, 3), true, true, timings, 0));
        assert!(!log.frame(stamps(start, 12, 13), true, true, timings, 0));
        assert!(!log.frame(stamps(start, 20, 21), true, true, timings, 0));
        assert!(log.frame(stamps(start, 32, 33), true, true, timings, 0));
        for at in [1, 3, 13, 21, 33] {
            log.presented(&shown(start, at, at + 1, &[]));
        }
        log.presented(&shown(start, 40, 41, &[]));
        let at: Vec<f32> = log.rows.iter().map(|r| r.at_s).collect();
        assert_eq!(at.len(), 3);
        assert!(close(at[0], 0.0) && close(at[1], 0.008) && close(at[2], 0.020));
        assert!(close(log.rows[0].camera_ms, 2.0));
        assert!(close(log.rows[0].frame_ms, 10.0));
    }

    #[test]
    fn percentiles_pick_the_nearest_rank() {
        let values = [1.0, 2.0, 3.0, 4.0, 100.0];
        assert_eq!(percentile(&values, 0.5), 3.0);
        assert_eq!(percentile(&values, 0.99), 100.0);
        assert_eq!(percentile(&values, 0.0), 1.0);
        assert!(percentile(&[], 0.5).is_nan());
    }

    #[test]
    fn summaries_report_count_mean_median_p99_and_max() {
        let mut text = String::new();
        summary(&mut text, "all frame_ms", vec![4.0, 1.0, 3.0, 2.0]);
        assert_eq!(
            text,
            "# all frame_ms: n=4 mean=2.500 median=3.000 p99=4.000 max=4.000\n"
        );
    }

    #[test]
    fn the_report_splits_loading_and_idle_frames() {
        let idle = Row {
            at_s: 0.0,
            frame_ms: 1.0,
            input_ms: Some(2.0),
            input_age_ms: Some(0.5),
            camera_ms: 1.5,
            pump_ms: 0.0,
            acquire_ms: 0.1,
            draw_ms: 0.2,
            wait_ms: 0.0,
            submit_ms: 0.3,
            present_ms: 0.4,
            unshown: 0,
            mesh_pending: 0,
        };
        let loading = Row {
            at_s: 0.001,
            frame_ms: 3.0,
            input_ms: None,
            input_age_ms: None,
            camera_ms: 2.5,
            pump_ms: 2.0,
            mesh_pending: 9,
            unshown: 1,
            ..idle
        };
        let text = report("# header", &[idle, loading]);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "# header");
        assert!(lines.contains(&"# all frame_ms: n=2 mean=2.000 median=3.000 p99=3.000 max=3.000"));
        assert!(lines.contains(
            &"# all input_to_present_ms: n=1 mean=2.000 median=2.000 p99=2.000 max=2.000"
        ));
        assert!(lines.contains(
            &"# loading camera_to_present_ms: n=1 mean=2.500 median=2.500 p99=2.500 max=2.500"
        ));
        assert!(lines.contains(
            &"# idle camera_to_present_ms: n=1 mean=1.500 median=1.500 p99=1.500 max=1.500"
        ));
        assert!(
            !lines
                .iter()
                .any(|line| line.starts_with("# loading input_to_present_ms"))
        );
        assert_eq!(lines[lines.len() - 3], COLUMNS);
        assert_eq!(
            lines[lines.len() - 2],
            "0.0000,1.0000,2.0000,0.5000,1.5000,0.0000,0.1000,0.2000,0.0000,0.3000,0.4000,0,0"
        );
        assert_eq!(
            lines[lines.len() - 1],
            "0.0010,3.0000,,,2.5000,2.0000,0.1000,0.2000,0.0000,0.3000,0.4000,1,9"
        );
        assert_eq!(report("# header", &[]), format!("# header\n{COLUMNS}\n"));
    }
}
