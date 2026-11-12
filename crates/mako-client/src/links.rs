use std::io;
use std::process::{Command, Stdio};

const MAX_URL_CHARS: usize = 2048;

pub fn is_allowed(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    (lower.starts_with("http://") || lower.starts_with("https://"))
        && url.chars().count() <= MAX_URL_CHARS
        && !url.chars().any(|c| c.is_control() || c.is_whitespace())
}

fn opener(url: &str) -> Command {
    if cfg!(windows) {
        let mut command = Command::new("rundll32");
        command.arg("url.dll,FileProtocolHandler").arg(url);
        command
    } else if cfg!(target_os = "macos") {
        let mut command = Command::new("open");
        command.arg(url);
        command
    } else {
        let mut command = Command::new("xdg-open");
        command.arg(url);
        command
    }
}

pub fn open(url: &str) -> io::Result<()> {
    if !is_allowed(url) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "only http and https links can be opened",
        ));
    }
    let mut child = opener(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_web_links_are_allowed() {
        assert!(is_allowed("https://example.com/path?q=1"));
        assert!(is_allowed("HTTP://example.com"));
        assert!(!is_allowed("file:///etc/passwd"));
        assert!(!is_allowed("javascript:alert(1)"));
        assert!(!is_allowed("ftp://example.com"));
        assert!(!is_allowed("https://exa mple.com"));
        assert!(!is_allowed("https://example.com\n--evil"));
        assert!(!is_allowed("-h"));
        assert!(!is_allowed(&format!("https://{}", "a".repeat(3000))));
        assert!(open("file:///x").is_err());
    }
}
