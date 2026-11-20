use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mako_auth::{Auth, AuthError, Endpoints, GameSession, Me, Secret};
use serde::{Deserialize, Serialize};

use crate::keychain::valid_profile_id;

const MAX_FILE_BYTES: u64 = 16 * 1024;
const MAX_PLAYERS: usize = 32;
const RECHECK_AFTER: Duration = Duration::from_secs(5 * 60);
const FORCE_RECHECK_AFTER: Duration = Duration::from_secs(5);
const TOKEN_REUSE: Duration = Duration::from_secs(50 * 60);

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
struct Cache {
    gate: Option<bool>,
    beta: BTreeMap<String, bool>,
}

impl Cache {
    fn load(path: &Path) -> Self {
        let mut bytes = Vec::new();
        let read =
            File::open(path).and_then(|file| file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes));
        if read.is_err() || bytes.len() as u64 > MAX_FILE_BYTES {
            return Self::default();
        }
        let mut cache: Self = serde_json::from_slice(&bytes).unwrap_or_default();
        cache.beta.retain(|uuid, _| valid_profile_id(uuid));
        while cache.beta.len() > MAX_PLAYERS {
            cache.beta.pop_last();
        }
        cache
    }

    fn save(&self, path: &Path) -> std::io::Result<()> {
        let bytes = serde_json::to_vec_pretty(self)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let temporary = path.with_extension("tmp");
        let mut file = File::create(&temporary)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(temporary, path)
    }
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Open,
    Checking,
    Locked,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub struct View {
    pub state: State,
    pub offline: bool,
}

struct Inner {
    cache: Cache,
    uuid: Option<String>,
    checking: bool,
    offline: bool,
    round: u64,
    started: Option<Instant>,
    token: Option<(Secret, Instant)>,
}

impl Inner {
    fn state(&self) -> State {
        let Some(uuid) = self.uuid.as_deref() else {
            return State::Open;
        };
        let known = self.cache.beta.get(uuid).copied();
        match (self.cache.gate, known) {
            (Some(false), _) | (Some(true), Some(true)) => State::Open,
            (Some(true), None) if self.checking => State::Checking,
            (Some(true), _) => State::Locked,
            (None, _) if self.checking => State::Checking,
            (None, _) => State::Open,
        }
    }
}

pub struct Beta {
    endpoints: Endpoints,
    path: Option<PathBuf>,
    inner: Mutex<Inner>,
}

impl Beta {
    pub fn new(endpoints: Endpoints, path: Option<PathBuf>) -> Self {
        let cache = path.as_deref().map(Cache::load).unwrap_or_default();
        Self {
            endpoints,
            path,
            inner: Mutex::new(Inner {
                cache,
                uuid: None,
                checking: false,
                offline: false,
                round: 0,
                started: None,
                token: None,
            }),
        }
    }

    fn with<T>(&self, action: impl FnOnce(&mut Inner) -> T) -> Option<T> {
        self.inner.lock().ok().map(|mut inner| action(&mut inner))
    }

    pub fn view(&self) -> View {
        self.with(|inner| View {
            state: inner.state(),
            offline: inner.offline,
        })
        .unwrap_or(View {
            state: State::Open,
            offline: false,
        })
    }

    pub fn forget(&self) {
        self.with(|inner| {
            inner.round += 1;
            inner.uuid = None;
            inner.token = None;
            inner.checking = false;
            inner.offline = false;
            inner.started = None;
        });
    }

    pub fn start(self: &Arc<Self>, session: GameSession, force: bool) {
        let Some((round, held)) = self.begin(&session.uuid, force) else {
            return;
        };
        let beta = self.clone();
        std::thread::spawn(move || beta.check(round, &session, held));
    }

    fn begin(&self, uuid: &str, force: bool) -> Option<(u64, Option<Secret>)> {
        self.with(|inner| {
            let same = inner.uuid.as_deref() == Some(uuid);
            let wait = if force {
                FORCE_RECHECK_AFTER
            } else {
                RECHECK_AFTER
            };
            if same && (inner.checking || inner.started.is_some_and(|at| at.elapsed() < wait)) {
                return None;
            }
            if !same {
                inner.token = None;
                inner.uuid = Some(uuid.to_string());
            }
            inner.round += 1;
            inner.checking = true;
            inner.started = Some(Instant::now());
            let held = inner
                .token
                .as_ref()
                .filter(|(_, at)| at.elapsed() < TOKEN_REUSE)
                .map(|(token, _)| token.clone());
            Some((inner.round, held))
        })
        .flatten()
    }

    fn apply(&self, round: u64, change: impl FnOnce(&mut Inner)) {
        let saved = self
            .with(|inner| {
                if inner.round != round {
                    return None;
                }
                change(inner);
                Some(inner.cache.clone())
            })
            .flatten();
        if let (Some(cache), Some(path)) = (saved, self.path.as_deref()) {
            let _ = cache.save(path);
        }
    }

    fn check(&self, round: u64, session: &GameSession, held: Option<Secret>) {
        let mut offline = true;
        if let Ok(auth) = Auth::new(self.endpoints.clone())
            && let Ok(config) = auth.backend_config()
        {
            self.apply(round, |inner| inner.cache.gate = Some(config.beta_gate));
            offline = false;
            match fetch_me(&auth, session, held) {
                Ok((me, token)) => self.apply(round, |inner| {
                    inner
                        .cache
                        .beta
                        .insert(session.uuid.clone(), me.has("beta"));
                    inner.token = Some((token, Instant::now()));
                }),
                Err(_) => offline = true,
            }
        }
        self.apply(round, |inner| {
            inner.checking = false;
            inner.offline = offline;
        });
    }
}

fn fetch_me(
    auth: &Auth,
    session: &GameSession,
    held: Option<Secret>,
) -> Result<(Me, Secret), AuthError> {
    let own = |me: Me| {
        if me.uuid == session.uuid {
            Ok(me)
        } else {
            Err(AuthError::InvalidSession)
        }
    };
    if let Some(token) = held {
        match auth.backend_me(&token).and_then(own) {
            Ok(me) => return Ok((me, token)),
            Err(AuthError::InvalidSession) => {}
            Err(error) => return Err(error),
        }
    }
    let token = auth.backend_login(session)?;
    let me = auth.backend_me(&token).and_then(own)?;
    Ok((me, token))
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use serde_json::json;

    use super::*;

    const UUID: &str = "069a79f444e94726a5befca90e38aaf5";
    const SERVER_ID: &str = "0123456789abcdef0123456789abcdef01234567";

    fn session() -> GameSession {
        GameSession {
            name: "Notch".into(),
            uuid: UUID.into(),
            access_token: Secret::new("MC-TOKEN".into()),
        }
    }

    fn serve(handler: impl Fn(&str) -> (u16, String) + Send + 'static) -> String {
        use std::io::{BufRead, BufReader, Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let path = line.split_whitespace().nth(1).unwrap_or("").to_string();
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
                let (status, reply) = handler(&path);
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} Mock
Content-Length: {}
Connection: close

{reply}",
                    reply.len()
                );
            }
        });
        base
    }

    fn reply(path: &str, gate: bool, beta: bool, logins: &AtomicUsize) -> (u16, String) {
        match path {
            "/v1/config" => (200, json!({"beta_gate": gate}).to_string()),
            "/v1/login/start" => {
                logins.fetch_add(1, Ordering::SeqCst);
                (200, json!({"server_id": SERVER_ID}).to_string())
            }
            "/session/minecraft/join" => (204, String::new()),
            "/v1/login/finish" => (200, json!({"token": "m1.a.b"}).to_string()),
            "/v1/me" => {
                let items = if beta { json!(["beta"]) } else { json!([]) };
                let body =
                    json!({"uuid": UUID, "name": "Notch", "entitlements": items, "cosmetics": []});
                (200, body.to_string())
            }
            other => panic!("unexpected {other}"),
        }
    }

    fn backend(gate: bool, beta: bool) -> String {
        let logins = AtomicUsize::new(0);
        serve(move |path| reply(path, gate, beta, &logins))
    }

    fn beta_for(base: &str, path: Option<PathBuf>) -> Beta {
        Beta::new(Endpoints::local(base), path)
    }

    fn run(beta: &Beta, force: bool) {
        let (round, held) = beta.begin(UUID, force).unwrap();
        beta.check(round, &session(), held);
    }

    fn views(state: State, offline: bool) -> View {
        View { state, offline }
    }

    #[test]
    fn gate_off_never_locks_and_primes_the_cache() {
        let server = backend(false, false);
        let beta = beta_for(&server, None);
        assert_eq!(beta.view(), views(State::Open, false));
        beta.begin(UUID, false).unwrap();
        assert_eq!(beta.view(), views(State::Checking, false));
        beta.forget();
        run(&beta, false);
        assert_eq!(beta.view(), views(State::Open, false));
        assert_eq!(
            beta.with(|i| i.cache.beta.get(UUID).copied()).unwrap(),
            Some(false)
        );
    }

    #[test]
    fn gate_on_locks_without_beta_and_opens_with_it() {
        let server = backend(true, false);
        let beta = beta_for(&server, None);
        run(&beta, false);
        assert_eq!(beta.view(), views(State::Locked, false));
        let server = backend(true, true);
        let beta = beta_for(&server, None);
        run(&beta, false);
        assert_eq!(beta.view(), views(State::Open, false));
    }

    #[test]
    fn gate_on_waits_for_the_first_answer_instead_of_flashing_locked() {
        let server = backend(true, true);
        let beta = beta_for(&server, None);
        beta.with(|i| i.cache.gate = Some(true));
        beta.begin(UUID, false).unwrap();
        assert_eq!(beta.view(), views(State::Checking, false));
    }

    #[test]
    fn an_unreachable_backend_keeps_verified_players_in_and_never_locks_a_closed_gate() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("entitlements.json");
        let server = backend(true, true);
        run(&beta_for(&server, Some(path.clone())), false);

        let down = beta_for("http://127.0.0.1:9", Some(path.clone()));
        run(&down, false);
        assert_eq!(down.view(), views(State::Open, true));

        let stranger = beta_for("http://127.0.0.1:9", None);
        run(&stranger, false);
        assert_eq!(stranger.view(), views(State::Open, true));

        let server = backend(true, false);
        let other = dir.path().join("other.json");
        run(&beta_for(&server, Some(other.clone())), false);
        let down = beta_for("http://127.0.0.1:9", Some(other));
        run(&down, false);
        assert_eq!(down.view(), views(State::Locked, true));
    }

    #[test]
    fn the_cache_is_bounded_and_ignores_bad_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("entitlements.json");
        assert_eq!(Cache::load(&path), Cache::default());
        fs::write(&path, "not json").unwrap();
        assert_eq!(Cache::load(&path), Cache::default());
        fs::write(&path, vec![b' '; MAX_FILE_BYTES as usize + 1]).unwrap();
        assert_eq!(Cache::load(&path), Cache::default());
        let mut cache = Cache {
            gate: Some(true),
            ..Cache::default()
        };
        for index in 0..MAX_PLAYERS + 5 {
            cache.beta.insert(format!("{index:032x}"), true);
        }
        cache.beta.insert("../evil".into(), true);
        cache.save(&path).unwrap();
        let loaded = Cache::load(&path);
        assert_eq!(loaded.beta.len(), MAX_PLAYERS);
        assert!(!loaded.beta.contains_key("../evil"));
        assert_eq!(loaded.gate, Some(true));
    }

    #[test]
    fn rechecks_are_throttled_and_reuse_the_token() {
        let logins = Arc::new(AtomicUsize::new(0));
        let counter = logins.clone();
        let base = serve(move |path| reply(path, true, true, &counter));
        let beta = beta_for(&base, None);
        run(&beta, false);
        assert!(beta.begin(UUID, false).is_none());
        assert!(beta.begin(UUID, true).is_none());
        beta.with(|i| i.started = Some(Instant::now() - FORCE_RECHECK_AFTER));
        run(&beta, true);
        assert_eq!(logins.load(Ordering::SeqCst), 1);
        beta.forget();
        assert_eq!(beta.view(), views(State::Open, false));
        run(&beta, false);
        assert_eq!(logins.load(Ordering::SeqCst), 2);
    }
}
