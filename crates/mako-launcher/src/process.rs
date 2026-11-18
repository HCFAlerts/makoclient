use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use mako_auth::GameSession;
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::client_log::{self, ClientLog};
use crate::preferences::Preferences;
use crate::versions;

pub const MAIN_WINDOW: &str = "main";
const EXIT_POLL: Duration = Duration::from_millis(500);

pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

pub fn hide_until_exit(app: &AppHandle, running: fn(&AppHandle) -> bool) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.hide();
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        wait_for_exit(|| running(&app), EXIT_POLL).await;
        show_main_window(&app);
    });
}

async fn wait_for_exit(mut running: impl FnMut() -> bool, tick: Duration) {
    while running() {
        tokio::time::sleep(tick).await;
    }
}

#[derive(Clone, Default, Serialize)]
pub struct Session {
    pub running: bool,
    pub exit_code: Option<i32>,
    pub failed: bool,
}

#[derive(Default)]
pub struct ClientProcess {
    child: Option<Child>,
    session: Session,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    Multiplayer,
    Singleplayer,
}

pub fn arguments(
    preferences: &Preferences,
    session: Option<&GameSession>,
    start: Start,
) -> Result<Vec<String>> {
    preferences.validate()?;
    let version = versions::playable(&preferences.game_version)
        .context("Choose an available Minecraft version.")?;
    let name = session.map_or(&preferences.player_name, |session| &session.name);
    let mut args = vec![
        "--name".into(),
        name.clone(),
        "--game-version".into(),
        version.id.into(),
    ];
    if session.is_some() {
        args.push("--session-from-stdin".into());
    }
    if !preferences.vsync {
        args.push("--no-vsync".into());
    }
    if preferences.checker && crate::account::DEV_BUILD {
        args.push("--checker".into());
    }
    if preferences.analytics == Some(true) {
        args.push("--analytics".into());
    }
    if !preferences.crash_reports {
        args.push("--no-crash-reports".into());
    }
    match start {
        Start::Multiplayer => {}
        Start::Singleplayer => args.push("--singleplayer".into()),
    }
    Ok(args)
}

impl ClientProcess {
    pub fn status(&mut self) -> Result<Session> {
        if let Some(child) = &mut self.child
            && let Some(status) = child
                .try_wait()
                .context("Could not check the client process.")?
        {
            self.session = Session {
                running: false,
                exit_code: status.code(),
                failed: !status.success(),
            };
            self.child = None;
        }
        Ok(self.session.clone())
    }

    fn start(&mut self, command: &mut Command, session: Option<&GameSession>) -> Result<Session> {
        if self.status()?.running {
            bail!("The client is already running.");
        }
        command.stdin(if session.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        });
        let mut child = command.spawn().context("Could not start the client.")?;
        if let Some(session) = session {
            let sent = child
                .stdin
                .take()
                .context("The client has no input pipe.")
                .and_then(|stdin| {
                    session
                        .write_to(stdin)
                        .context("Could not pass the sign-in to the client.")
                });
            if let Err(error) = sent {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error);
            }
        }
        self.child = Some(child);
        self.session = Session {
            running: true,
            ..Session::default()
        };
        Ok(self.session.clone())
    }

    pub fn launch(
        &mut self,
        executable: &Path,
        log: &Path,
        args: &[String],
        session: Option<&GameSession>,
    ) -> Result<Session> {
        if self.status()?.running {
            bail!("The client is already running.");
        }
        if !executable.is_file() {
            bail!("Client executable was not found. Build mako-client beside the launcher first.");
        }
        let sink = ClientLog::create(log, client_log::LIMIT)
            .context("Could not create the client log.")?;
        let (reader, writer) = std::io::pipe().context("Could not create the client log.")?;
        let mut command = Command::new(executable);
        command
            .args(args)
            .stdout(writer.try_clone()?)
            .stderr(writer);
        std::thread::spawn(move || client_log::pump(reader, sink));
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        self.start(&mut command, session)
    }

    pub fn stop(&mut self) -> Result<Session> {
        self.status()?;
        if let Some(child) = &mut self.child {
            child.kill().context("Could not stop the client.")?;
            child
                .wait()
                .context("Could not collect the client exit status.")?;
            self.child = None;
        }
        self.session = Session::default();
        Ok(self.session.clone())
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    fn fixture(mode: &str) -> Result<Command> {
        let mut command = Command::new(std::env::current_exe()?);
        command
            .args(["--ignored", "--exact", "process::tests::child_fixture"])
            .env("MAKO_FIXTURE_MODE", mode)
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        Ok(command)
    }

    #[test]
    #[ignore = "child process fixture, invoked by lifecycle tests"]
    fn child_fixture() {
        match std::env::var("MAKO_FIXTURE_MODE").as_deref() {
            Ok("sleep") => std::thread::sleep(Duration::from_secs(30)),
            Ok("failure") => std::process::exit(23),
            Ok("session") => {
                let expected = std::env::var("MAKO_FIXTURE_NAME").unwrap_or_default();
                let read = GameSession::read_from(std::io::stdin().lock());
                let matches = read.is_ok_and(|session| {
                    session.name == expected && session.access_token.expose() == "SECRET-VALUE"
                });
                std::process::exit(if matches { 0 } else { 24 });
            }
            _ => {}
        }
    }

    #[test]
    fn prevents_duplicate_launch_and_can_stop_and_restart() -> Result<()> {
        let mut client = ClientProcess::default();
        assert!(client.start(&mut fixture("sleep")?, None)?.running);
        assert!(client.start(&mut fixture("sleep")?, None).is_err());
        assert!(!client.stop()?.running);
        assert!(!client.status()?.running);
        assert!(client.start(&mut fixture("sleep")?, None)?.running);
        client.stop()?;
        Ok(())
    }

    #[test]
    fn collects_success_and_failure_exits() -> Result<()> {
        for (mode, code) in [("success", 0), ("failure", 23)] {
            let mut client = ClientProcess::default();
            client.start(&mut fixture(mode)?, None)?;
            let deadline = Instant::now() + Duration::from_secs(10);
            while client.status()?.running && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(10));
            }
            let session = client.status()?;
            assert!(!session.running);
            assert_eq!(session.exit_code, Some(code));
            assert_eq!(session.failed, code != 0);
        }
        Ok(())
    }

    fn session() -> GameSession {
        GameSession {
            name: "Notch".into(),
            uuid: "069a79f444e94726a5befca90e38aaf5".into(),
            access_token: mako_auth::Secret::new("SECRET-VALUE".into()),
        }
    }

    #[test]
    fn the_session_reaches_the_client_through_stdin_only() -> Result<()> {
        let mut client = ClientProcess::default();
        let mut command = fixture("session")?;
        command.env("MAKO_FIXTURE_NAME", "Notch");
        client.start(&mut command, Some(&session()))?;
        let deadline = Instant::now() + Duration::from_secs(10);
        while client.status()?.running && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(client.status()?.exit_code, Some(0));
        let args = arguments(
            &Preferences::default(),
            Some(&session()),
            Start::Multiplayer,
        )?;
        assert_eq!(
            args,
            [
                "--name",
                "Notch",
                "--game-version",
                "1.8.9",
                "--session-from-stdin"
            ]
        );
        assert!(args.iter().all(|arg| !arg.contains("SECRET-VALUE")));
        Ok(())
    }

    #[test]
    fn waits_until_the_client_stops_running() {
        let mut checks = 0;
        tauri::async_runtime::block_on(wait_for_exit(
            || {
                checks += 1;
                checks < 3
            },
            Duration::from_millis(1),
        ));
        assert_eq!(checks, 3);
    }

    #[test]
    fn builds_only_valid_client_arguments() -> Result<()> {
        let mut preferences = Preferences {
            vsync: false,
            checker: true,
            ..Preferences::default()
        };
        let mut expected = vec!["--name", "MakoDev", "--game-version", "1.8.9", "--no-vsync"];
        if crate::account::DEV_BUILD {
            expected.push("--checker");
        }
        assert_eq!(arguments(&preferences, None, Start::Multiplayer)?, expected);
        let mut singleplayer: Vec<String> =
            expected.iter().map(|item| (*item).to_string()).collect();
        singleplayer.push("--singleplayer".into());
        assert_eq!(
            arguments(&preferences, None, Start::Singleplayer)?,
            singleplayer
        );
        preferences.game_version = "1.21.11".into();
        assert!(arguments(&preferences, None, Start::Multiplayer).is_err());
        preferences.game_version = "--headless".into();
        assert!(arguments(&preferences, None, Start::Multiplayer).is_err());
        Ok(())
    }

    #[test]
    fn privacy_flags_follow_the_players_choices() -> Result<()> {
        let base = ["--name", "MakoDev", "--game-version", "1.8.9"];
        let args = |analytics, crash_reports| {
            arguments(
                &Preferences {
                    analytics,
                    crash_reports,
                    ..Preferences::default()
                },
                None,
                Start::Multiplayer,
            )
        };
        assert_eq!(args(None, true)?, base);
        assert_eq!(args(Some(false), true)?, base);
        let mut expected = base.to_vec();
        expected.push("--analytics");
        assert_eq!(args(Some(true), true)?, expected);
        let mut expected = base.to_vec();
        expected.push("--no-crash-reports");
        assert_eq!(args(None, false)?, expected);
        expected.insert(base.len(), "--analytics");
        assert_eq!(args(Some(true), false)?, expected);
        Ok(())
    }
}
