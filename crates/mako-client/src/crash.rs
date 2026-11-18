use std::fmt::Write as _;
use std::io;
use std::panic::PanicHookInfo;
use std::path::Path;

use crate::menu::config_dir;

pub struct Report<'a> {
    pub time: &'a str,
    pub message: &'a str,
    pub location: &'a str,
    pub thread: &'a str,
    pub backtrace: &'a str,
}

pub fn install() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        record(info);
        previous(info);
    }));
}

fn record(info: &PanicHookInfo<'_>) {
    let Some(dir) = config_dir().map(|dir| dir.join("crash-reports")) else {
        return;
    };
    let now = jiff::Zoned::now();
    let message = info
        .payload()
        .downcast_ref::<&str>()
        .map(|text| (*text).to_owned())
        .or_else(|| info.payload().downcast_ref::<String>().cloned())
        .map(|message| mako_auth::redact(&message))
        .unwrap_or_else(|| "unknown panic payload".to_owned());
    let location = info.location().map_or_else(
        || "unknown".to_owned(),
        |location| mako_auth::redact(&location.to_string()),
    );
    let thread = std::thread::current();
    let backtrace = std::backtrace::Backtrace::force_capture().to_string();
    let report = Report {
        time: &now.strftime("%Y-%m-%d %H:%M:%S").to_string(),
        message: &message,
        location: &location,
        thread: thread.name().unwrap_or("unnamed"),
        backtrace: &backtrace,
    };
    let name = format!("crash-{}-client.txt", now.strftime("%Y-%m-%d_%H.%M.%S"));
    let _ = write(&dir, &name, &report);
    crate::telemetry::record_panic(&message, &location, report.thread, &backtrace);
}

pub fn render(report: &Report<'_>) -> String {
    let mut text = String::new();
    let _ = writeln!(text, "---- Mako Client crash report ----");
    let _ = writeln!(text, "Time: {}", report.time);
    let _ = writeln!(text, "Client version: {}", env!("CARGO_PKG_VERSION"));
    let _ = writeln!(
        text,
        "OS: {} ({})",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    let _ = writeln!(text, "Thread: {}", report.thread);
    let _ = writeln!(text, "Message: {}", report.message);
    let _ = writeln!(text, "Location: {}", report.location);
    let _ = writeln!(text, "\nBacktrace:\n{}", report.backtrace);
    text
}

pub fn write(dir: &Path, name: &str, report: &Report<'_>) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join(name), render(report))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Report<'static> {
        Report {
            time: "2026-11-14 10:00:00",
            message: "boom",
            location: "src/app.rs:1:1",
            thread: "main",
            backtrace: "0: frame",
        }
    }

    #[test]
    fn the_report_has_the_expected_fields_and_no_environment() {
        let text = render(&sample());
        for needle in [
            "Mako Client crash report",
            "Time: 2026-11-14 10:00:00",
            "Client version: ",
            "OS: ",
            "Thread: main",
            "Message: boom",
            "Location: src/app.rs:1:1",
            "0: frame",
        ] {
            assert!(text.contains(needle), "{needle}");
        }
        assert!(!text.contains("PATH="));
    }

    #[test]
    fn the_report_is_written_into_a_new_folder() {
        let dir = tempfile::tempdir().unwrap();
        let reports = dir.path().join("crash-reports");
        write(&reports, "crash-x-client.txt", &sample()).unwrap();
        let text = std::fs::read_to_string(reports.join("crash-x-client.txt")).unwrap();
        assert!(text.contains("Message: boom"));
    }

    #[test]
    fn a_failed_write_returns_an_error_without_panicking() {
        let dir = tempfile::tempdir().unwrap();
        let blocker = dir.path().join("file");
        std::fs::write(&blocker, b"x").unwrap();
        assert!(write(&blocker.join("crash-reports"), "a.txt", &sample()).is_err());
    }
}
