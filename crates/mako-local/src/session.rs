use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread::JoinHandle;

use crate::download::{Phase, Progress, ensure_java, ensure_server};
use crate::error::{Error, Result};
use crate::eula::{Acceptance, EulaStore};
use crate::fetch::{Fetch, HttpFetch};
use crate::fsutil::now_ms;
use crate::manifest::platform_key;
use crate::paths::Dirs;
use crate::server::{LocalServer, ServerConfig, Timeouts, free_port, reap_orphans};
use crate::worlds::WorldStore;

const MEMORY_MB: u32 = 1024;
const PORT_ATTEMPTS: usize = 3;

pub enum Event {
    Progress(Progress),
    Ready(Box<LocalServer>),
    Failed(String),
}

pub struct LaunchRequest {
    pub world_id: String,
    pub player_name: String,
    pub proof: Acceptance,
}

pub struct Launch {
    events: Receiver<Event>,
    cancel: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl Launch {
    pub fn poll(&self) -> Option<Event> {
        match self.events.try_recv() {
            Ok(event) => Some(event),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Event::Failed("The launch stopped.".into())),
        }
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn abandon(mut self) -> Option<JoinHandle<()>> {
        self.cancel();
        self.handle.take()
    }
}

impl Drop for Launch {
    fn drop(&mut self) {
        self.cancel();
    }
}

#[derive(Clone)]
pub struct Local {
    dirs: Dirs,
    worlds: WorldStore,
    eula: EulaStore,
    fetch: Arc<dyn Fetch>,
}

pub(crate) fn valid_player_name(name: &str) -> bool {
    (1..=16).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

impl Local {
    pub fn new(root: impl Into<std::path::PathBuf>, fetch: Arc<dyn Fetch>) -> Self {
        let dirs = Dirs::new(root);
        let reaped = reap_orphans(&dirs.worlds_dir());
        if reaped > 0 {
            log::warn!("stopped {reaped} local server(s) left behind by an earlier crash");
        }
        Self {
            worlds: WorldStore::new(dirs.worlds_dir()),
            eula: EulaStore::new(dirs.eula_marker()),
            dirs,
            fetch,
        }
    }

    pub fn official(root: impl Into<std::path::PathBuf>) -> Self {
        Self::new(root, Arc::new(HttpFetch::new()))
    }

    pub fn dirs(&self) -> &Dirs {
        &self.dirs
    }

    pub fn worlds(&self) -> &WorldStore {
        &self.worlds
    }

    pub fn eula(&self) -> &EulaStore {
        &self.eula
    }

    pub fn launch(&self, request: LaunchRequest, previous: Option<JoinHandle<()>>) -> Launch {
        let (sender, events) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let local = self.clone();
        let flag = cancel.clone();
        let spawned = std::thread::Builder::new()
            .name("mako-local-launch".into())
            .spawn(move || {
                if let Some(previous) = previous {
                    let _ = previous.join();
                }
                let result = local.run(&request, &flag, &sender);
                let event = match result {
                    Ok(server) => Event::Ready(Box::new(server)),
                    Err(error) => Event::Failed(error.to_string()),
                };
                let _ = sender.send(event);
            });
        if spawned.is_err() {
            let (failed, events) = channel();
            let _ = failed.send(Event::Failed("Could not start the launch.".into()));
            return Launch {
                events,
                cancel,
                handle: None,
            };
        }
        Launch {
            events,
            cancel,
            handle: spawned.ok(),
        }
    }

    fn run(
        &self,
        request: &LaunchRequest,
        cancel: &AtomicBool,
        sender: &Sender<Event>,
    ) -> Result<LocalServer> {
        let mut report = |progress: Progress| {
            let _ = sender.send(Event::Progress(progress));
        };
        let files = ensure_server(&self.dirs, &*self.fetch, cancel, &mut report)?;
        let java = ensure_java(
            &self.dirs,
            &*self.fetch,
            platform_key(),
            cancel,
            &mut report,
        )?;
        report(Progress {
            phase: Phase::Starting,
            done: 0,
            total: 0,
        });
        let mut attempt = 0;
        loop {
            attempt += 1;
            let port = free_port()?;
            let (world_dir, info) = self
                .worlds
                .prepare(&request.world_id, port, &request.proof)?;
            let config = ServerConfig {
                java: java.clone(),
                jar: files.jar.clone(),
                log_config: files.log_config.clone(),
                world_dir,
                memory_mb: MEMORY_MB,
            };
            match LocalServer::start(&config, port, Timeouts::default(), cancel) {
                Ok(mut server) => {
                    self.worlds.mark_played(&request.world_id, now_ms())?;
                    if info.allow_cheats && valid_player_name(&request.player_name) {
                        server.send(&format!("op {}", request.player_name))?;
                    }
                    server.set_world_name(info.name);
                    return Ok(server);
                }
                Err(Error::PortInUse) if attempt < PORT_ATTEMPTS => {}
                Err(error) => return Err(error),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::eula::EULA_URL;

    #[test]
    fn player_names_follow_the_minecraft_rule() {
        assert!(valid_player_name("Notch_1"));
        assert!(!valid_player_name(""));
        assert!(!valid_player_name("seventeen_chars_x"));
        assert!(!valid_player_name("bad name"));
        assert!(!valid_player_name("x\nstop"));
        assert!(EULA_URL.starts_with("https://"));
    }

    struct Blocking {
        entered: Mutex<Sender<()>>,
        release: Mutex<Receiver<()>>,
    }

    impl Fetch for Blocking {
        fn fetch(&self, _: &str, _: &mut dyn std::io::Write) -> Result<()> {
            if let Ok(entered) = self.entered.lock() {
                let _ = entered.send(());
            }
            if let Ok(release) = self.release.lock() {
                let _ = release.recv();
            }
            Err(Error::Network("blocked".into()))
        }
    }

    #[test]
    fn an_abandoned_launch_hands_back_its_thread() {
        let root = crate::testing::temp_dir("abandon");
        let (entered_tx, entered) = channel();
        let (release_tx, release) = channel();
        let fetch = Blocking {
            entered: Mutex::new(entered_tx),
            release: Mutex::new(release),
        };
        let local = Local::new(&root, Arc::new(fetch));
        let request = LaunchRequest {
            world_id: "one".into(),
            player_name: "Steve".into(),
            proof: local.eula().accept().expect("accept"),
        };
        let launch = local.launch(request, None);
        entered
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("the launch reaches the download");
        let handle = launch.abandon().expect("a handle");
        assert!(!handle.is_finished());
        let _ = release_tx.send(());
        handle.join().expect("the launch thread ends");
        let _ = std::fs::remove_dir_all(root);
    }
}
