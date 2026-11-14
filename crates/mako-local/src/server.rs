use std::collections::{HashSet, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::error::{Error, Result};
use crate::lan::{Lan, validate_host};
use crate::sys;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LanMode {
    #[default]
    Survival,
    Creative,
    Adventure,
    Spectator,
}

impl LanMode {
    pub const ALL: [Self; 4] = [
        Self::Survival,
        Self::Creative,
        Self::Adventure,
        Self::Spectator,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Survival => "Survival",
            Self::Creative => "Creative",
            Self::Adventure => "Adventure",
            Self::Spectator => "Spectator",
        }
    }

    fn command_argument(self) -> &'static str {
        match self {
            Self::Survival => "survival",
            Self::Creative => "creative",
            Self::Adventure => "adventure",
            Self::Spectator => "spectator",
        }
    }
}

struct Published {
    lan: Lan,
    mode: LanMode,
    cheats: bool,
    host: String,
    guests: HashSet<String>,
}

const TAIL_LINES: usize = 40;
const REPORT_LINES: usize = 6;
const REPORT_CHARS: usize = 400;
const POLL: Duration = Duration::from_millis(50);
const DROP_STOP_TIMEOUT: Duration = Duration::from_secs(3);
const PULSE_EVERY: Duration = if cfg!(test) {
    Duration::from_millis(300)
} else {
    Duration::from_secs(5)
};
const PULSE_LEN: Duration = if cfg!(test) {
    Duration::from_millis(150)
} else {
    Duration::from_millis(400)
};
#[cfg(unix)]
const PID_FILE: &str = "server.pid";

#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub java: PathBuf,
    pub jar: PathBuf,
    pub log_config: PathBuf,
    pub world_dir: PathBuf,
    pub memory_mb: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct Timeouts {
    pub ready: Duration,
    pub stop: Duration,
}

impl Default for Timeouts {
    fn default() -> Self {
        Self {
            ready: Duration::from_secs(180),
            stop: Duration::from_secs(45),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopOutcome {
    Clean,
    Killed,
}

pub fn free_port() -> std::io::Result<u16> {
    Ok(TcpListener::bind(("127.0.0.1", 0))?.local_addr()?.port())
}

pub fn command(config: &ServerConfig) -> Command {
    let mut command = Command::new(&config.java);
    let mut log_option = std::ffi::OsString::from("-Dlog4j.configurationFile=");
    log_option.push(&config.log_config);
    command
        .arg("-Xms256M")
        .arg(format!("-Xmx{}M", config.memory_mb))
        .arg("-Dfile.encoding=UTF-8")
        .arg(log_option)
        .arg("-jar")
        .arg(&config.jar)
        .arg("nogui")
        .current_dir(&config.world_dir);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

fn is_done(line: &str) -> bool {
    line.contains("Done (") && line.contains("For help, type")
}

fn is_bind_failure(line: &str) -> bool {
    line.contains("FAILED TO BIND TO PORT")
}

struct Output {
    tail: Mutex<VecDeque<String>>,
    lines: AtomicU64,
}

fn pump(source: impl std::io::Read + Send + 'static, output: Arc<Output>, sender: Sender<String>) {
    std::thread::spawn(move || {
        for line in BufReader::new(source).lines() {
            let Ok(line) = line else { break };
            output.lines.fetch_add(1, Ordering::Relaxed);
            if let Ok(mut tail) = output.tail.lock() {
                if tail.len() == TAIL_LINES {
                    tail.pop_front();
                }
                tail.push_back(line.clone());
            }
            let _ = sender.send(line);
        }
    });
}

pub struct LocalServer {
    child: Child,
    stdin: Option<ChildStdin>,
    _job: Option<sys::Job>,
    _keeper: sys::Keeper,
    _active: ActiveWorld,
    port: u16,
    lan: Option<Published>,
    world_name: String,
    paused: bool,
    pulsing: bool,
    pause_clock: Option<Instant>,
    stop_timeout: Duration,
    output: Arc<Output>,
    pid_file: Option<PathBuf>,
    finished: bool,
}

impl LocalServer {
    pub fn start(
        config: &ServerConfig,
        port: u16,
        timeouts: Timeouts,
        cancel: &AtomicBool,
    ) -> Result<Self> {
        Self::spawn(command(config), &config.world_dir, port, timeouts, cancel)
    }

    pub(crate) fn spawn(
        mut command: Command,
        world_dir: &Path,
        port: u16,
        timeouts: Timeouts,
        cancel: &AtomicBool,
    ) -> Result<Self> {
        let active = ActiveWorld::claim(world_dir);
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let (mut child, keeper) = sys::spawn_tied(command)
            .map_err(|error| Error::Server(format!("cannot start Java: {error}")))?;
        let job = match sys::Job::new().and_then(|job| job.assign(&child).map(|()| job)) {
            Ok(job) => Some(job),
            Err(error) => {
                log::warn!("cannot tie the server to this client: {error}");
                None
            }
        };
        let output = Arc::new(Output {
            tail: Mutex::new(VecDeque::new()),
            lines: AtomicU64::new(0),
        });
        let (sender, lines) = channel();
        if let Some(stdout) = child.stdout.take() {
            pump(stdout, output.clone(), sender.clone());
        }
        if let Some(stderr) = child.stderr.take() {
            pump(stderr, output.clone(), sender);
        }
        let stdin = child.stdin.take();
        let pid_file = write_pid_file(world_dir, &child);
        let mut server = Self {
            child,
            stdin,
            _job: job,
            _keeper: keeper,
            _active: active,
            port,
            lan: None,
            world_name: String::new(),
            paused: false,
            pulsing: false,
            pause_clock: None,
            stop_timeout: timeouts.stop,
            output,
            pid_file,
            finished: false,
        };
        if let Err(error) = server.wait_ready(&lines, timeouts.ready, cancel) {
            server.kill();
            return Err(error);
        }
        Ok(server)
    }

    fn wait_ready(
        &mut self,
        lines: &Receiver<String>,
        timeout: Duration,
        cancel: &AtomicBool,
    ) -> Result<()> {
        let deadline = Instant::now() + timeout;
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(Error::Cancelled);
            }
            match lines.recv_timeout(POLL) {
                Ok(line) if is_done(&line) => return Ok(()),
                Ok(line) if is_bind_failure(&line) => return Err(Error::PortInUse),
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => std::thread::sleep(POLL),
            }
            if let Some(status) = self.child.try_wait()? {
                return Err(Error::Server(self.exit_report(status)));
            }
            if Instant::now() >= deadline {
                return Err(Error::Server("it took too long to start".into()));
            }
        }
    }

    fn exit_report(&self, status: ExitStatus) -> String {
        std::thread::sleep(Duration::from_millis(100));
        let tail = self.output.tail.lock().map_or_else(
            |_| String::new(),
            |tail| {
                let skip = tail.len().saturating_sub(REPORT_LINES);
                tail.iter()
                    .skip(skip)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" | ")
            },
        );
        let mut text = format!("it stopped ({status}) {tail}");
        text.truncate(
            text.char_indices()
                .nth(REPORT_CHARS)
                .map_or(text.len(), |(index, _)| index),
        );
        text
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub(crate) fn set_world_name(&mut self, name: String) {
        self.world_name = name;
    }

    pub fn lan_port(&self) -> Option<u16> {
        self.lan.as_ref().map(|published| published.lan.port())
    }

    pub fn publish(&mut self, host: &str, mode: LanMode, cheats: bool) -> Result<u16> {
        validate_host(host)?;
        if let Some(port) = self.lan_port() {
            return Ok(port);
        }
        if !self.is_running() {
            return Err(Error::World("The local server has stopped.".into()));
        }
        self.set_paused(false)?;
        let lan = Lan::start(self.port, &self.world_name, host)?;
        if cheats {
            self.send(&format!("op {host}"))?;
        }
        let port = lan.port();
        self.lan = Some(Published {
            lan,
            mode,
            cheats,
            host: host.to_owned(),
            guests: HashSet::new(),
        });
        Ok(port)
    }

    pub fn sync_lan_guests<'a>(&mut self, names: impl Iterator<Item = &'a str>) -> Result<()> {
        let Some(published) = &mut self.lan else {
            return Ok(());
        };
        let mode = published.mode.command_argument();
        let cheats = published.cheats;
        let guests: HashSet<_> = names
            .filter(|name| {
                crate::session::valid_player_name(name)
                    && !name.eq_ignore_ascii_case(&published.host)
            })
            .collect();
        published
            .guests
            .retain(|name| guests.contains(name.as_str()));
        let newcomers: Vec<_> = guests
            .into_iter()
            .filter(|&name| !published.guests.contains(name))
            .collect();
        for name in newcomers {
            self.send(&format!("gamemode {mode} {name}"))?;
            if cheats {
                self.send(&format!("op {name}"))?;
            }
            if let Some(published) = &mut self.lan {
                published.guests.insert(name.to_owned());
            }
        }
        Ok(())
    }

    pub fn lines_seen(&self) -> u64 {
        self.output.lines.load(Ordering::Relaxed)
    }

    pub fn is_running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    pub fn send(&mut self, line: &str) -> Result<()> {
        if line.chars().any(char::is_control) {
            return Err(Error::Server(
                "a command cannot contain control characters".into(),
            ));
        }
        let stdin = self
            .stdin
            .as_mut()
            .ok_or_else(|| Error::Server("the server is not running".into()))?;
        writeln!(stdin, "{line}")?;
        stdin.flush()?;
        Ok(())
    }

    pub fn set_paused(&mut self, paused: bool) -> Result<()> {
        if paused == self.paused || !self.is_running() {
            return Ok(());
        }
        if paused {
            sys::suspend(&self.child)?;
            self.pause_clock = Some(Instant::now());
        } else {
            if !self.pulsing {
                sys::resume(&self.child)?;
            }
            self.pause_clock = None;
            self.pulsing = false;
        }
        self.paused = paused;
        Ok(())
    }

    pub fn service_pause(&mut self) -> Result<()> {
        let Some(since) = self.pause_clock else {
            return Ok(());
        };
        if self.pulsing && since.elapsed() >= PULSE_LEN {
            sys::suspend(&self.child)?;
            self.pulsing = false;
            self.pause_clock = Some(Instant::now());
        } else if !self.pulsing && since.elapsed() >= PULSE_EVERY {
            sys::resume(&self.child)?;
            self.pulsing = true;
            self.pause_clock = Some(Instant::now());
        }
        Ok(())
    }

    fn kill(&mut self) {
        if self.paused {
            let _ = sys::resume(&self.child);
            self.paused = false;
            self.pulsing = false;
            self.pause_clock = None;
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        self.finish();
    }

    fn finish(&mut self) {
        self.finished = true;
        self.stdin = None;
        if let Some(path) = self.pid_file.take() {
            let _ = std::fs::remove_file(path);
        }
    }

    fn shutdown(&mut self, timeout: Duration) -> StopOutcome {
        if self.finished {
            return StopOutcome::Clean;
        }
        if self.paused {
            let _ = sys::resume(&self.child);
            self.paused = false;
            self.pulsing = false;
            self.pause_clock = None;
        }
        self.lan = None;
        let _ = self.send("stop");
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                self.finish();
                return StopOutcome::Clean;
            }
            std::thread::sleep(POLL);
        }
        self.kill();
        StopOutcome::Killed
    }

    pub fn stop(mut self) -> StopOutcome {
        let timeout = self.stop_timeout;
        self.shutdown(timeout)
    }
}

impl Drop for LocalServer {
    fn drop(&mut self) {
        self.shutdown(DROP_STOP_TIMEOUT);
    }
}

static ACTIVE: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

pub(crate) struct ActiveWorld(PathBuf);

impl ActiveWorld {
    pub(crate) fn claim(dir: &Path) -> Self {
        if let Ok(mut active) = ACTIVE.lock() {
            active.push(dir.to_path_buf());
        }
        Self(dir.to_path_buf())
    }
}

impl Drop for ActiveWorld {
    fn drop(&mut self) {
        if let Ok(mut active) = ACTIVE.lock()
            && let Some(index) = active.iter().position(|dir| *dir == self.0)
        {
            active.swap_remove(index);
        }
    }
}

pub fn world_in_use(dir: &Path) -> bool {
    ACTIVE
        .lock()
        .map_or(true, |active| active.iter().any(|active| active == dir))
        || left_running(dir)
}

#[cfg(any(unix, test))]
#[derive(Debug, Clone, PartialEq, Eq)]
struct PidRecord {
    server_pid: u32,
    client_pid: u32,
    client_marker: String,
    server_marker: String,
}

#[cfg(any(unix, test))]
impl PidRecord {
    fn render(&self) -> String {
        format!(
            "{}\n{}\n{}\n{}\n",
            self.server_pid, self.client_pid, self.client_marker, self.server_marker
        )
    }

    fn parse(text: &str) -> Option<Self> {
        let mut lines = text.splitn(4, '\n');
        Some(Self {
            server_pid: lines.next()?.trim().parse().ok()?,
            client_pid: lines.next()?.trim().parse().ok()?,
            client_marker: lines.next()?.to_string(),
            server_marker: lines.next()?.trim_end().to_string(),
        })
    }

    fn client_alive(&self, marker_of: &dyn Fn(u32) -> Option<String>) -> bool {
        marker_of(self.client_pid).as_deref() == Some(self.client_marker.as_str())
    }

    fn server_alive(&self, marker_of: &dyn Fn(u32) -> Option<String>) -> bool {
        marker_of(self.server_pid).as_deref() == Some(self.server_marker.as_str())
    }
}

#[cfg(unix)]
fn process_marker(pid: u32) -> Option<String> {
    let output = Command::new("ps")
        .args(["-p", &pid.to_string(), "-o", "lstart=,args="])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (output.status.success() && !text.is_empty()).then_some(text)
}

#[cfg(unix)]
fn write_pid_file(world_dir: &Path, child: &Child) -> Option<PathBuf> {
    let client_pid = std::process::id();
    let record = PidRecord {
        server_pid: child.id(),
        client_pid,
        client_marker: process_marker(client_pid)?,
        server_marker: process_marker(child.id())?,
    };
    store_record(world_dir, &record)
}

#[cfg(unix)]
fn store_record(world_dir: &Path, record: &PidRecord) -> Option<PathBuf> {
    let path = world_dir.join(PID_FILE);
    crate::fsutil::write_atomic(&path, record.render().as_bytes()).ok()?;
    Some(path)
}

#[cfg(not(unix))]
fn write_pid_file(_: &Path, _: &Child) -> Option<PathBuf> {
    None
}

#[cfg(unix)]
fn left_running(dir: &Path) -> bool {
    std::fs::read_to_string(dir.join(PID_FILE))
        .ok()
        .and_then(|text| PidRecord::parse(&text))
        .is_some_and(|record| record.server_alive(&process_marker))
}

#[cfg(not(unix))]
fn left_running(_: &Path) -> bool {
    false
}

#[cfg(unix)]
fn kill_process(pid: u32) -> bool {
    Command::new("kill")
        .args(["-KILL", &pid.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

#[cfg(unix)]
pub fn reap_orphans(worlds_root: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(worlds_root) else {
        return 0;
    };
    let mut reaped = 0;
    for entry in entries.flatten() {
        let path = entry.path().join(PID_FILE);
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Some(record) = PidRecord::parse(&text) else {
            let _ = std::fs::remove_file(&path);
            continue;
        };
        if record.client_alive(&process_marker) {
            continue;
        }
        let _ = std::fs::remove_file(&path);
        if record.server_alive(&process_marker) && kill_process(record.server_pid) {
            reaped += 1;
        }
    }
    reaped
}

#[cfg(not(unix))]
pub fn reap_orphans(_: &Path) -> usize {
    0
}

#[cfg(test)]
mod tests {
    use std::io::BufRead;

    use super::*;

    fn fixture(mode: &str) -> Command {
        let mut command = Command::new(std::env::current_exe().unwrap_or_default());
        command
            .args([
                "--ignored",
                "--exact",
                "server::tests::server_fixture",
                "--nocapture",
            ])
            .env("MAKO_FIXTURE_MODE", mode);
        command
    }

    #[test]
    #[ignore = "fake server process, started by the lifecycle tests"]
    fn server_fixture() {
        let mode = std::env::var("MAKO_FIXTURE_MODE").unwrap_or_default();
        let done = "[12:00:00] [Server thread/INFO]: Done (0.5s)! For help, type \"help\" or \"?\"";
        match mode.as_str() {
            "crash" => {
                println!("Error: Unable to access jarfile");
                std::process::exit(1);
            }
            "bind" => {
                println!("**** FAILED TO BIND TO PORT!");
                std::thread::sleep(Duration::from_secs(60));
            }
            "silent" => std::thread::sleep(Duration::from_secs(60)),
            _ => {}
        }
        println!("[12:00:00] [Server thread/INFO]: Starting minecraft server version 1.8.9");
        println!("{done}");
        let ignore_stop = mode == "ignore-stop";
        std::thread::spawn(move || {
            for line in std::io::stdin().lock().lines().map_while(|l| l.ok()) {
                if line.trim() == "stop" && !ignore_stop {
                    println!("[12:00:05] [Server thread/INFO]: Stopping server");
                    println!("[12:00:05] [Server thread/INFO]: Saving worlds");
                    std::process::exit(0);
                }
                println!("command: {line}");
            }
        });
        for tick in 0..=u64::MAX {
            if mode == "counter" {
                println!("tick {tick}");
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn quick() -> Timeouts {
        Timeouts {
            ready: Duration::from_secs(20),
            stop: Duration::from_millis(600),
        }
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mako-local-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_default();
        dir
    }

    fn start(mode: &str, dir: &Path) -> Result<LocalServer> {
        LocalServer::spawn(fixture(mode), dir, 25565, quick(), &AtomicBool::new(false))
    }

    #[test]
    fn waits_for_done_then_stops_cleanly() {
        let dir = temp("clean");
        let started = Instant::now();
        let mut server = start("normal", &dir).expect("server starts");
        assert!(server.is_running());
        assert_eq!(server.port(), 25565);
        assert!(server.send("say hi").is_ok());
        assert!(server.send("say hi\nstop").is_err());
        assert_eq!(server.stop(), StopOutcome::Clean);
        assert!(started.elapsed() < Duration::from_secs(30));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn kills_a_server_that_ignores_stop_only_after_the_timeout() {
        let dir = temp("kill");
        let server = start("ignore-stop", &dir).expect("server starts");
        let begun = Instant::now();
        assert_eq!(server.stop(), StopOutcome::Killed);
        assert!(begun.elapsed() >= Duration::from_millis(500));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn reports_a_crash_a_bind_failure_and_a_timeout() {
        let dir = temp("fail");
        let Err(Error::Server(text)) = start("crash", &dir) else {
            panic!("expected a crash");
        };
        assert!(text.contains("Unable to access jarfile"), "{text}");
        assert!(matches!(start("bind", &dir), Err(Error::PortInUse)));
        let timeouts = Timeouts {
            ready: Duration::from_millis(400),
            stop: Duration::from_millis(100),
        };
        let result = LocalServer::spawn(
            fixture("silent"),
            &dir,
            1,
            timeouts,
            &AtomicBool::new(false),
        );
        assert!(matches!(result, Err(Error::Server(_))));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_cancelled_start_kills_the_process() {
        let dir = temp("cancel");
        let cancel = AtomicBool::new(true);
        let result = LocalServer::spawn(fixture("silent"), &dir, 1, quick(), &cancel);
        assert!(matches!(result, Err(Error::Cancelled)));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn pausing_freezes_the_process_and_resuming_continues_it() {
        let dir = temp("pause");
        let mut server = start("counter", &dir).expect("server starts");
        std::thread::sleep(Duration::from_millis(200));
        assert!(server.lines_seen() > 2);
        server.set_paused(true).expect("pause");
        assert!(server.is_paused());
        std::thread::sleep(Duration::from_millis(300));
        let frozen = server.lines_seen();
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(server.lines_seen(), frozen);
        server.set_paused(false).expect("resume");
        std::thread::sleep(Duration::from_millis(400));
        assert!(server.lines_seen() > frozen);
        server.set_paused(true).expect("pause again");
        assert_eq!(server.stop(), StopOutcome::Clean);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_long_pause_lets_the_server_run_briefly_to_keep_the_link_alive() {
        let dir = temp("pulse");
        let mut server = start("counter", &dir).expect("server starts");
        server.set_paused(true).expect("pause");
        std::thread::sleep(Duration::from_millis(300));
        let frozen = server.lines_seen();
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(server.lines_seen(), frozen);
        server.service_pause().expect("pulse on");
        std::thread::sleep(Duration::from_millis(100));
        server.service_pause().expect("still on");
        std::thread::sleep(Duration::from_millis(100));
        server.service_pause().expect("pulse off");
        std::thread::sleep(Duration::from_millis(200));
        let after = server.lines_seen();
        assert!(after > frozen);
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(server.lines_seen(), after);
        assert!(server.is_paused());
        assert_eq!(server.stop(), StopOutcome::Clean);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(windows)]
    #[test]
    fn closing_the_job_kills_the_child() {
        let mut child = fixture("silent")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .expect("spawn");
        let job = sys::Job::new().expect("job");
        job.assign(&child).expect("assign");
        assert!(matches!(child.try_wait(), Ok(None)));
        drop(job);
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            if matches!(child.try_wait(), Ok(Some(_))) {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = child.kill();
        panic!("the child outlived its job");
    }

    #[cfg(unix)]
    fn spawn_silent() -> std::process::Child {
        fixture("silent")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn")
    }

    #[cfg(unix)]
    #[test]
    fn reaps_a_server_left_behind_by_a_dead_client() {
        let root = temp("reap");
        let world = root.join("one");
        std::fs::create_dir_all(&world).unwrap_or_default();
        let mut child = spawn_silent();
        let mut gone = Command::new("true").spawn().expect("spawn");
        let dead_pid = gone.id();
        gone.wait().expect("wait");
        let record = PidRecord {
            server_pid: child.id(),
            client_pid: dead_pid,
            client_marker: "Thu Jan  1 00:00:00 1970 gone".into(),
            server_marker: process_marker(child.id()).expect("marker"),
        };
        let file = store_record(&world, &record).expect("pid file");
        assert_eq!(reap_orphans(&root), 1);
        assert!(!file.exists());
        let status = child.wait().expect("wait");
        assert!(!status.success());
        let _ = std::fs::remove_dir_all(root);
    }

    #[cfg(unix)]
    #[test]
    fn leaves_a_server_alone_while_its_client_is_alive() {
        let root = temp("reap-live");
        let world = root.join("one");
        std::fs::create_dir_all(&world).unwrap_or_default();
        let mut child = spawn_silent();
        let file = write_pid_file(&world, &child).expect("pid file");
        assert_eq!(reap_orphans(&root), 0);
        assert!(file.is_file());
        assert!(child.try_wait().expect("poll").is_none());
        assert!(left_running(&world));
        let _ = child.kill();
        let _ = child.wait();
        assert!(!left_running(&world));
        let _ = std::fs::remove_dir_all(root);
    }

    fn sample() -> PidRecord {
        PidRecord {
            server_pid: 200,
            client_pid: 100,
            client_marker: "Mon Nov  2 10:00:00 2026 mako-client".into(),
            server_marker: "Mon Nov  2 10:00:05 2026 java -jar server.jar".into(),
        }
    }

    #[test]
    fn the_pid_record_round_trips_and_rejects_garbage() {
        let record = sample();
        assert_eq!(PidRecord::parse(&record.render()), Some(record));
        assert_eq!(PidRecord::parse("200\nMon Nov 2 java\n"), None);
        assert_eq!(PidRecord::parse("x\n1\na\nb\n"), None);
        assert_eq!(PidRecord::parse(""), None);
    }

    #[test]
    fn a_server_is_reaped_only_when_its_client_is_dead() {
        let record = sample();
        let client_ok = |pid: u32| (pid == 100).then(|| record.client_marker.clone());
        assert!(record.client_alive(&client_ok));
        let reused = |pid: u32| (pid == 100).then(|| "Tue Nov  3 09:00:00 2026 other".to_string());
        assert!(!record.client_alive(&reused));
        assert!(!record.client_alive(&|_| None));
        let server_ok = |pid: u32| (pid == 200).then(|| record.server_marker.clone());
        assert!(record.server_alive(&server_ok));
        assert!(!record.server_alive(&reused));
    }

    #[test]
    fn a_running_server_marks_its_world_as_in_use_until_it_is_gone() {
        let dir = temp("in-use");
        assert!(!world_in_use(&dir));
        let server = start("normal", &dir).expect("server starts");
        assert!(world_in_use(&dir));
        assert!(!world_in_use(&dir.join("other")));
        assert_eq!(server.stop(), StopOutcome::Clean);
        assert!(!world_in_use(&dir));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_failed_start_releases_the_world() {
        let dir = temp("in-use-fail");
        assert!(start("crash", &dir).is_err());
        assert!(!world_in_use(&dir));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_tied_child_outlives_the_thread_that_started_it() {
        let (mut child, _keeper) = std::thread::spawn(|| {
            let mut command = fixture("silent");
            command
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            sys::spawn_tied(command).expect("spawn")
        })
        .join()
        .expect("thread");
        std::thread::sleep(Duration::from_millis(500));
        assert!(matches!(child.try_wait(), Ok(None)));
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn free_port_is_bindable_and_command_is_local() {
        let port = free_port().expect("port");
        assert!(port > 0);
        let config = ServerConfig {
            java: PathBuf::from("java"),
            jar: PathBuf::from("server.jar"),
            log_config: PathBuf::from("log4j2.xml"),
            world_dir: PathBuf::from("."),
            memory_mb: 1024,
        };
        let args: Vec<String> = command(&config)
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert!(args.contains(&"-Xmx1024M".to_string()));
        assert!(
            args.iter()
                .any(|a| a.starts_with("-Dlog4j.configurationFile="))
        );
        assert_eq!(args.last().map(String::as_str), Some("nogui"));
    }
}
