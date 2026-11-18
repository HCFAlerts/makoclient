use std::collections::VecDeque;
use std::io::{self, Write};
use std::sync::{Mutex, TryLockError};

const LINES: usize = 200;
const MAX_LINE: usize = 1024;

static TAIL: Mutex<Tail> = Mutex::new(Tail::new());

pub struct Tee;

impl Write for Tee {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let _ = io::stderr().write_all(buf);
        if let Ok(mut tail) = TAIL.lock() {
            tail.push(buf);
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        io::stderr().flush()
    }
}

pub fn snapshot() -> String {
    match TAIL.try_lock() {
        Ok(tail) => tail.text(),
        Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner().text(),
        Err(TryLockError::WouldBlock) => String::new(),
    }
}

struct Tail {
    lines: VecDeque<String>,
    partial: Vec<u8>,
}

impl Tail {
    const fn new() -> Self {
        Self {
            lines: VecDeque::new(),
            partial: Vec::new(),
        }
    }

    fn push(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            if byte == b'\n' {
                self.finish_line();
            } else if self.partial.len() < MAX_LINE * 4 {
                self.partial.push(byte);
            }
        }
    }

    fn finish_line(&mut self) {
        let raw = String::from_utf8_lossy(&self.partial).into_owned();
        self.partial.clear();
        let line = clean(raw.trim_end_matches('\r'));
        if self.lines.len() == LINES {
            self.lines.pop_front();
        }
        self.lines.push_back(line);
    }

    fn text(&self) -> String {
        let mut text = String::new();
        for line in &self.lines {
            text.push_str(line);
            text.push('\n');
        }
        text
    }
}

fn clean(line: &str) -> String {
    let mut line = mako_auth::redact(line);
    if let Some(at) = line.find("connecting to ") {
        line.truncate(at + "connecting to ".len());
        line.push_str("<server>");
    }
    let mut line = mask_ipv4(&line);
    if line.len() > MAX_LINE {
        let mut end = MAX_LINE;
        while !line.is_char_boundary(end) {
            end -= 1;
        }
        line.truncate(end);
    }
    line
}

fn mask_ipv4(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut i = 0;
    while i < bytes.len() {
        let starts_number = bytes[i].is_ascii_digit()
            && (i == 0 || !(bytes[i - 1].is_ascii_digit() || bytes[i - 1] == b'.'));
        if starts_number && let Some(end) = ipv4_end(bytes, i) {
            out.push_str(&text[copied..i]);
            out.push_str("<ip>");
            copied = end;
            i = end;
        } else {
            i += 1;
        }
    }
    out.push_str(&text[copied..]);
    out
}

fn ipv4_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut at = start;
    for group in 0..4 {
        let digits = bytes[at..]
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        if digits == 0 || digits > 3 {
            return None;
        }
        let value: u32 = std::str::from_utf8(&bytes[at..at + digits])
            .ok()?
            .parse()
            .ok()?;
        if value > 255 {
            return None;
        }
        at += digits;
        if group < 3 {
            if bytes.get(at) != Some(&b'.') {
                return None;
            }
            at += 1;
        }
    }
    Some(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text_of(input: &str) -> String {
        let mut tail = Tail::new();
        tail.push(input.as_bytes());
        tail.text()
    }

    #[test]
    fn only_the_last_lines_are_kept() {
        let mut tail = Tail::new();
        for n in 0..(LINES + 50) {
            tail.push(format!("line {n}\n").as_bytes());
        }
        let text = tail.text();
        assert_eq!(text.lines().count(), LINES);
        assert!(text.starts_with("line 50\n"));
        assert!(text.ends_with(&format!("line {}\n", LINES + 49)));
    }

    #[test]
    fn a_line_split_over_two_writes_is_joined() {
        let mut tail = Tail::new();
        tail.push(b"hello ");
        tail.push(b"world\r\nnext\n");
        assert_eq!(tail.text(), "hello world\nnext\n");
    }

    #[test]
    fn tokens_are_redacted_in_the_tail() {
        let text = text_of("login failed access_token=ABC123&user=me\n");
        assert!(!text.contains("ABC123"));
        assert!(text.contains("[redacted]"));
    }

    #[test]
    fn server_and_ip_addresses_are_removed() {
        let text = text_of(
            "connecting to play.example.net:25565\nlost 192.168.0.12:25565 and 8.8.8.8\n",
        );
        assert!(!text.contains("example.net"));
        assert!(!text.contains("192.168"));
        assert!(!text.contains("8.8.8.8"));
        assert!(text.contains("connecting to <server>"));
        assert!(text.contains("<ip>:25565"));
    }

    #[test]
    fn versions_and_numbers_are_kept() {
        let text = text_of("version 1.8.9 driver 31.0.101.4502 value 300.1.1.1\n");
        assert_eq!(text, "version 1.8.9 driver 31.0.101.4502 value 300.1.1.1\n");
    }

    #[test]
    fn a_very_long_line_is_cut() {
        let text = text_of(&format!("{}\n", "x".repeat(MAX_LINE * 3)));
        assert_eq!(text.trim_end().len(), MAX_LINE);
    }
}
