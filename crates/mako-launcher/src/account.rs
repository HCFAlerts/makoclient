use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine;
use mako_auth::{Account, Auth, AuthError, Endpoints, GameSession};
use serde::Serialize;

use crate::keychain::TokenStore;

pub const DEFAULT_CLIENT_ID: &str = "da60a994-91b6-429f-b875-ae0dbd7a5baa";
const REFRESH_MARGIN: Duration = Duration::from_secs(60 * 60);
const MAX_SKIN_BYTES: u64 = 256 * 1024;
const NO_SIGN_IN: &str =
    "This build of the launcher has no Microsoft sign-in, so it cannot start the game.";
const SIGN_IN_TO_PLAY: &str =
    "Sign in with a Microsoft account that owns Minecraft: Java Edition to play.";

fn valid_client_id(id: &str) -> bool {
    let groups: Vec<&str> = id.split('-').collect();
    groups.len() == 5
        && groups
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(group, len)| group.len() == len && group.bytes().all(|c| c.is_ascii_hexdigit()))
}

pub fn client_id(built_in: Option<&str>, runtime: Option<&str>) -> Option<String> {
    let id = match runtime.map(str::trim).filter(|id| !id.is_empty()) {
        Some(id) => id,
        None => built_in.map_or(DEFAULT_CLIENT_ID, str::trim),
    };
    valid_client_id(id).then(|| id.to_ascii_lowercase())
}

pub const DEV_BUILD: bool = cfg!(feature = "dev");

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(tag = "phase", rename_all = "snake_case")]
pub enum Phase {
    SignedOut,
    Starting,
    Browser,
    Waiting {
        user_code: String,
        verification_uri: String,
    },
    Checking,
    SignedIn {
        name: String,
        uuid: String,
        head: Option<String>,
    },
    Failed {
        message: String,
    },
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct View {
    pub available: bool,
    pub dev_build: bool,
    pub warning: Option<String>,
    #[serde(flatten)]
    pub phase: Phase,
}

struct Inner {
    phase: Phase,
    account: Option<Account>,
    attempt: u64,
    cancel: Arc<AtomicBool>,
    warning: Option<String>,
}

pub struct Accounts {
    client_id: Option<String>,
    dev_build: bool,
    endpoints: Endpoints,
    store: TokenStore,
    skin_cache: Option<PathBuf>,
    inner: Mutex<Inner>,
}

fn read_cached_skin(path: &Path) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(MAX_SKIN_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= MAX_SKIN_BYTES).then_some(bytes)
}

fn cache_skin(path: &Path, skin: &[u8]) {
    if skin.len() as u64 > MAX_SKIN_BYTES {
        return;
    }
    if let Some(parent) = path.parent()
        && std::fs::create_dir_all(parent).is_ok()
    {
        let _ = std::fs::write(path, skin);
    }
}

fn head_data_url(skin: &[u8]) -> Option<String> {
    let image = mako_assets::decode_png(skin).ok()?;
    if image.width != 64 || !(image.height == 64 || image.height == 32) {
        return None;
    }
    let pixel = |x: usize, y: usize| {
        let at = (y * 64 + x) * 4;
        image.rgba.get(at..at + 4)
    };
    let mut rgba = Vec::with_capacity(8 * 8 * 4);
    for y in 0..8 {
        for x in 0..8 {
            let face = pixel(8 + x, 8 + y)?;
            let hat = pixel(40 + x, 8 + y)?;
            rgba.extend_from_slice(if hat[3] > 0 { hat } else { face });
        }
    }
    for alpha in rgba.iter_mut().skip(3).step_by(4) {
        *alpha = 255;
    }
    let png = mako_assets::encode_png(&mako_assets::Image {
        width: 8,
        height: 8,
        rgba,
    })
    .ok()?;
    Some(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png)
    ))
}

fn open_microsoft(url: &str) -> Result<(), AuthError> {
    let url = url::Url::parse(url).map_err(|_| AuthError::BrowserUnavailable)?;
    let microsoft = matches!(
        (url.host_str(), url.path()),
        (
            Some("login.microsoftonline.com"),
            "/consumers/oauth2/v2.0/authorize"
        ) | (
            Some("www.microsoft.com" | "microsoft.com"),
            "/link" | "/devicelogin"
        ) | (Some("aka.ms"), "/devicelogin")
    );
    if !microsoft
        || url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return Err(AuthError::BrowserUnavailable);
    }
    let mut command = if cfg!(windows) {
        let mut command = Command::new("rundll32");
        command.arg("url.dll,FileProtocolHandler");
        command
    } else if cfg!(target_os = "macos") {
        Command::new("open")
    } else {
        Command::new("xdg-open")
    };
    let mut child = command
        .arg(url.as_str())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| AuthError::BrowserUnavailable)?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

impl Accounts {
    pub fn new(
        client_id: Option<String>,
        dev_build: bool,
        endpoints: Endpoints,
        store: TokenStore,
        skin_cache: Option<PathBuf>,
    ) -> Self {
        Self {
            client_id,
            dev_build,
            endpoints,
            store,
            skin_cache,
            inner: Mutex::new(Inner {
                phase: Phase::SignedOut,
                account: None,
                attempt: 0,
                cancel: Arc::new(AtomicBool::new(false)),
                warning: None,
            }),
        }
    }

    fn with<T>(&self, action: impl FnOnce(&mut Inner) -> T) -> Option<T> {
        self.inner.lock().ok().map(|mut inner| action(&mut inner))
    }

    pub fn view(&self) -> View {
        let (phase, warning) = self
            .with(|inner| (inner.phase.clone(), inner.warning.clone()))
            .unwrap_or((Phase::SignedOut, None));
        View {
            available: self.client_id.is_some(),
            dev_build: self.dev_build,
            warning,
            phase,
        }
    }

    pub fn launch_session(&self) -> Result<Option<GameSession>, String> {
        if self.dev_build
            && !self
                .with(|inner| matches!(inner.phase, Phase::SignedIn { .. }))
                .unwrap_or(false)
        {
            return Ok(None);
        }
        self.session_for_launch().map(Some)
    }

    fn auth(&self) -> Result<Auth, AuthError> {
        Auth::new(self.endpoints.clone())
    }

    fn head(&self, skin_url: &str) -> Option<String> {
        let hash = mako_auth::texture_hash(skin_url)?;
        let cached = self
            .skin_cache
            .as_ref()
            .map(|dir| dir.join(format!("{hash}.png")));
        if let Some(head) = cached
            .as_deref()
            .and_then(read_cached_skin)
            .and_then(|skin| head_data_url(&skin))
        {
            return Some(head);
        }
        let skin = self.auth().ok()?.fetch_skin(skin_url).ok()?;
        let head = head_data_url(&skin)?;
        if let Some(path) = cached {
            cache_skin(&path, &skin);
        }
        Some(head)
    }

    fn next_attempt(&self, phase: Phase) -> Option<(u64, Arc<AtomicBool>)> {
        self.with(|inner| {
            inner.cancel.store(true, Ordering::SeqCst);
            inner.cancel = Arc::new(AtomicBool::new(false));
            inner.attempt += 1;
            inner.phase = phase;
            (inner.attempt, inner.cancel.clone())
        })
    }

    fn set_phase(&self, attempt: u64, phase: Phase) -> bool {
        self.with(|inner| {
            if inner.attempt != attempt {
                return false;
            }
            inner.phase = phase;
            true
        })
        .unwrap_or(false)
    }

    fn signed_in(&self, attempt: u64, account: Account) {
        let warning = self
            .store
            .save(&account.refresh_token)
            .err()
            .map(|_| "Your sign-in could not be saved in the system keychain, so you will need to sign in again next time.".to_string());
        let head = account
            .profile
            .skin_url
            .as_deref()
            .and_then(|url| self.head(url));
        self.with(|inner| {
            if inner.attempt != attempt {
                return;
            }
            inner.phase = Phase::SignedIn {
                name: account.profile.name.clone(),
                uuid: account.profile.uuid.clone(),
                head,
            };
            inner.account = Some(account);
            inner.warning = warning;
        });
    }

    fn failed(&self, attempt: u64, error: &AuthError) {
        if *error == AuthError::SignInExpired {
            let _ = self.store.delete();
        }
        self.with(|inner| {
            if inner.attempt == attempt {
                inner.account = None;
                inner.phase = if *error == AuthError::Cancelled {
                    Phase::SignedOut
                } else {
                    Phase::Failed {
                        message: error.to_string(),
                    }
                };
            }
        });
    }

    pub fn sign_in(self: &Arc<Self>, via_link: bool) -> Result<(), String> {
        self.sign_in_with(via_link, open_microsoft)
    }

    fn sign_in_with(
        self: &Arc<Self>,
        via_link: bool,
        open: impl FnOnce(&str) -> Result<(), AuthError> + Send + 'static,
    ) -> Result<(), String> {
        let client_id = self.client_id.clone().ok_or(NO_SIGN_IN)?;
        let (attempt, cancel) = self
            .next_attempt(Phase::Starting)
            .ok_or("Sign-in state is unavailable.")?;
        let accounts = self.clone();
        std::thread::spawn(move || {
            let run = || -> Result<Account, AuthError> {
                let auth = accounts.auth()?;
                let cancelled = || cancel.load(Ordering::SeqCst);
                let tokens = if via_link {
                    let code = auth.start_device_code(&client_id)?;
                    if !accounts.set_phase(
                        attempt,
                        Phase::Waiting {
                            user_code: code.user_code.clone(),
                            verification_uri: code.verification_uri.clone(),
                        },
                    ) {
                        return Err(AuthError::Cancelled);
                    }
                    let _ = open(&code.verification_uri);
                    auth.wait_for_device_code(&client_id, &code, &cancelled)?
                } else {
                    let sign_in = auth.start_browser_sign_in(&client_id)?;
                    if !accounts.set_phase(attempt, Phase::Browser) {
                        return Err(AuthError::Cancelled);
                    }
                    open(sign_in.authorization_url().as_str())?;
                    auth.finish_browser_sign_in(&client_id, sign_in, &cancelled)?
                };
                accounts.set_phase(attempt, Phase::Checking);
                auth.complete_sign_in(tokens)
            };
            match run() {
                Ok(account) => accounts.signed_in(attempt, account),
                Err(error) => accounts.failed(attempt, &error),
            }
        });
        Ok(())
    }

    pub fn cancel_sign_in(&self) {
        self.with(|inner| {
            if matches!(
                inner.phase,
                Phase::Starting | Phase::Browser | Phase::Waiting { .. }
            ) {
                inner.cancel.store(true, Ordering::SeqCst);
                inner.attempt += 1;
                inner.phase = Phase::SignedOut;
            }
        });
    }

    pub fn sign_out(&self) -> Result<(), String> {
        self.next_attempt(Phase::SignedOut);
        self.with(|inner| {
            inner.account = None;
            inner.warning = None;
        });
        self.store
            .delete()
            .map_err(|_| "The saved sign-in could not be removed from the system keychain.".into())
    }

    pub fn restore(self: &Arc<Self>) {
        let Some(client_id) = self.client_id.clone() else {
            return;
        };
        let Ok(Some(token)) = self.store.load() else {
            return;
        };
        let Some((attempt, _)) = self.next_attempt(Phase::Checking) else {
            return;
        };
        let accounts = self.clone();
        std::thread::spawn(move || {
            match accounts
                .auth()
                .and_then(|auth| auth.refresh_account(&client_id, &token))
            {
                Ok(account) => accounts.signed_in(attempt, account),
                Err(error) => accounts.failed(attempt, &error),
            }
        });
    }

    fn session_for_launch(&self) -> Result<GameSession, String> {
        let client_id = self.client_id.clone().ok_or(NO_SIGN_IN)?;
        let busy = self
            .with(|inner| {
                matches!(
                    inner.phase,
                    Phase::Starting | Phase::Browser | Phase::Waiting { .. } | Phase::Checking
                )
            })
            .unwrap_or(true);
        if busy {
            return Err("Finish signing in first.".into());
        }
        let (attempt, current) = self
            .with(|inner| (inner.attempt, inner.account.clone()))
            .ok_or("Sign-in state is unavailable.")?;
        let result = (|| -> Result<Account, AuthError> {
            let auth = self.auth()?;
            match current {
                Some(account) if !account.expires_within(REFRESH_MARGIN) => {
                    let profile = auth.check_owner(&account.minecraft_token)?;
                    Ok(Account { profile, ..account })
                }
                Some(account) => auth.refresh_account(&client_id, &account.refresh_token),
                None => {
                    let token = self
                        .store
                        .load()
                        .ok()
                        .flatten()
                        .ok_or(AuthError::NotConfigured)?;
                    auth.refresh_account(&client_id, &token)
                }
            }
        })();
        match result {
            Ok(account) => {
                let session = GameSession::from_account(&account);
                let rotated = self
                    .with(|inner| inner.account.as_ref().map(|a| a.refresh_token.clone()))
                    .flatten()
                    .is_none_or(|old| old != account.refresh_token);
                if rotated {
                    self.signed_in(attempt, account);
                } else {
                    self.with(|inner| {
                        if inner.attempt == attempt {
                            inner.account = Some(account);
                        }
                    });
                }
                Ok(session)
            }
            Err(AuthError::NotConfigured) => Err(SIGN_IN_TO_PLAY.into()),
            Err(AuthError::Offline) => Err(format!("{} {SIGN_IN_TO_PLAY}", AuthError::Offline)),
            Err(error) => {
                self.failed(attempt, &error);
                Err(error.to_string())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use serde_json::json;

    use super::*;
    use crate::keychain::tests::MemoryItems;

    #[test]
    fn client_id_defaults_to_ours_and_can_be_overridden_or_disabled() {
        assert_eq!(client_id(None, None).as_deref(), Some(DEFAULT_CLIENT_ID));
        assert_eq!(client_id(Some(""), None), None);
        assert_eq!(client_id(Some("not-a-guid"), None), None);
        assert_eq!(
            client_id(None, Some("11111111-2222-3333-4444-555555555555")).as_deref(),
            Some("11111111-2222-3333-4444-555555555555")
        );
        assert_eq!(client_id(Some(""), Some("  ")), None);
        assert_eq!(
            client_id(None, Some("")).as_deref(),
            Some(DEFAULT_CLIENT_ID)
        );
        assert_eq!(client_id(None, Some("x")), None);
    }

    #[test]
    fn only_dev_builds_start_the_game_without_an_owner() {
        assert_eq!(DEV_BUILD, cfg!(feature = "dev"));
        let store = || TokenStore::new(Box::new(MemoryItems::default()));
        let normal = Accounts::new(None, false, Endpoints::default(), store(), None);
        assert_eq!(normal.launch_session(), Err(NO_SIGN_IN.to_string()));
        assert!(!normal.view().dev_build);
        let signed_out = Accounts::new(
            Some(DEFAULT_CLIENT_ID.into()),
            false,
            Endpoints::default(),
            store(),
            None,
        );
        assert_eq!(
            signed_out.launch_session(),
            Err(SIGN_IN_TO_PLAY.to_string())
        );
        let dev = Accounts::new(None, true, Endpoints::default(), store(), None);
        assert_eq!(dev.launch_session(), Ok(None));
        assert!(dev.view().dev_build);
    }

    fn png(width: u32, height: u32, color: impl Fn(usize, usize) -> [u8; 4]) -> Vec<u8> {
        let mut rgba = Vec::new();
        for y in 0..height as usize {
            for x in 0..width as usize {
                rgba.extend_from_slice(&color(x, y));
            }
        }
        mako_assets::encode_png(&mako_assets::Image {
            width,
            height,
            rgba,
        })
        .unwrap()
    }

    #[test]
    fn skin_head_uses_the_face_with_the_hat_layer_on_top() {
        let skin = png(64, 64, |x, y| match (x, y) {
            (40, 8) => [1, 2, 3, 255],
            (8..16, 8..16) => [200, 100, 50, 255],
            _ => [0, 0, 0, 0],
        });
        let url = head_data_url(&skin).unwrap();
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(url.strip_prefix("data:image/png;base64,").unwrap())
            .unwrap();
        let head = mako_assets::decode_png(&bytes).unwrap();
        assert_eq!((head.width, head.height), (8, 8));
        assert_eq!(&head.rgba[..4], &[1, 2, 3, 255]);
        assert_eq!(&head.rgba[4..8], &[200, 100, 50, 255]);
        assert!(head_data_url(&png(32, 32, |_, _| [0; 4])).is_none());
        assert!(head_data_url(b"not a png").is_none());
    }

    fn skin(face: [u8; 4]) -> Vec<u8> {
        png(64, 64, |x, y| match (x, y) {
            (8..16, 8..16) => face,
            _ => [0, 0, 0, 0],
        })
    }

    fn head_color(head: &str) -> [u8; 4] {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(head.strip_prefix("data:image/png;base64,").unwrap())
            .unwrap();
        let image = mako_assets::decode_png(&bytes).unwrap();
        image.rgba[..4].try_into().unwrap()
    }

    #[test]
    fn skins_are_cached_by_texture_hash_and_reused_without_a_download() {
        let mock = mock(true);
        let cache = std::env::temp_dir().join(format!("mako-skin-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&cache);
        let accounts = Accounts::new(
            None,
            false,
            Endpoints::local(&mock.base),
            TokenStore::new(Box::new(MemoryItems::default())),
            Some(cache.clone()),
        );
        let fetched = accounts
            .head("https://textures.minecraft.net/texture/abc123")
            .unwrap();
        assert_eq!(head_color(&fetched), [9, 8, 7, 255]);
        assert_eq!(
            std::fs::read(cache.join("abc123.png")).unwrap(),
            skin([9, 8, 7, 255])
        );
        std::fs::write(cache.join("cafe.png"), skin([1, 1, 1, 255])).unwrap();
        let cached = accounts
            .head("https://textures.minecraft.net/texture/cafe")
            .unwrap();
        assert_eq!(head_color(&cached), [1, 1, 1, 255]);
        assert!(
            accounts
                .head("https://textures.minecraft.net/texture/beef")
                .is_none()
        );
        assert!(!cache.join("beef.png").exists());
        assert!(
            accounts
                .head("https://evil.example/texture/abc123")
                .is_none()
        );
        let _ = std::fs::remove_dir_all(&cache);
    }

    struct Mock {
        base: String,
    }

    fn mock(owns: bool) -> Mock {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            use std::io::{BufRead, BufReader, Read, Write};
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
                let reply = match path.as_str() {
                    "/oauth2/v2.0/devicecode" => {
                        json!({"device_code": "D", "user_code": "ABCD", "verification_uri": "https://www.microsoft.com/link", "expires_in": 60, "interval": 0})
                    }
                    "/oauth2/v2.0/token" => {
                        json!({"access_token": "MS", "refresh_token": format!("R{}", body.len())})
                    }
                    "/user/authenticate" | "/xsts/authorize" => {
                        json!({"Token": "X", "DisplayClaims": {"xui": [{"uhs": "U"}]}})
                    }
                    "/authentication/login_with_xbox" => {
                        json!({"access_token": "MC", "expires_in": 86400})
                    }
                    "/entitlements/mcstore" if owns => {
                        json!({"items": [{"name": "game_minecraft"}]})
                    }
                    "/entitlements/mcstore" => json!({"items": []}),
                    _ => {
                        json!({"id": "069a79f444e94726a5befca90e38aaf5", "name": "Notch", "skins": []})
                    }
                };
                let body = if path == "/texture/abc123" {
                    skin([9, 8, 7, 255])
                } else {
                    reply.to_string().into_bytes()
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(&body);
            }
        });
        Mock { base }
    }

    fn accounts(mock: &Mock, items: &MemoryItems, client: Option<&str>) -> Arc<Accounts> {
        Arc::new(Accounts::new(
            client.map(str::to_string),
            false,
            Endpoints::local(&mock.base),
            TokenStore::new(Box::new(items.clone())),
            None,
        ))
    }

    fn wait_for(accounts: &Accounts, done: impl Fn(&Phase) -> bool) -> Phase {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let phase = accounts.view().phase;
            if done(&phase) || Instant::now() > deadline {
                return phase;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn sign_in_saves_only_the_refresh_token_and_launch_gets_a_session() {
        let mock = mock(true);
        let items = MemoryItems::default();
        let accounts = accounts(&mock, &items, Some(DEFAULT_CLIENT_ID));
        assert!(accounts.session_for_launch().is_err());
        accounts.sign_in_with(true, |_| Ok(())).unwrap();
        let phase = wait_for(&accounts, |p| {
            matches!(p, Phase::SignedIn { .. } | Phase::Failed { .. })
        });
        assert_eq!(
            phase,
            Phase::SignedIn {
                name: "Notch".into(),
                uuid: "069a79f444e94726a5befca90e38aaf5".into(),
                head: None
            }
        );
        let stored = items.0.lock().unwrap().clone();
        assert_eq!(stored.len(), 1);
        assert!(stored.values().all(|v| v.starts_with(b"R")));
        let session = accounts.session_for_launch().unwrap();
        assert_eq!(session.name, "Notch");
        assert_eq!(session.access_token.expose(), "MC");
        let view = serde_json::to_string(&accounts.view()).unwrap();
        assert!(!view.contains("\"MC\"") && !view.contains("\"R"));

        let restored = self::accounts(&mock, &items, Some(DEFAULT_CLIENT_ID));
        restored.restore();
        assert!(matches!(
            wait_for(&restored, |p| matches!(p, Phase::SignedIn { .. })),
            Phase::SignedIn { .. }
        ));
        restored.sign_out().unwrap();
        assert!(items.0.lock().unwrap().is_empty());
        assert_eq!(restored.view().phase, Phase::SignedOut);
        assert!(restored.session_for_launch().is_err());
    }

    #[test]
    fn signed_in_dev_launches_with_a_session() {
        let mock = mock(true);
        let dev = Arc::new(Accounts::new(
            Some(DEFAULT_CLIENT_ID.into()),
            true,
            Endpoints::local(&mock.base),
            TokenStore::new(Box::new(MemoryItems::default())),
            None,
        ));
        assert_eq!(dev.launch_session(), Ok(None));
        dev.sign_in_with(true, |_| Ok(())).unwrap();
        assert!(matches!(
            wait_for(&dev, |p| matches!(
                p,
                Phase::SignedIn { .. } | Phase::Failed { .. }
            )),
            Phase::SignedIn { .. }
        ));
        assert_eq!(dev.launch_session().unwrap().unwrap().name, "Notch");
    }

    #[test]
    fn accounts_without_the_game_or_builds_without_an_id_cannot_play() {
        let mock = mock(false);
        let items = MemoryItems::default();
        let accounts = accounts(&mock, &items, Some(DEFAULT_CLIENT_ID));
        accounts.sign_in_with(true, |_| Ok(())).unwrap();
        let phase = wait_for(&accounts, |p| {
            matches!(p, Phase::SignedIn { .. } | Phase::Failed { .. })
        });
        assert_eq!(
            phase,
            Phase::Failed {
                message: AuthError::NoLicence.to_string()
            }
        );
        assert!(accounts.session_for_launch().is_err());
        assert!(items.0.lock().unwrap().is_empty());

        let none = self::accounts(&mock, &items, None);
        assert!(!none.view().available);
        assert_eq!(none.sign_in(false), Err(NO_SIGN_IN.to_string()));
        assert_eq!(none.session_for_launch(), Err(NO_SIGN_IN.to_string()));
    }

    #[test]
    fn cancelling_returns_to_signed_out() {
        let mock = mock(true);
        let items = MemoryItems::default();
        let accounts = accounts(&mock, &items, Some(DEFAULT_CLIENT_ID));
        accounts.sign_in_with(true, |_| Ok(())).unwrap();
        accounts.cancel_sign_in();
        assert_eq!(accounts.view().phase, Phase::SignedOut);
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(accounts.view().phase, Phase::SignedOut);
        assert!(items.0.lock().unwrap().is_empty());
    }
}
