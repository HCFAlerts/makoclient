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
        .map(|message| redact(&message))
        .unwrap_or_else(|| "unknown panic payload".to_owned());
    let location = info.location().map_or_else(
        || "unknown".to_owned(),
        |location| redact(&location.to_string()),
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

const REDACTED: &str = "[redacted]";
const SECRET_KEYS: [&str; 5] = [
    "access_token",
    "refresh_token",
    "authorization",
    "bearer",
    "token",
];

pub fn redact(text: &str) -> String {
    redact_runs(&redact_pairs(text))
}

fn redact_pairs(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut i = 0;
    while i < bytes.len() {
        let after_word = i > 0 && is_word(bytes[i - 1]);
        match secret_value(bytes, i).filter(|_| !after_word) {
            Some((start, end)) => {
                out.push_str(&text[copied..start]);
                out.push_str(REDACTED);
                copied = end;
                i = end;
            }
            None => i += 1,
        }
    }
    out.push_str(&text[copied..]);
    out
}

fn secret_value(bytes: &[u8], at: usize) -> Option<(usize, usize)> {
    let key = SECRET_KEYS
        .into_iter()
        .find(|key| starts_with_ci(bytes, at, key))?;
    let after = at + key.len();
    let span = match key {
        "authorization" => {
            let start = skip_separator(bytes, after)?;
            (
                start,
                run_until(bytes, start, |b| matches!(b, b'\r' | b'\n' | b'"' | b'}')),
            )
        }
        "bearer" => {
            let start = skip_spaces(bytes, after);
            if start == after {
                return None;
            }
            (start, run_until(bytes, start, |b| !is_bearer_char(b)))
        }
        _ => {
            let start = skip_separator(bytes, after)?;
            (
                start,
                run_until(bytes, start, |b| {
                    b.is_ascii_whitespace()
                        || matches!(b, b'"' | b'\'' | b',' | b'&' | b';' | b'}' | b')' | b']')
                }),
            )
        }
    };
    (span.0 < span.1).then_some(span)
}

fn redact_runs(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut i = 0;
    while i < bytes.len() {
        if !is_run(bytes[i]) || (i > 0 && is_run(bytes[i - 1])) {
            i += 1;
            continue;
        }
        let end = run_until(bytes, i, |b| !is_run(b));
        let secret = jwt_end(bytes, i).or_else(|| is_long_secret(&bytes[i..end]).then_some(end));
        match secret {
            Some(stop) => {
                out.push_str(&text[copied..i]);
                out.push_str(REDACTED);
                copied = stop;
                i = stop;
            }
            None => i = end,
        }
    }
    out.push_str(&text[copied..]);
    out
}

fn jwt_end(bytes: &[u8], start: usize) -> Option<usize> {
    if !bytes[start..].starts_with(b"eyJ") {
        return None;
    }
    let mut i = start;
    for part in 0..3 {
        if part > 0 {
            if bytes.get(i).copied() != Some(b'.') {
                return None;
            }
            i += 1;
        }
        let end = run_until(bytes, i, |b| {
            !(b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        });
        if end == i {
            return None;
        }
        i = end;
    }
    Some(i)
}

fn is_long_secret(run: &[u8]) -> bool {
    run.len() >= 40 && run.iter().any(u8::is_ascii_digit)
}

fn starts_with_ci(bytes: &[u8], at: usize, key: &str) -> bool {
    bytes
        .get(at..at + key.len())
        .is_some_and(|candidate| candidate.eq_ignore_ascii_case(key.as_bytes()))
}

fn skip_separator(bytes: &[u8], mut i: usize) -> Option<usize> {
    if bytes.get(i).copied() == Some(b'"') {
        i += 1;
    }
    i = skip_spaces(bytes, i);
    if !matches!(bytes.get(i).copied(), Some(b'=' | b':')) {
        return None;
    }
    i = skip_spaces(bytes, i + 1);
    if bytes.get(i).copied() == Some(b'"') {
        i += 1;
    }
    Some(i)
}

fn skip_spaces(bytes: &[u8], mut i: usize) -> usize {
    while matches!(bytes.get(i).copied(), Some(b' ' | b'\t')) {
        i += 1;
    }
    i
}

fn run_until(bytes: &[u8], start: usize, stop: impl Fn(u8) -> bool) -> usize {
    let mut end = start;
    while end < bytes.len() && !stop(bytes[end]) {
        end += 1;
    }
    end
}

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn is_run(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=' | b'_' | b'-')
}

fn is_bearer_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'~' | b'+' | b'/' | b'=' | b'-')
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

    #[test]
    fn jwt_like_strings_are_redacted() {
        assert_eq!(
            redact("bad eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.c2ln_bmF0dXJl end"),
            "bad [redacted] end"
        );
    }

    #[test]
    fn long_base64_and_hex_runs_are_redacted_but_short_ones_are_kept() {
        let base64 = "Zm9vYmFyQUJDRGVGR0hJSktMTU5OUFFSU1RV0123456789+/";
        let hex = "0123456789abcdef0123456789abcdef0123456";
        assert_eq!(redact(&format!("a {base64} b")), "a [redacted] b");
        assert_eq!(redact(&format!("a {hex} b")), format!("a {hex} b"));
    }

    #[test]
    fn values_after_token_keys_are_redacted() {
        for (input, expected) in [
            (
                "login failed access_token=ABC123&user=me",
                "login failed access_token=[redacted]&user=me",
            ),
            (
                r#"{"refresh_token":"xyz"}"#,
                r#"{"refresh_token":"[redacted]"}"#,
            ),
            (r#"{"token": "abc"}"#, r#"{"token": "[redacted]"}"#),
            ("token=abc def", "token=[redacted] def"),
            (
                "Authorization: Bearer abc.def\nnext",
                "Authorization: [redacted]\nnext",
            ),
            ("Bearer abc.def", "Bearer [redacted]"),
        ] {
            assert_eq!(redact(input), expected, "{input}");
        }
    }

    #[test]
    fn ordinary_messages_are_kept() {
        let text = "player Steve crashed at src/app.rs:1:1 with 5 tokens";
        assert_eq!(redact(text), text);
    }
}
