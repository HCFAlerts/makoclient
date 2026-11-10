#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod preferences;
mod process;

use std::path::PathBuf;
use std::sync::Mutex;

use anyhow::{Context, Result};
use preferences::Preferences;
use process::{ClientProcess, Session, Target};
use serde::Serialize;
use tauri::{Manager, State};

struct Launcher {
    preferences: Preferences,
    config_path: PathBuf,
    client_path: PathBuf,
    log_path: PathBuf,
    warning: Option<String>,
    process: ClientProcess,
}

#[derive(Serialize)]
struct Snapshot {
    preferences: Preferences,
    client_available: bool,
    session: Session,
    warning: Option<String>,
}

impl Launcher {
    fn snapshot(&mut self) -> Result<Snapshot> {
        Ok(Snapshot {
            preferences: self.preferences.clone(),
            client_available: self.client_path.is_file(),
            session: self.process.status()?,
            warning: self.warning.clone(),
        })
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
fn get_state(state: State<'_, Mutex<Launcher>>) -> CommandResult {
    with_launcher(state, Launcher::snapshot)
}

#[tauri::command]
fn save_preferences(state: State<'_, Mutex<Launcher>>, preferences: Preferences) -> CommandResult {
    with_launcher(state, |launcher| {
        preferences::save(&launcher.config_path, &preferences)?;
        launcher.preferences = preferences;
        launcher.warning = None;
        launcher.snapshot()
    })
}

#[tauri::command]
fn launch_client(state: State<'_, Mutex<Launcher>>, target: Target) -> CommandResult {
    with_launcher(state, |launcher| {
        let args = process::arguments(&launcher.preferences, target)?;
        launcher
            .process
            .launch(&launcher.client_path, &launcher.log_path, &args)?;
        launcher.snapshot()
    })
}

#[tauri::command]
fn stop_client(state: State<'_, Mutex<Launcher>>) -> CommandResult {
    with_launcher(state, |launcher| {
        launcher.process.stop()?;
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

fn main() -> Result<()> {
    tauri::Builder::default()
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
                None => std::env::current_exe()?.with_file_name(format!("mako-client{}", std::env::consts::EXE_SUFFIX)),
            };
            app.manage(Mutex::new(Launcher {
                preferences,
                config_path,
                client_path,
                log_path: log_directory.join("client.log"),
                warning,
                process: ClientProcess::default(),
            }));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![get_state, save_preferences, launch_client, stop_client, read_client_log])
        .run(tauri::generate_context!())
        .context("Could not run Mako launcher.")
}
