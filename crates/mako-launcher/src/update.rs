use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::utils::config::BundleType;
use tauri::{AppHandle, Runtime};
use tauri_plugin_updater::{Error as UpdaterError, Update, UpdaterExt};
use thiserror::Error;
use url::Url;

use crate::delta::{self, DeltaError, Prepared};

pub const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);
pub const RETRY_INTERVAL: Duration = Duration::from_secs(2 * 60);
pub const SCHEDULER_TICK: Duration = Duration::from_secs(2);
pub const INSTALL_HANDOFF_DELAY: Duration = Duration::from_secs(2);
pub const INSTALL_MARKER: &str = "update-target";
const AUTO_INSTALL_DELAY: Duration = Duration::from_secs(4);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const CHANNEL_TOKEN: &str = "{channel}";

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    #[default]
    Stable,
    Experimental,
}

impl Channel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Experimental => "experimental",
        }
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SettingsError {
    #[error("The update endpoint is not a valid URL.")]
    InvalidEndpoint,
    #[error("The update endpoint must use https.")]
    InsecureEndpoint,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    endpoint: String,
    pub pubkey: String,
    allow_insecure: bool,
}

impl Settings {
    pub fn parse(
        endpoint: Option<&str>,
        pubkey: Option<&str>,
        allow_insecure: bool,
    ) -> Result<Option<Self>, SettingsError> {
        let (Some(endpoint), Some(pubkey)) = (
            endpoint.map(str::trim).filter(|value| !value.is_empty()),
            pubkey.map(str::trim).filter(|value| !value.is_empty()),
        ) else {
            return Ok(None);
        };
        let settings = Self {
            endpoint: endpoint.to_string(),
            pubkey: pubkey.to_string(),
            allow_insecure,
        };
        for channel in [Channel::Stable, Channel::Experimental] {
            let url = settings.endpoint_for(channel)?;
            match url.scheme() {
                "https" => {}
                "http" if allow_insecure => {}
                "http" => return Err(SettingsError::InsecureEndpoint),
                _ => return Err(SettingsError::InvalidEndpoint),
            }
            if url.host_str().is_none() {
                return Err(SettingsError::InvalidEndpoint);
            }
        }
        Ok(Some(settings))
    }

    pub fn endpoint_for(&self, channel: Channel) -> Result<Url, SettingsError> {
        Url::parse(&self.endpoint.replace(CHANNEL_TOKEN, channel.as_str()))
            .map_err(|_| SettingsError::InvalidEndpoint)
    }

    pub fn endpoints_for(&self, channel: Channel) -> Result<Vec<Url>, SettingsError> {
        let mut endpoints = vec![self.endpoint_for(channel)?];
        if channel == Channel::Experimental {
            let stable = self.endpoint_for(Channel::Stable)?;
            if !endpoints.contains(&stable) {
                endpoints.push(stable);
            }
        }
        Ok(endpoints)
    }
}

pub fn can_self_update(bundle: Option<BundleType>, appimage_env: bool) -> bool {
    match bundle {
        Some(BundleType::Nsis) => cfg!(windows),
        Some(BundleType::AppImage) => cfg!(target_os = "linux") && appimage_env,
        _ => false,
    }
}

pub fn delta_install_dir(
    bundle: Option<BundleType>,
    can_self_update: bool,
    exe: &Path,
) -> Option<PathBuf> {
    match bundle {
        Some(BundleType::Nsis) if can_self_update => exe.parent().map(Path::to_path_buf),
        _ => None,
    }
}

pub fn check_due(auto_update: bool, since_last_check: Option<Duration>, last_failed: bool) -> bool {
    let Some(elapsed) = since_last_check else {
        return true;
    };
    let interval = if last_failed {
        RETRY_INTERVAL
    } else {
        CHECK_INTERVAL
    };
    auto_update && elapsed >= interval
}

pub fn should_download(auto_update: bool, manual: bool) -> bool {
    auto_update || manual
}

pub fn is_offline(error: &UpdaterError) -> bool {
    matches!(error, UpdaterError::Reqwest(_) | UpdaterError::Network(_))
}

pub fn should_emit(previous: &Phase, next: &Phase) -> bool {
    match (previous, next) {
        (Phase::Downloading { version: a, .. }, Phase::Downloading { version: b, .. })
            if a == b =>
        {
            previous.percent() != next.percent()
        }
        _ => previous != next,
    }
}

pub fn auto_install_due(
    auto_update: bool,
    notice_shown: bool,
    game_busy: bool,
    now: Instant,
    ready_since: &mut Option<Instant>,
) -> bool {
    if !auto_update || !notice_shown || game_busy {
        *ready_since = None;
        return false;
    }
    now.duration_since(*ready_since.get_or_insert(now)) >= AUTO_INSTALL_DELAY
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(tag = "phase", rename_all = "snake_case")]
pub enum Phase {
    Idle,
    Checking,
    UpToDate,
    Available {
        version: String,
    },
    Downloading {
        version: String,
        downloaded: u64,
        total: Option<u64>,
    },
    Ready {
        version: String,
    },
    Installing {
        version: String,
    },
    Failed {
        message: String,
    },
    Offline,
}

impl Phase {
    pub fn percent(&self) -> Option<u8> {
        let Self::Downloading {
            downloaded,
            total: Some(total),
            ..
        } = self
        else {
            return None;
        };
        if *total == 0 {
            return None;
        }
        Some((u128::from(*downloaded) * 100 / u128::from(*total)).min(100) as u8)
    }
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct View {
    pub enabled: bool,
    pub can_install: bool,
    pub current_version: String,
    #[serde(flatten)]
    pub phase: Phase,
}

enum Payload {
    Full { update: Box<Update>, bytes: Vec<u8> },
    Files(Prepared),
}

pub struct Staged {
    version: String,
    payload: Payload,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Installed {
    Restart,
    HandedOff,
}

fn hand_off(prepared: &Prepared, launcher: &Path) -> Result<(), DeltaError> {
    prepared.begin()?;
    delta::hand_off(prepared.install_dir(), launcher, delta::HelperMode::Finish).map_err(|error| {
        prepared.abandon();
        DeltaError::from(error)
    })
}

impl Staged {
    pub fn install(self, marker: &Path, launcher: &Path) -> Result<Installed, String> {
        if let Err(error) = record_install(marker, &self.version) {
            eprintln!("Could not record the update target: {error}");
        }
        let result = match self.payload {
            Payload::Full { update, bytes } => update
                .install(&bytes)
                .map(|()| Installed::Restart)
                .map_err(|error| friendly(&error)),
            Payload::Files(prepared) => hand_off(&prepared, launcher)
                .map(|()| Installed::HandedOff)
                .map_err(|error| {
                    eprintln!("Delta update could not start: {error}");
                    "The update could not be installed.".to_string()
                }),
        };
        if result.is_err() {
            let _ = fs::remove_file(marker);
        }
        result
    }
}

pub fn delta_platform_keys(target: &str) -> Vec<String> {
    vec![format!("{target}-nsis"), target.to_string()]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Retry {
    Skip,
    FullOnly,
    Normal,
}

pub fn retry_plan(failed: Option<&str>, version: &str, manual: bool) -> Retry {
    match (failed == Some(version), manual) {
        (false, _) => Retry::Normal,
        (true, false) => Retry::Skip,
        (true, true) => Retry::FullOnly,
    }
}

pub fn delta_lookup() -> Option<(Vec<String>, String)> {
    let target = tauri_plugin_updater::target()?;
    Some((delta_platform_keys(&target), target))
}

pub fn delta_fallback(result: Result<Prepared, DeltaError>) -> Option<Prepared> {
    match result {
        Ok(prepared) => Some(prepared),
        Err(DeltaError::NotPublished) => None,
        Err(error) => {
            eprintln!("Delta update not used, downloading the full update: {error}");
            None
        }
    }
}

fn record_install(path: &Path, version: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, version)
}

pub fn take_install_confirmation(path: &Path, current_version: &str) -> Option<String> {
    let mut target = String::new();
    File::open(path)
        .ok()?
        .take(256)
        .read_to_string(&mut target)
        .ok()?;
    if target != current_version {
        return None;
    }
    let _ = fs::remove_file(path);
    Some(target)
}

pub type Emitter = Box<dyn Fn(View) + Send + Sync>;

struct Inner {
    phase: Phase,
    staged: Option<Staged>,
    ready_notice_shown: bool,
}

pub struct Updates {
    settings: Option<Settings>,
    can_install: bool,
    current_version: String,
    delta_dir: Option<PathBuf>,
    failed_version: Option<String>,
    start_confirmed: AtomicBool,
    superseded: AtomicBool,
    emitter: Arc<OnceLock<Emitter>>,
    inner: Mutex<Inner>,
}

impl Updates {
    pub fn new(settings: Option<Settings>, can_install: bool, current_version: String) -> Self {
        Self {
            settings,
            can_install,
            current_version,
            delta_dir: None,
            failed_version: None,
            start_confirmed: AtomicBool::new(false),
            superseded: AtomicBool::new(false),
            emitter: Arc::new(OnceLock::new()),
            inner: Mutex::new(Inner {
                phase: Phase::Idle,
                staged: None,
                ready_notice_shown: false,
            }),
        }
    }

    pub fn with_delta_dir(mut self, install_dir: Option<PathBuf>) -> Self {
        self.failed_version = install_dir.as_deref().and_then(delta::failed_version);
        self.delta_dir = install_dir;
        self
    }

    pub fn set_emitter(&self, emitter: Emitter) {
        let _ = self.emitter.set(emitter);
    }

    fn emit(&self, phase: Phase) {
        if let Some(emitter) = self.emitter.get() {
            emitter(self.view_with(phase));
        }
    }

    pub fn confirm_start(&self) {
        if self.start_confirmed.swap(true, Ordering::Relaxed) {
            return;
        }
        if let Some(dir) = &self.delta_dir
            && let Err(error) = delta::confirm(dir, &self.current_version)
        {
            eprintln!("Could not confirm the delta update: {error}");
        }
    }

    pub fn enabled(&self) -> bool {
        self.settings.is_some()
    }

    pub fn superseded(&self) -> bool {
        self.superseded.load(Ordering::Relaxed)
    }

    pub fn view(&self) -> View {
        let phase = self
            .inner
            .lock()
            .map_or_else(|_| Phase::Idle, |inner| inner.phase.clone());
        self.view_with(phase)
    }

    fn view_with(&self, phase: Phase) -> View {
        View {
            enabled: self.enabled(),
            can_install: self.can_install,
            current_version: self.current_version.clone(),
            phase,
        }
    }

    fn with_inner<T>(&self, action: impl FnOnce(&mut Inner) -> T) -> Option<T> {
        self.inner.lock().ok().map(|mut inner| action(&mut inner))
    }

    pub fn begin_check(&self) -> bool {
        if !self.enabled() {
            return false;
        }
        let started = self
            .with_inner(|inner| {
                if matches!(
                    inner.phase,
                    Phase::Checking
                        | Phase::Downloading { .. }
                        | Phase::Ready { .. }
                        | Phase::Installing { .. }
                ) {
                    return false;
                }
                inner.phase = Phase::Checking;
                true
            })
            .unwrap_or(false);
        if started {
            self.emit(Phase::Checking);
        }
        started
    }

    fn with_live_inner(&self, action: impl FnOnce(&mut Inner)) {
        if self.superseded() {
            return;
        }
        let change = self.with_inner(|inner| {
            let previous = inner.phase.clone();
            action(inner);
            (previous, inner.phase.clone())
        });
        if let Some((previous, next)) = change
            && should_emit(&previous, &next)
        {
            self.emit(next);
        }
    }

    fn set_phase(&self, phase: Phase) {
        self.with_live_inner(|inner| inner.phase = phase);
    }

    pub fn fail(&self, message: String) {
        self.set_phase(Phase::Failed { message });
    }

    pub fn for_channel_change(&self) -> Self {
        self.superseded.store(true, Ordering::Relaxed);
        let mut next = Self::new(
            self.settings.clone(),
            self.can_install,
            self.current_version.clone(),
        )
        .with_delta_dir(self.delta_dir.clone());
        next.emitter = self.emitter.clone();
        next
    }

    pub fn acknowledge_ready(&self, shown_version: &str) {
        self.with_inner(|inner| {
            if matches!(&inner.phase, Phase::Ready { version } if version == shown_version) {
                inner.ready_notice_shown = true;
            }
        });
    }

    pub fn ready_notice_shown(&self) -> bool {
        self.with_inner(|inner| {
            inner.ready_notice_shown && matches!(inner.phase, Phase::Ready { .. })
        })
        .unwrap_or(false)
    }

    pub fn installing(&self) -> bool {
        self.with_inner(|inner| matches!(inner.phase, Phase::Installing { .. }))
            .unwrap_or(false)
    }

    pub fn failed(&self) -> bool {
        matches!(self.view().phase, Phase::Failed { .. } | Phase::Offline)
    }

    fn progress(&self, version: &str, chunk: usize, total: Option<u64>) {
        self.with_live_inner(|inner| {
            let already = match &inner.phase {
                Phase::Downloading { downloaded, .. } => *downloaded,
                _ => 0,
            };
            inner.phase = Phase::Downloading {
                version: version.to_string(),
                downloaded: already.saturating_add(chunk as u64),
                total,
            };
        });
    }

    fn restart_progress(&self, version: &str, total: Option<u64>) {
        self.set_phase(Phase::Downloading {
            version: version.to_string(),
            downloaded: 0,
            total,
        });
    }

    fn stage(&self, staged: Staged) {
        self.with_live_inner(|inner| {
            inner.phase = Phase::Ready {
                version: staged.version.clone(),
            };
            inner.staged = Some(staged);
            inner.ready_notice_shown = false;
        });
    }

    pub fn begin_install(&self, client_running: bool) -> Result<Staged, String> {
        if client_running {
            return Err("Close the game before updating.".into());
        }
        let staged = self
            .with_inner(|inner| {
                if !matches!(inner.phase, Phase::Ready { .. }) {
                    return None;
                }
                let staged = inner.staged.take()?;
                inner.phase = Phase::Installing {
                    version: staged.version.clone(),
                };
                Some(staged)
            })
            .flatten()
            .ok_or_else(|| "No update is ready to install.".to_string())?;
        self.emit(Phase::Installing {
            version: staged.version.clone(),
        });
        Ok(staged)
    }
}

fn friendly(error: &UpdaterError) -> String {
    match error {
        UpdaterError::Minisign(_)
        | UpdaterError::Base64(_)
        | UpdaterError::SignatureUtf8(_)
        | UpdaterError::SignedVersionMismatch { .. } => {
            "The update did not pass the signature check and was discarded."
        }
        UpdaterError::Reqwest(_) | UpdaterError::Network(_) | UpdaterError::ReleaseNotFound => {
            "Could not reach the update server."
        }
        UpdaterError::TargetNotFound(_) | UpdaterError::TargetsNotFound(_) => {
            "No update is published for this system."
        }
        UpdaterError::Io(_)
        | UpdaterError::TempDirNotFound
        | UpdaterError::TempDirNotOnSameMountPoint => "The update could not be written to disk.",
        _ => "The update could not be installed.",
    }
    .to_string()
}

pub async fn run_check<R: Runtime>(
    app: &AppHandle<R>,
    updates: &Arc<Updates>,
    channel: Channel,
    auto_update: bool,
    manual: bool,
) {
    if let Err(message) = check_and_download(app, updates, channel, auto_update, manual).await {
        updates.fail(message);
    }
}

async fn check_and_download<R: Runtime>(
    app: &AppHandle<R>,
    updates: &Arc<Updates>,
    channel: Channel,
    auto_update: bool,
    manual: bool,
) -> Result<(), String> {
    let settings = updates
        .settings
        .as_ref()
        .ok_or_else(|| "Updates are not available in this build.".to_string())?;
    let endpoints = settings
        .endpoints_for(channel)
        .map_err(|error| error.to_string())?;
    let updater = app
        .updater_builder()
        .pubkey(settings.pubkey.clone())
        .endpoints(endpoints)
        .and_then(|builder| builder.timeout(REQUEST_TIMEOUT).build())
        .map_err(|error| friendly(&error))?;
    let checked = match updater.check().await {
        Ok(checked) => checked,
        Err(error) if is_offline(&error) => {
            updates.set_phase(Phase::Offline);
            return Ok(());
        }
        Err(error) => return Err(friendly(&error)),
    };
    let Some(update) = checked else {
        updates.set_phase(Phase::UpToDate);
        return Ok(());
    };
    if updates.superseded() {
        return Ok(());
    }
    if !updates.can_install {
        updates.set_phase(Phase::Available {
            version: update.version.clone(),
        });
        return Ok(());
    }
    let plan = retry_plan(updates.failed_version.as_deref(), &update.version, manual);
    if plan == Retry::Skip || !should_download(auto_update, manual) {
        updates.set_phase(Phase::Available {
            version: update.version.clone(),
        });
        return Ok(());
    }
    let version = update.version.clone();
    updates.progress(&version, 0, None);
    if let Some(install_dir) = updates.delta_dir.clone().filter(|_| plan == Retry::Normal) {
        let prepared = try_delta(&update, settings, install_dir, updates.clone()).await;
        if let Some(prepared) = delta_fallback(prepared) {
            updates.stage(Staged {
                version,
                payload: Payload::Files(prepared),
            });
            return Ok(());
        }
        if updates.superseded() {
            return Ok(());
        }
        updates.restart_progress(&version, None);
    }
    let bytes = update
        .download(
            |chunk, total| updates.progress(&version, chunk, total),
            || {},
        )
        .await
        .map_err(|error| friendly(&error))?;
    updates.stage(Staged {
        version,
        payload: Payload::Full {
            update: Box::new(update),
            bytes,
        },
    });
    Ok(())
}

async fn try_delta(
    update: &Update,
    settings: &Settings,
    install_dir: PathBuf,
    updates: Arc<Updates>,
) -> Result<Prepared, DeltaError> {
    let (keys, target) = delta_lookup().ok_or(DeltaError::NotPublished)?;
    let raw_json = update.raw_json.clone();
    let version = update.version.clone();
    let current_version = update.current_version.clone();
    let pubkey = settings.pubkey.clone();
    let allow_insecure = settings.allow_insecure;
    tauri::async_runtime::spawn_blocking(move || {
        let request = delta::Request {
            raw_json: &raw_json,
            platform_keys: &keys,
            target: &target,
            version: &version,
            current_version: &current_version,
            pubkey: &pubkey,
            allow_insecure,
            install_dir: &install_dir,
        };
        let fetch = delta::HttpFetch::new()?;
        delta::prepare(&request, &fetch, &mut |done, total| {
            updates.set_phase(Phase::Downloading {
                version: version.clone(),
                downloaded: done,
                total: Some(total),
            });
        })
    })
    .await
    .map_err(|_| DeltaError::Network("the update".into()))?
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENDPOINT: &str = "https://updates.example.test/latest.json?target={{target}}&arch={{arch}}&current_version={{current_version}}";

    #[test]
    fn updater_is_off_without_endpoint_or_key() {
        assert_eq!(Settings::parse(None, None, false), Ok(None));
        assert_eq!(Settings::parse(Some(ENDPOINT), None, false), Ok(None));
        assert_eq!(Settings::parse(None, Some("key"), false), Ok(None));
        assert_eq!(Settings::parse(Some("  "), Some("key"), false), Ok(None));
        assert_eq!(Settings::parse(Some(ENDPOINT), Some(" "), false), Ok(None));
        let updates = Updates::new(None, true, "0.1.0".into());
        assert!(!updates.enabled());
        assert!(!updates.begin_check());
        let view = updates.view();
        assert!(!view.enabled);
        assert_eq!(view.phase, Phase::Idle);
    }

    #[test]
    fn endpoint_must_be_https_unless_the_test_override_is_on() {
        let local = "http://127.0.0.1:8080/latest.json";
        assert_eq!(
            Settings::parse(Some(local), Some("key"), false),
            Err(SettingsError::InsecureEndpoint)
        );
        assert!(
            Settings::parse(Some(local), Some("key"), true)
                .is_ok_and(|settings| settings.is_some())
        );
        for endpoint in [
            "ftp://example.test/latest.json",
            "file:///tmp/latest.json",
            "not a url",
            "https://",
        ] {
            assert!(
                Settings::parse(Some(endpoint), Some("key"), true).is_err(),
                "{endpoint}"
            );
        }
        let settings = Settings::parse(Some(ENDPOINT), Some("key"), false);
        assert!(
            settings
                .is_ok_and(|settings| settings.is_some_and(|settings| settings.pubkey == "key"))
        );
    }

    #[test]
    fn only_nsis_and_appimage_installs_update_themselves() {
        assert!(!can_self_update(None, false));
        assert!(!can_self_update(None, true));
        assert!(!can_self_update(Some(BundleType::Deb), true));
        assert!(!can_self_update(Some(BundleType::Msi), false));
        assert_eq!(
            can_self_update(Some(BundleType::Nsis), false),
            cfg!(windows)
        );
        assert_eq!(
            can_self_update(Some(BundleType::AppImage), true),
            cfg!(target_os = "linux")
        );
        assert!(!can_self_update(Some(BundleType::AppImage), false));
    }

    #[test]
    fn checks_run_on_start_then_every_six_hours_and_only_when_enabled() {
        assert!(check_due(true, None, false));
        assert!(check_due(false, None, false));
        assert!(!check_due(
            true,
            Some(CHECK_INTERVAL - Duration::from_secs(1)),
            false
        ));
        assert!(check_due(true, Some(CHECK_INTERVAL), false));
        assert!(!check_due(false, Some(CHECK_INTERVAL * 2), false));
    }

    #[test]
    fn failed_checks_retry_after_two_minutes() {
        assert!(!check_due(
            true,
            Some(RETRY_INTERVAL - Duration::from_secs(1)),
            true
        ));
        assert!(check_due(true, Some(RETRY_INTERVAL), true));
        assert!(!check_due(false, Some(RETRY_INTERVAL), true));
        assert!(!check_due(true, Some(RETRY_INTERVAL), false));
    }

    #[test]
    fn automatic_install_waits_for_the_game_and_honors_opt_out() {
        let mut ready_since = None;
        let now = Instant::now();
        assert!(!auto_install_due(true, false, false, now, &mut ready_since));
        assert!(!auto_install_due(true, true, true, now, &mut ready_since));

        let closed = now + CHECK_INTERVAL;
        assert!(!auto_install_due(
            true,
            true,
            false,
            closed,
            &mut ready_since
        ));
        let due = closed + AUTO_INSTALL_DELAY;
        assert!(!auto_install_due(false, true, false, due, &mut ready_since));
        assert!(!auto_install_due(true, true, false, due, &mut ready_since));
        assert!(auto_install_due(
            true,
            true,
            false,
            due + AUTO_INSTALL_DELAY,
            &mut ready_since
        ));
    }

    #[test]
    fn only_the_ready_versions_notice_arms_automatic_install() {
        let updates = enabled();
        updates.acknowledge_ready("0.2.0");
        updates.set_phase(Phase::Ready {
            version: "0.2.0".into(),
        });
        assert!(!updates.ready_notice_shown());
        updates.acknowledge_ready("0.1.9");
        assert!(!updates.ready_notice_shown());
        updates.acknowledge_ready("0.2.0");
        assert!(updates.ready_notice_shown());
        updates.set_phase(Phase::Installing {
            version: "0.2.0".into(),
        });
        assert!(!updates.ready_notice_shown());
        assert!(!updates.begin_check());
        assert!(!updates.for_channel_change().ready_notice_shown());
    }

    #[test]
    fn confirms_an_install_once_the_target_version_opens() -> io::Result<()> {
        let marker =
            std::env::temp_dir().join(format!("mako-update-target-{}", std::process::id()));
        record_install(&marker, "0.2.0")?;
        assert_eq!(take_install_confirmation(&marker, "0.1.6"), None);
        assert_eq!(
            take_install_confirmation(&marker, "0.2.0").as_deref(),
            Some("0.2.0")
        );
        assert_eq!(take_install_confirmation(&marker, "0.2.0"), None);
        Ok(())
    }

    #[test]
    fn experimental_falls_back_to_stable() -> Result<(), SettingsError> {
        let template = "https://updates.example.test/{channel}/latest.json";
        let settings = Settings::parse(Some(template), Some("key"), false)?
            .ok_or(SettingsError::InvalidEndpoint)?;
        let paths = |channel| -> Result<Vec<String>, SettingsError> {
            Ok(settings
                .endpoints_for(channel)?
                .iter()
                .map(|url| url.path().to_string())
                .collect())
        };
        assert_eq!(paths(Channel::Stable)?, ["/stable/latest.json"]);
        assert_eq!(
            paths(Channel::Experimental)?,
            ["/experimental/latest.json", "/stable/latest.json"]
        );
        let plain = Settings::parse(Some(ENDPOINT), Some("key"), false)?
            .ok_or(SettingsError::InvalidEndpoint)?;
        assert_eq!(plain.endpoints_for(Channel::Experimental)?.len(), 1);
        Ok(())
    }

    fn enabled() -> Updates {
        let settings = Settings::parse(Some(ENDPOINT), Some("key"), false)
            .ok()
            .flatten();
        Updates::new(settings, true, "0.1.0".into())
    }

    #[test]
    fn state_sent_to_the_ui_has_a_flat_phase_tag() -> Result<(), serde_json::Error> {
        let updates = enabled();
        assert_eq!(
            serde_json::to_value(updates.view())?,
            serde_json::json!({"enabled": true, "can_install": true, "current_version": "0.1.0", "phase": "idle"})
        );
        assert!(updates.begin_check());
        assert_eq!(updates.view().phase, Phase::Checking);
        assert!(!updates.begin_check());
        updates.progress("0.2.0", 10, Some(100));
        updates.progress("0.2.0", 15, Some(100));
        assert_eq!(
            serde_json::to_value(updates.view())?["downloaded"],
            serde_json::json!(25)
        );
        assert!(!updates.begin_check());
        updates.fail("Could not reach the update server.".into());
        let value = serde_json::to_value(updates.view())?;
        assert_eq!(value["phase"], "failed");
        assert_eq!(value["message"], "Could not reach the update server.");
        assert!(updates.begin_check());
        Ok(())
    }

    #[test]
    fn channel_token_picks_the_endpoint_per_channel() -> Result<(), SettingsError> {
        let template = "https://updates.example.test/{channel}/latest.json?target={{target}}";
        let settings = Settings::parse(Some(template), Some("key"), false)?
            .ok_or(SettingsError::InvalidEndpoint)?;
        assert_eq!(
            settings.endpoint_for(Channel::Stable)?.path(),
            "/stable/latest.json"
        );
        assert_eq!(
            settings.endpoint_for(Channel::Experimental)?.path(),
            "/experimental/latest.json"
        );
        let plain = Settings::parse(Some(ENDPOINT), Some("key"), false)?
            .ok_or(SettingsError::InvalidEndpoint)?;
        assert_eq!(
            plain.endpoint_for(Channel::Experimental)?,
            plain.endpoint_for(Channel::Stable)?
        );
        assert_eq!(
            Settings::parse(Some("http://{channel}.example.test/x"), Some("key"), false),
            Err(SettingsError::InsecureEndpoint)
        );
        assert_eq!(
            serde_json::to_value(Channel::Experimental).ok(),
            Some(serde_json::json!("experimental"))
        );
        Ok(())
    }

    #[test]
    fn switching_channels_starts_a_fresh_check_while_the_old_one_downloads() {
        let experimental = enabled();
        assert!(experimental.begin_check());
        experimental.progress("0.2.0", 10, Some(100));

        let stable = experimental.for_channel_change();
        assert_eq!(stable.view().phase, Phase::Idle);
        assert!(stable.begin_check());

        experimental.progress("0.2.0", 20, Some(100));
        experimental.fail("Could not reach the update server.".into());
        assert_eq!(stable.view().phase, Phase::Checking);
        assert!(stable.begin_install(false).is_err());
    }

    #[test]
    fn release_manifest_offers_its_file_list_to_the_default_updater_target()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut context = tauri::test::mock_context(tauri::test::noop_assets());
        context
            .config_mut()
            .plugins
            .0
            .insert("updater".into(), serde_json::json!({ "pubkey": "key" }));
        let app = tauri::test::mock_builder()
            .plugin(tauri_plugin_updater::Builder::new().build())
            .build(context)?;
        let platform = format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH);
        let entry = serde_json::json!({
            "url": "https://updates.example.test/stable/9.9.9/setup.exe",
            "signature": "installer",
            "files": {
                "url": format!("https://updates.example.test/stable/9.9.9/files-{platform}.json"),
                "signature": "list",
            },
        });
        let raw_json = serde_json::json!({
            "version": "9.9.9",
            "platforms": { format!("{platform}-nsis"): entry, platform.clone(): entry },
        });
        let update = app
            .updater_builder()
            .pubkey("key")
            .endpoints(vec!["https://updates.example.test/latest.json".parse()?])?
            .build()?
            .restore_update(raw_json.clone())?
            .ok_or("9.9.9 is not offered as an update")?;
        let (keys, target) = delta_lookup().ok_or("no delta target")?;
        assert_eq!(update.version, "9.9.9");
        assert_eq!(target, platform);
        assert!(
            keys.iter()
                .any(|key| raw_json["platforms"][key]["files"].is_object()),
            "{keys:?}"
        );
        Ok(())
    }

    #[test]
    fn a_check_from_before_a_channel_change_cannot_stage_or_report() {
        let old = enabled();
        assert!(old.begin_check());
        let current = old.for_channel_change();
        assert!(old.superseded());
        assert!(!current.superseded());
        old.progress("0.4.0", 10, Some(20));
        old.set_phase(Phase::Ready {
            version: "0.4.0".into(),
        });
        assert!(!matches!(old.view().phase, Phase::Ready { .. }));
        assert!(old.begin_install(false).is_err());
        assert_eq!(current.view().phase, Phase::Idle);
    }

    #[test]
    fn a_rolled_back_version_is_only_retried_on_request_and_without_delta() {
        assert_eq!(retry_plan(Some("0.4.0"), "0.4.0", false), Retry::Skip);
        assert_eq!(retry_plan(Some("0.4.0"), "0.4.0", true), Retry::FullOnly);
        assert_eq!(retry_plan(Some("0.4.0"), "0.4.1", false), Retry::Normal);
        assert_eq!(retry_plan(None, "0.4.0", false), Retry::Normal);
    }

    #[test]
    fn install_is_refused_while_the_game_runs_or_nothing_is_staged() {
        let updates = enabled();
        assert_eq!(
            updates.begin_install(true).err().as_deref(),
            Some("Close the game before updating.")
        );
        assert!(updates.begin_install(false).is_err());
    }

    #[test]
    fn the_first_check_runs_even_with_automatic_updates_off() {
        assert!(check_due(false, None, false));
        assert!(check_due(false, None, true));
        assert!(!check_due(false, Some(CHECK_INTERVAL * 4), false));
        assert!(!check_due(false, Some(RETRY_INTERVAL * 4), true));
    }

    #[test]
    fn only_automatic_updates_or_a_button_press_download() {
        assert!(should_download(true, false));
        assert!(should_download(false, true));
        assert!(should_download(true, true));
        assert!(!should_download(false, false));
    }

    #[test]
    fn only_network_errors_count_as_offline() {
        assert!(is_offline(&UpdaterError::Network("down".into())));
        assert!(!is_offline(&UpdaterError::ReleaseNotFound));
        assert!(!is_offline(&UpdaterError::TempDirNotFound));
    }

    fn downloading(downloaded: u64, total: Option<u64>) -> Phase {
        Phase::Downloading {
            version: "0.2.0".into(),
            downloaded,
            total,
        }
    }

    #[test]
    fn download_percent_is_real_and_capped() {
        assert_eq!(downloading(0, Some(200)).percent(), Some(0));
        assert_eq!(downloading(50, Some(200)).percent(), Some(25));
        assert_eq!(downloading(300, Some(200)).percent(), Some(100));
        assert_eq!(downloading(5, Some(0)).percent(), None);
        assert_eq!(downloading(5, None).percent(), None);
        assert_eq!(Phase::Checking.percent(), None);
    }

    #[test]
    fn progress_events_are_sent_when_the_percent_changes() {
        assert!(!should_emit(
            &downloading(1, Some(1000)),
            &downloading(9, Some(1000))
        ));
        assert!(should_emit(
            &downloading(9, Some(1000)),
            &downloading(10, Some(1000))
        ));
        assert!(!should_emit(&downloading(1, None), &downloading(2, None)));
        assert!(should_emit(&Phase::Checking, &downloading(0, None)));
        assert!(should_emit(&Phase::Checking, &Phase::Offline));
        assert!(!should_emit(&Phase::Offline, &Phase::Offline));
    }

    #[test]
    fn phase_changes_reach_the_emitter() {
        let updates = enabled();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = seen.clone();
        updates.set_emitter(Box::new(move |view| {
            if let Ok(mut seen) = sink.lock() {
                seen.push(view.phase);
            }
        }));
        assert!(updates.begin_check());
        updates.progress("0.2.0", 0, Some(1000));
        updates.progress("0.2.0", 1, Some(1000));
        updates.progress("0.2.0", 40, Some(1000));
        updates.set_phase(Phase::Offline);
        let seen = seen.lock().map(|seen| seen.clone()).unwrap_or_default();
        assert_eq!(
            seen,
            [
                Phase::Checking,
                downloading(0, Some(1000)),
                downloading(41, Some(1000)),
                Phase::Offline,
            ]
        );
        assert!(updates.failed());
    }

    #[test]
    fn the_emitter_survives_a_channel_change() {
        let updates = enabled();
        let seen = Arc::new(Mutex::new(0));
        let sink = seen.clone();
        updates.set_emitter(Box::new(move |_| {
            if let Ok(mut count) = sink.lock() {
                *count += 1;
            }
        }));
        let next = updates.for_channel_change();
        assert!(next.begin_check());
        assert_eq!(seen.lock().map(|count| *count).unwrap_or(0), 1);
    }
}
