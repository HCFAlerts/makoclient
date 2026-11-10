use std::path::Path;
use std::process::{Child, Command, Stdio};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::preferences::Preferences;

#[derive(Clone, Copy, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum Target {
    Demo,
    Server { index: usize },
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

pub fn arguments(preferences: &Preferences, target: Target) -> Result<Vec<String>> {
    preferences.validate()?;
    let mut args = vec!["--name".into(), preferences.player_name.clone()];
    if let Target::Server { index } = target {
        let server = preferences
            .servers
            .get(index)
            .context("Select a saved server.")?;
        args.extend(["--connect".into(), server.address.clone()]);
    }
    if !preferences.vsync {
        args.push("--no-vsync".into());
    }
    if preferences.checker {
        args.push("--checker".into());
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

    fn start(&mut self, command: &mut Command) -> Result<Session> {
        if self.status()?.running {
            bail!("The client is already running.");
        }
        self.child = Some(command.spawn().context("Could not start the client.")?);
        self.session = Session {
            running: true,
            ..Session::default()
        };
        Ok(self.session.clone())
    }

    pub fn launch(&mut self, executable: &Path, log: &Path, args: &[String]) -> Result<Session> {
        if self.status()?.running {
            bail!("The client is already running.");
        }
        if !executable.is_file() {
            bail!("Client executable was not found. Build mako-client beside the launcher first.");
        }
        let output = std::fs::File::create(log).context("Could not create the client log.")?;
        let mut command = Command::new(executable);
        command
            .args(args)
            .stdin(Stdio::null())
            .stdout(output.try_clone()?)
            .stderr(output);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        self.start(&mut command)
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
            _ => {}
        }
    }

    #[test]
    fn prevents_duplicate_launch_and_can_stop_and_restart() -> Result<()> {
        let mut client = ClientProcess::default();
        assert!(client.start(&mut fixture("sleep")?)?.running);
        assert!(client.start(&mut fixture("sleep")?).is_err());
        assert!(!client.stop()?.running);
        assert!(!client.status()?.running);
        assert!(client.start(&mut fixture("sleep")?)?.running);
        client.stop()?;
        Ok(())
    }

    #[test]
    fn collects_success_and_failure_exits() -> Result<()> {
        for (mode, code) in [("success", 0), ("failure", 23)] {
            let mut client = ClientProcess::default();
            client.start(&mut fixture(mode)?)?;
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

    #[test]
    fn builds_only_valid_client_arguments() -> Result<()> {
        let preferences = Preferences {
            vsync: false,
            checker: true,
            ..Preferences::default()
        };
        assert_eq!(
            arguments(&preferences, Target::Demo)?,
            ["--name", "MakoDev", "--no-vsync", "--checker"]
        );
        assert_eq!(
            arguments(&preferences, Target::Server { index: 0 })?,
            [
                "--name",
                "MakoDev",
                "--connect",
                "localhost:25570",
                "--no-vsync",
                "--checker"
            ]
        );
        assert!(arguments(&preferences, Target::Server { index: 1 }).is_err());
        Ok(())
    }
}
