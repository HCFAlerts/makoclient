#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod account;
mod keychain;
mod mods;
mod preferences;
mod process;
mod update;
mod vanilla_server;
mod versions;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, Weak};
use std::time::Instant;

use account::Accounts;
use anyhow::{Context, Result};
use preferences::Preferences;
use process::{ClientProcess, Session};
use serde::Serialize;
use tauri::{Manager, State};
use update::Updates;

struct Launcher {
    preferences: Preferences,
    config_path: PathBuf,
    client_path: PathBuf,
    log_path: PathBuf,
    warning: Option<String>,
    updated_to: Option<String>,
    process: ClientProcess,
    launch_in_progress: bool,
    updates: Arc<Updates>,
    accounts: Arc<Accounts>,
    vanilla_dir: PathBuf,
    vanilla: Option<vanilla_server::Running>,
}

#[derive(Serialize)]
struct Catalogue {
    versions: &'static [versions::GameVersion],
    mods: &'static [mods::Mod],
    categories: &'static [mods::CategoryInfo],
}

const CATALOGUE: Catalogue = Catalogue {
    versions: versions::VERSIONS,
    mods: mods::MODS,
    categories: mods::CATEGORIES,
};

#[derive(Serialize)]
struct Snapshot {
    preferences: Preferences,
    catalogue: &'static Catalogue,
    client_available: bool,
    session: Session,
    warning: Option<String>,
    updated_to: Option<String>,
    update: update::View,
    account: account::View,
}

impl Launcher {
    fn snapshot(&mut self) -> Result<Snapshot> {
        Ok(Snapshot {
            preferences: self.preferences.clone(),
            catalogue: &CATALOGUE,
            client_available: self.client_path.is_file(),
            session: self.session_status()?,
            warning: self.warning.clone(),
            updated_to: self.updated_to.clone(),
            update: self.updates.view(),
            account: self.accounts.view(),
        })
    }
}

impl Launcher {
    fn session_status(&mut self) -> Result<Session> {
        let session = self.process.status()?;
        if self.vanilla.is_some() && !session.running && !self.launch_in_progress {
            if let Some(server) = self.vanilla.take() {
                server.stop();
            }
        }
        Ok(session)
    }

    fn stop_vanilla(&mut self) {
        if let Some(server) = self.vanilla.take() {
            server.stop();
        }
    }
}

type CommandResult = std::result::Result<Snapshot, String>;

fn with_launcher<T>(
    state: State<'_, Mutex<Launcher>>,
    action: impl FnOnce(&mut Launcher) -> Result<T>,
) -> std::result::Result<T, String> {
    let mut launcher = state
        .lock()
        .map_err(|_| "Launcher state is unavailable.".to_string())?;
    action(&mut launcher).map_err(|error| format!("{error:#}"))
}

#[tauri::command]
fn get_state(state: State<'_, Mutex<Launcher>>, presented_update: Option<String>) -> CommandResult {
    with_launcher(state, |launcher| {
        if let Some(version) = presented_update {
            launcher.updates.acknowledge_ready(&version);
        }
        launcher.snapshot()
    })
}

#[tauri::command]
fn save_preferences(
    state: State<'_, Mutex<Launcher>>,
    mut preferences: Preferences,
) -> CommandResult {
    preferences.keep_dev_only(account::DEV_BUILD);
    with_launcher(state, |launcher| {
        if launcher.updates.installing() {
            anyhow::bail!("Wait for the launcher update to finish.");
        }
        preferences::save(&launcher.config_path, &preferences)?;
        if launcher.preferences.update_channel != preferences.update_channel {
            launcher.updates = Arc::new(launcher.updates.for_channel_change());
        }
        launcher.preferences = preferences;
        launcher.warning = None;
        launcher.snapshot()
    })
}

#[tauri::command]
async fn launch_client(state: State<'_, Mutex<Launcher>>) -> CommandResult {
    start_client(state, None).await
}

#[tauri::command]
async fn launch_singleplayer(state: State<'_, Mutex<Launcher>>) -> CommandResult {
    if !account::DEV_BUILD {
        return Err("Singleplayer is only in the Dev build.".into());
    }
    let (version, directory) = with_launcher(state.clone(), |launcher| {
        if launcher.updates.installing() {
            anyhow::bail!("Wait for the launcher update to finish.");
        }
        if launcher.launch_in_progress || launcher.process.status()?.running {
            anyhow::bail!("The client is already starting or running.");
        }
        launcher.launch_in_progress = true;
        launcher.stop_vanilla();
        Ok((
            launcher.preferences.game_version.clone(),
            launcher.vanilla_dir.clone(),
        ))
    })?;
    let started = tauri::async_runtime::spawn_blocking(move || {
        vanilla_server::prepare_and_start(&version, &directory, false)
    })
    .await;
    let server = match started {
        Ok(Ok(server)) => server,
        Ok(Err(error)) => {
            let _ = with_launcher(state, |launcher| {
                launcher.launch_in_progress = false;
                Ok(launcher.snapshot()?)
            });
            return Err(format!("{error:#}"));
        }
        Err(_) => {
            let _ = with_launcher(state, |launcher| {
                launcher.launch_in_progress = false;
                Ok(launcher.snapshot()?)
            });
            return Err("Could not start the official server.".into());
        }
    };
    let address = server.address.clone();
    let stored = with_launcher(state.clone(), |launcher| {
        launcher.vanilla = Some(server);
        Ok(())
    });
    if stored.is_err() {
        return Err("Could not keep the official server running.".into());
    }
    match start_client(state.clone(), Some(address)).await {
        Ok(snapshot) => Ok(snapshot),
        Err(error) => {
            let _ = with_launcher(state, |launcher| {
                launcher.launch_in_progress = false;
                launcher.stop_vanilla();
                Ok(launcher.snapshot()?)
            });
            Err(error)
        }
    }
}

async fn start_client(state: State<'_, Mutex<Launcher>>, connect: Option<String>) -> CommandResult {
    let accounts = with_launcher(state.clone(), |launcher| {
        if launcher.updates.installing() {
            anyhow::bail!("Wait for the launcher update to finish.");
        }
        if launcher.process.status()?.running
            || (connect.is_none() && launcher.launch_in_progress)
        {
            anyhow::bail!("The client is already starting or running.");
        }
        launcher.launch_in_progress = true;
        Ok(launcher.accounts.clone())
    })?;
    let session = tauri::async_runtime::spawn_blocking(move || accounts.launch_session())
        .await
        .map_err(|_| "Could not check the sign-in.".to_string())
        .and_then(|session| session);
    with_launcher(state, |launcher| {
        launcher.launch_in_progress = false;
        let session = session.map_err(anyhow::Error::msg)?;
        let args = process::arguments(&launcher.preferences, session.as_ref(), connect.as_deref())?;
        launcher.process.launch(
            &launcher.client_path,
            &launcher.log_path,
            &args,
            session.as_ref(),
        )?;
        launcher.snapshot()
    })
}

#[tauri::command]
fn sign_in(state: State<'_, Mutex<Launcher>>, via_link: Option<bool>) -> CommandResult {
    with_launcher(state, |launcher| {
        launcher
            .accounts
            .sign_in(via_link.unwrap_or(false))
            .map_err(anyhow::Error::msg)?;
        launcher.snapshot()
    })
}

#[tauri::command]
fn cancel_sign_in(state: State<'_, Mutex<Launcher>>) -> CommandResult {
    with_launcher(state, |launcher| {
        launcher.accounts.cancel_sign_in();
        launcher.snapshot()
    })
}

#[tauri::command]
fn sign_out(state: State<'_, Mutex<Launcher>>) -> CommandResult {
    with_launcher(state, |launcher| {
        launcher.accounts.sign_out().map_err(anyhow::Error::msg)?;
        launcher.snapshot()
    })
}

#[tauri::command]
fn stop_client(state: State<'_, Mutex<Launcher>>) -> CommandResult {
    with_launcher(state, |launcher| {
        launcher.process.stop()?;
        launcher.stop_vanilla();
        launcher.snapshot()
    })
}

#[tauri::command]
fn read_client_log(state: State<'_, Mutex<Launcher>>) -> std::result::Result<String, String> {
    with_launcher(state, |launcher| {
        use std::io::{Read, Seek, SeekFrom};
        let mut file =
            std::fs::File::open(&launcher.log_path).context("No client log is available yet.")?;
        let length = file.metadata()?.len();
        file.seek(SeekFrom::Start(length.saturating_sub(16384)))?;
        let mut bytes = Vec::new();
        file.take(16384).read_to_end(&mut bytes)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    })
}

fn start_update_check(app: &tauri::AppHandle, launcher: &Launcher) -> bool {
    let updates = launcher.updates.clone();
    if !updates.begin_check() {
        return false;
    }
    let channel = launcher.preferences.update_channel;
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        update::run_check(&app, &updates, channel).await;
    });
    true
}

#[tauri::command]
fn check_for_updates(app: tauri::AppHandle, state: State<'_, Mutex<Launcher>>) -> CommandResult {
    with_launcher(state, |launcher| {
        start_update_check(&app, launcher);
        launcher.snapshot()
    })
}

fn install_staged(app: &tauri::AppHandle, launcher: &mut Launcher) -> Result<()> {
    let running = launcher.launch_in_progress || launcher.process.status()?.running;
    let updates = launcher.updates.clone();
    let staged = updates.begin_install(running).map_err(anyhow::Error::msg)?;
    let marker = launcher.config_path.with_file_name(update::INSTALL_MARKER);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(update::INSTALL_HANDOFF_DELAY).await;
        match tauri::async_runtime::spawn_blocking(move || staged.install(&marker)).await {
            Ok(Ok(())) => app.restart(),
            Ok(Err(message)) => updates.fail(message),
            Err(_) => updates.fail("Could not start the update installer.".into()),
        }
    });
    Ok(())
}

#[tauri::command]
fn install_update(app: tauri::AppHandle, state: State<'_, Mutex<Launcher>>) -> CommandResult {
    with_launcher(state, |launcher| {
        install_staged(&app, launcher)?;
        launcher.snapshot()
    })
}

fn update_settings(app: &tauri::App) -> Option<update::Settings> {
    if account::DEV_BUILD {
        return None;
    }
    let allow_insecure = app
        .config()
        .plugins
        .0
        .get("updater")
        .and_then(|config| config.get("dangerousInsecureTransportProtocol"))
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    match update::Settings::parse(
        option_env!("MAKO_UPDATE_ENDPOINT"),
        option_env!("MAKO_UPDATE_PUBKEY"),
        allow_insecure,
    ) {
        Ok(settings) => settings,
        Err(error) => {
            eprintln!("Updates are off: {error}");
            None
        }
    }
}

fn spawn_update_scheduler(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut last_check: Option<Instant> = None;
        let mut last_updates = Weak::new();
        let mut ready_since = None;
        loop {
            {
                let state = app.state::<Mutex<Launcher>>();
                let Ok(mut launcher) = state.lock() else {
                    break;
                };
                let active_updates = Arc::downgrade(&launcher.updates);
                if !Weak::ptr_eq(&last_updates, &active_updates) {
                    last_check = None;
                    ready_since = None;
                    last_updates = active_updates;
                }
                let auto = launcher.preferences.auto_update;
                let notice_shown = launcher.updates.ready_notice_shown();
                let game_busy = launcher.launch_in_progress
                    || (auto
                        && notice_shown
                        && launcher.process.status().map_or(true, |s| s.running));
                let now = Instant::now();
                if update::auto_install_due(auto, notice_shown, game_busy, now, &mut ready_since) {
                    last_check = Some(now);
                    if let Err(error) = install_staged(&app, &mut launcher) {
                        eprintln!("Automatic update failed: {error:#}");
                    }
                }
                if !auto {
                    last_check = None;
                } else if update::auto_check_due(
                    auto,
                    last_check.map(|at| now.duration_since(at)),
                    launcher.updates.failed(),
                ) && start_update_check(&app, &launcher)
                {
                    last_check = Some(now);
                }
            }
            tokio::time::sleep(update::SCHEDULER_TICK).await;
        }
    });
}

fn main() -> Result<()> {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .setup(|app| {
            let config_path = app.path().app_config_dir()?.join("preferences.json");
            let log_directory = app.path().app_log_dir()?;
            std::fs::create_dir_all(&log_directory)?;
            let (preferences, warning) = if config_path.exists() {
                match preferences::load(&config_path) {
                    Ok(preferences) => (preferences, None),
                    Err(_) => {
                        let kept = std::fs::copy(&config_path, config_path.with_extension("bak")).is_ok();
                        let detail = if kept { " A copy was kept as preferences.bak." } else { "" };
                        (Preferences::default(), Some(format!("Saved preferences could not be loaded. Defaults are in use; saving settings will replace the old file.{detail}")))
                    }
                }
            } else {
                (Preferences::default(), None)
            };
            let client_path = match std::env::var_os("MAKO_CLIENT_PATH") {
                Some(path) => std::path::absolute(PathBuf::from(path))?,
                None => {
                    let file_name = format!("mako-client{}", std::env::consts::EXE_SUFFIX);
                    let beside = std::env::current_exe()?.with_file_name(&file_name);
                    let bundled = app.path().resource_dir().map(|dir| dir.join(&file_name));
                    match bundled {
                        Ok(bundled) if !beside.is_file() && bundled.is_file() => bundled,
                        _ => beside,
                    }
                }
            };
            let settings = update_settings(app);
            let current_version = app.package_info().version.to_string();
            let updated_to = update::take_install_confirmation(
                &config_path.with_file_name(update::INSTALL_MARKER),
                &current_version,
            );
            let updates = Arc::new(Updates::new(
                settings,
                update::can_self_update(
                    tauri::utils::platform::bundle_type(),
                    std::env::var_os("APPIMAGE").is_some(),
                ),
                current_version,
            ));
            let updates_enabled = updates.enabled();
            let accounts = Arc::new(Accounts::new(
                account::client_id(
                    option_env!("MAKO_MSA_CLIENT_ID"),
                    std::env::var("MAKO_MSA_CLIENT_ID").ok().as_deref(),
                ),
                account::DEV_BUILD,
                mako_auth::Endpoints::default(),
                keychain::TokenStore::new(Box::new(keychain::SystemKeychain)),
                app.path().app_cache_dir().ok().map(|dir| dir.join("skins")),
            ));
            app.manage(Mutex::new(Launcher {
                preferences,
                config_path,
                client_path,
                log_path: log_directory.join("client.log"),
                warning,
                updated_to,
                process: ClientProcess::default(),
                launch_in_progress: false,
                updates,
                accounts: accounts.clone(),
                vanilla_dir: config_path
                    .parent()
                    .map(|parent| parent.join("vanilla-server"))
                    .unwrap_or_else(|| PathBuf::from("vanilla-server")),
                vanilla: None,
            }));
            if updates_enabled {
                spawn_update_scheduler(app.handle().clone());
            }
            accounts.restore();
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![get_state, save_preferences, launch_client, launch_singleplayer, sign_in, cancel_sign_in, sign_out, stop_client, read_client_log, check_for_updates, install_update])
        .run(tauri::generate_context!())
        .context("Could not run Mako launcher.")
}
