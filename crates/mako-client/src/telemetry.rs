use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use reqwest::header::CONTENT_TYPE;
use serde::Serialize;

use crate::menu::config_dir;

pub const ENDPOINT: &str = "https://telemetry.makoclient.com";
const SENDS: bool = !cfg!(any(debug_assertions, feature = "dev"));
const MAX_OUTBOX: usize = 50;
const MAX_BODY: usize = 64 * 1024;
const MAX_BACKTRACE: usize = 48 * 1024;
const MARKER: &str = "running";
const INSTALL_ID: &str = "install-id";
const OUTBOX: &str = "outbox";
const BUCKET_MS: f64 = 0.25;
const BUCKETS: usize = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Consent {
    pub analytics: bool,
    pub crash_reports: bool,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct Gpu {
    pub name: String,
    pub backend: String,
    pub driver: String,
}

static CONSENT: OnceLock<Consent> = OnceLock::new();
static GPU: OnceLock<Gpu> = OnceLock::new();

fn dir() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("telemetry"))
}

pub fn set_gpu(info: &wgpu::AdapterInfo) {
    let _ = GPU.set(Gpu {
        name: cap(&info.name, 128),
        backend: format!("{:?}", info.backend),
        driver: cap(&format!("{} {}", info.driver, info.driver_info), 128),
    });
}

pub fn gpu() -> Gpu {
    GPU.get().cloned().unwrap_or_default()
}

pub fn start(consent: Consent) {
    let _ = CONSENT.set(consent);
    if !SENDS {
        return;
    }
    let Some(dir) = dir() else {
        return;
    };
    prepare(&dir, consent);
    if consent.analytics || consent.crash_reports {
        let outbox = dir.join(OUTBOX);
        let _ = std::thread::Builder::new()
            .name("mako-telemetry".into())
            .spawn(move || send_outbox(&outbox, ENDPOINT));
    }
}

fn prepare(dir: &Path, consent: Consent) {
    let outbox = dir.join(OUTBOX);
    if !consent.analytics {
        let _ = std::fs::remove_file(dir.join(INSTALL_ID));
        remove_kind(&outbox, "session");
    }
    if !consent.crash_reports {
        remove_kind(&outbox, "crash");
    }
    let marker = dir.join(MARKER);
    if marker.exists() && consent.crash_reports {
        queue_at(&outbox, "crash", &CrashBody::unexpected_exit());
    }
    if std::fs::create_dir_all(dir).is_ok() {
        let _ = std::fs::write(&marker, b"");
    }
}

pub fn clean_exit(stats: &SessionStats, view: SessionView) {
    let Some(dir) = dir() else {
        return;
    };
    if !SENDS {
        return;
    }
    let _ = std::fs::remove_file(dir.join(MARKER));
    if CONSENT.get().is_some_and(|consent| consent.analytics)
        && let Some(body) = stats.body(install_id(&dir), view)
    {
        queue_at(&dir.join(OUTBOX), "session", &body);
    }
}

pub fn record_panic(message: &str, location: &str, thread: &str, backtrace: &str) {
    if !SENDS || !CONSENT.get().is_some_and(|consent| consent.crash_reports) {
        return;
    }
    let Some(dir) = dir() else {
        return;
    };
    queue_at(
        &dir.join(OUTBOX),
        "crash",
        &CrashBody::panic(message, location, thread, backtrace),
    );
    let _ = std::fs::remove_file(dir.join(MARKER));
}

#[derive(Debug, Serialize)]
struct CrashBody {
    v: u8,
    kind: &'static str,
    version: &'static str,
    os: &'static str,
    arch: &'static str,
    gpu: Gpu,
    message: String,
    location: String,
    thread: String,
    backtrace: String,
}

impl CrashBody {
    fn base(kind: &'static str) -> Self {
        Self {
            v: 1,
            kind,
            version: env!("CARGO_PKG_VERSION"),
            os: std::env::consts::OS,
            arch: std::env::consts::ARCH,
            gpu: gpu(),
            message: String::new(),
            location: String::new(),
            thread: String::new(),
            backtrace: String::new(),
        }
    }

    fn unexpected_exit() -> Self {
        Self::base("unexpected_exit")
    }

    fn panic(message: &str, location: &str, thread: &str, backtrace: &str) -> Self {
        Self {
            message: cap(&anonymize(message), 2048),
            location: cap(&anonymize(location), 512),
            thread: cap(thread, 64),
            backtrace: cap(&anonymize(backtrace), MAX_BACKTRACE),
            ..Self::base("panic")
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SessionView {
    pub render_distance: u8,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Serialize, PartialEq)]
struct SessionBody {
    v: u8,
    install: String,
    version: &'static str,
    os: &'static str,
    arch: &'static str,
    gpu: Gpu,
    seconds_total: u64,
    seconds_in_game: u64,
    frames: u64,
    avg_fps: f64,
    low1_fps: f64,
    render_distance: u8,
    width: u32,
    height: u32,
}

pub struct SessionStats {
    started: std::time::Instant,
    in_game: f64,
    frames: u64,
    histogram: Box<[u32; BUCKETS]>,
}

impl Default for SessionStats {
    fn default() -> Self {
        Self {
            started: std::time::Instant::now(),
            in_game: 0.0,
            frames: 0,
            histogram: Box::new([0; BUCKETS]),
        }
    }
}

impl SessionStats {
    pub fn frame(&mut self, seconds: f32, in_game: bool) {
        if !in_game || !seconds.is_finite() || seconds <= 0.0 {
            return;
        }
        let seconds = f64::from(seconds);
        self.in_game += seconds;
        self.frames += 1;
        let bucket = ((seconds * 1000.0 / BUCKET_MS) as usize).min(BUCKETS - 1);
        self.histogram[bucket] += 1;
    }

    fn slow_frame_ms(&self) -> f64 {
        let mut left = self.frames.div_ceil(100);
        for (bucket, count) in self.histogram.iter().enumerate().rev() {
            let count = u64::from(*count);
            if count >= left {
                return (bucket as f64 + 1.0) * BUCKET_MS;
            }
            left -= count;
        }
        BUCKET_MS
    }

    fn body(&self, install: Option<String>, view: SessionView) -> Option<SessionBody> {
        if self.frames == 0 {
            return None;
        }
        Some(SessionBody {
            v: 1,
            install: install?,
            version: env!("CARGO_PKG_VERSION"),
            os: std::env::consts::OS,
            arch: std::env::consts::ARCH,
            gpu: gpu(),
            seconds_total: self.started.elapsed().as_secs(),
            seconds_in_game: self.in_game as u64,
            frames: self.frames,
            avg_fps: round(self.frames as f64 / self.in_game),
            low1_fps: round(1000.0 / self.slow_frame_ms()),
            render_distance: view.render_distance,
            width: view.width,
            height: view.height,
        })
    }
}

fn round(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

fn install_id(dir: &Path) -> Option<String> {
    let path = dir.join(INSTALL_ID);
    if let Ok(text) = std::fs::read_to_string(&path) {
        let text = text.trim();
        if text.len() == 32 && text.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Some(text.to_owned());
        }
    }
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).ok()?;
    let id: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    std::fs::create_dir_all(dir).ok()?;
    std::fs::write(&path, &id).ok()?;
    Some(id)
}

fn queue_at(outbox: &Path, kind: &str, body: &impl Serialize) {
    let Ok(bytes) = serde_json::to_vec(body) else {
        return;
    };
    if bytes.len() > MAX_BODY || std::fs::create_dir_all(outbox).is_err() {
        return;
    }
    let mut files = entries(outbox);
    while files.len() >= MAX_OUTBOX {
        let _ = std::fs::remove_file(files.remove(0));
    }
    let mut suffix = [0u8; 4];
    let _ = getrandom::fill(&mut suffix);
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let name = format!(
        "{kind}-{millis:013}-{:08x}.json",
        u32::from_le_bytes(suffix)
    );
    let _ = std::fs::write(outbox.join(name), bytes);
}

fn entries(outbox: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(outbox)
        .map(|read| {
            read.filter_map(|entry| entry.ok().map(|entry| entry.path()))
                .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
                .collect()
        })
        .unwrap_or_default();
    files.sort_by_key(|path| {
        path.file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.split('-').nth(1))
            .map(str::to_owned)
    });
    files
}

fn kind_of(path: &Path) -> Option<&'static str> {
    let name = path.file_name()?.to_str()?;
    ["crash", "session"]
        .into_iter()
        .find(|kind| name.starts_with(&format!("{kind}-")))
}

fn remove_kind(outbox: &Path, kind: &str) {
    for path in entries(outbox) {
        if kind_of(&path) == Some(kind) {
            let _ = std::fs::remove_file(path);
        }
    }
}

pub fn analytics_allowed() -> bool {
    SENDS && CONSENT.get().is_some_and(|consent| consent.analytics)
}

pub fn post_json(url: &str, body: Vec<u8>) -> bool {
    let Some(client) = http_client() else {
        return false;
    };
    client
        .post(url)
        .header(CONTENT_TYPE, "application/json")
        .body(body)
        .send()
        .is_ok_and(|response| response.status().is_success())
}

fn http_client() -> Option<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .ok()
}

fn send_outbox(outbox: &Path, endpoint: &str) -> usize {
    let files = entries(outbox);
    if files.is_empty() {
        return 0;
    }
    let Some(client) = http_client() else {
        return 0;
    };
    let mut sent = 0;
    for path in files {
        let Some(kind) = kind_of(&path) else {
            let _ = std::fs::remove_file(&path);
            continue;
        };
        let Ok(body) = std::fs::read(&path) else {
            continue;
        };
        if body.len() > MAX_BODY {
            let _ = std::fs::remove_file(&path);
            continue;
        }
        let response = client
            .post(format!("{endpoint}/v1/{kind}"))
            .header(CONTENT_TYPE, "application/json")
            .body(body)
            .send();
        match response {
            Ok(response) if response.status().is_success() => {
                let _ = std::fs::remove_file(&path);
                sent += 1;
            }
            Ok(response) if response.status().is_client_error() => {
                log::warn!("telemetry refused: HTTP {}", response.status());
                let _ = std::fs::remove_file(&path);
            }
            Ok(_) | Err(_) => break,
        }
    }
    sent
}

pub fn cap(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_owned();
    }
    let mut end = max;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}

pub fn anonymize(text: &str) -> String {
    let mut text = mako_auth::redact(text);
    for var in ["HOME", "USERPROFILE"] {
        if let Some(home) = std::env::var_os(var).and_then(|home| home.into_string().ok())
            && home.len() > 3
        {
            text = text.replace(&home, "~");
        }
    }
    for var in ["USER", "USERNAME"] {
        if let Some(user) = std::env::var_os(var).and_then(|user| user.into_string().ok())
            && user.len() >= 3
        {
            text = text.replace(&user, "[user]");
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;

    #[test]
    fn slow_frames_give_the_one_percent_low() {
        let mut stats = SessionStats::default();
        for _ in 0..990 {
            stats.frame(0.004, true);
        }
        for _ in 0..10 {
            stats.frame(0.020, true);
        }
        stats.frame(0.5, false);
        let body = stats
            .body(Some("a".repeat(32)), SessionView::default())
            .unwrap();
        assert_eq!(body.frames, 1000);
        assert!((body.low1_fps - 49.4).abs() < 1.0, "{}", body.low1_fps);
        assert!((body.avg_fps - 240.4).abs() < 0.2, "{}", body.avg_fps);
        assert_eq!(body.install.len(), 32);
    }

    #[test]
    fn a_session_without_frames_or_install_id_sends_nothing() {
        let mut stats = SessionStats::default();
        assert!(
            stats
                .body(Some("a".repeat(32)), SessionView::default())
                .is_none()
        );
        stats.frame(0.01, true);
        assert!(stats.body(None, SessionView::default()).is_none());
    }

    #[test]
    fn the_install_id_is_random_and_kept() {
        let dir = tempfile::tempdir().unwrap();
        let first = install_id(dir.path()).unwrap();
        assert_eq!(first.len(), 32);
        assert_eq!(install_id(dir.path()).unwrap(), first);
        let other = tempfile::tempdir().unwrap();
        assert_ne!(install_id(other.path()).unwrap(), first);
    }

    #[test]
    fn the_outbox_keeps_the_newest_files_only() {
        let dir = tempfile::tempdir().unwrap();
        for _ in 0..MAX_OUTBOX + 5 {
            queue_at(dir.path(), "crash", &CrashBody::unexpected_exit());
        }
        assert_eq!(entries(dir.path()).len(), MAX_OUTBOX);
    }

    #[test]
    fn withdrawing_consent_deletes_the_install_id_and_queued_sessions() {
        let dir = tempfile::tempdir().unwrap();
        let outbox = dir.path().join(OUTBOX);
        install_id(dir.path()).unwrap();
        queue_at(&outbox, "session", &serde_json::json!({"v": 1}));
        queue_at(&outbox, "crash", &serde_json::json!({"v": 1}));
        prepare(
            dir.path(),
            Consent {
                analytics: false,
                crash_reports: true,
            },
        );
        assert!(!dir.path().join(INSTALL_ID).exists());
        let left: Vec<_> = entries(&outbox).iter().filter_map(|p| kind_of(p)).collect();
        assert_eq!(left, ["crash"]);
    }

    #[test]
    fn a_marker_left_by_the_last_run_queues_an_unexpected_exit() {
        let dir = tempfile::tempdir().unwrap();
        let consent = Consent {
            analytics: false,
            crash_reports: true,
        };
        prepare(dir.path(), consent);
        assert!(entries(&dir.path().join(OUTBOX)).is_empty());
        prepare(dir.path(), consent);
        let queued = entries(&dir.path().join(OUTBOX));
        assert_eq!(queued.len(), 1);
        let body: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&queued[0]).unwrap()).unwrap();
        assert_eq!(body["kind"], "unexpected_exit");
        assert!(body.get("install").is_none());
    }

    #[test]
    fn crash_text_loses_the_home_folder_and_user_name() {
        let home = std::env::var("HOME").unwrap_or_default();
        if home.len() <= 3 {
            return;
        }
        let text = anonymize(&format!(
            "cannot open {home}/.minecraft access_token=abcdef0123456789"
        ));
        assert!(!text.contains(&home), "{text}");
        assert!(text.contains("~/.minecraft"), "{text}");
        assert!(!text.contains("abcdef0123456789"), "{text}");
    }

    #[test]
    fn sent_files_leave_the_outbox_and_refused_ones_are_dropped() {
        let dir = tempfile::tempdir().unwrap();
        queue_at(dir.path(), "crash", &serde_json::json!({"v": 1}));
        queue_at(dir.path(), "session", &serde_json::json!({"v": 1}));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let mut paths = Vec::new();
            for status in ["201 Created", "400 Bad Request"] {
                let (stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                paths.push(line.split_whitespace().nth(1).unwrap().to_owned());
                let mut length = 0;
                loop {
                    let mut header = String::new();
                    reader.read_line(&mut header).unwrap();
                    if header.trim().is_empty() {
                        break;
                    }
                    if let Some(value) = header.to_ascii_lowercase().strip_prefix("content-length:")
                    {
                        length = value.trim().parse().unwrap();
                    }
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                let mut stream = stream;
                write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                )
                .unwrap();
            }
            paths
        });
        let sent = send_outbox(dir.path(), &format!("http://127.0.0.1:{port}"));
        assert_eq!(sent, 1);
        let mut paths = server.join().unwrap();
        paths.sort();
        assert_eq!(paths, ["/v1/crash", "/v1/session"]);
        assert!(entries(dir.path()).is_empty());
    }
}
