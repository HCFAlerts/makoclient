use std::io::Read;
use std::path::Path;

use serde_json::Value;

use crate::report::{Reason, Unmapped, note};

pub(crate) const MAX_FILE_BYTES: u64 = 1 << 20;
const MAX_NAME_CHARS: usize = 64;

#[derive(Debug, thiserror::Error)]
pub(crate) enum ReadError {
    #[error("the file does not exist")]
    Missing,
    #[error("the file is larger than 1 MiB")]
    TooLarge,
    #[error("the file cannot be read")]
    Unreadable,
    #[error("the file name looks like an account or token file")]
    Refused,
}

impl ReadError {
    fn reason(&self) -> Reason {
        match self {
            Self::Missing | Self::Unreadable => Reason::Unreadable,
            Self::TooLarge => Reason::TooLarge,
            Self::Refused => Reason::Refused,
        }
    }
}

pub(crate) fn is_secret_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    ["account", "credential", "token", "secret", "password"]
        .iter()
        .any(|word| lower.contains(word))
}

pub(crate) fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().count() <= MAX_NAME_CHARS
        && !name.starts_with('.')
        && !name.contains("..")
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | ' '))
}

pub(crate) fn read_text(path: &Path) -> Result<String, ReadError> {
    let bytes = read_bytes(path, MAX_FILE_BYTES)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

pub(crate) fn read_bytes(path: &Path, limit: u64) -> Result<Vec<u8>, ReadError> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or(ReadError::Refused)?;
    if is_secret_name(name) {
        return Err(ReadError::Refused);
    }
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(ReadError::Missing);
        }
        Err(_) => return Err(ReadError::Unreadable),
    };
    let meta = file.metadata().map_err(|_| ReadError::Unreadable)?;
    if !meta.is_file() {
        return Err(ReadError::Unreadable);
    }
    if meta.len() > limit {
        return Err(ReadError::TooLarge);
    }
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ReadError::Unreadable)?;
    if bytes.len() as u64 > limit {
        return Err(ReadError::TooLarge);
    }
    Ok(bytes)
}

#[derive(Debug, Default)]
pub(crate) struct Scan {
    pub unmapped: Vec<Unmapped>,
}

impl Scan {
    pub fn text(&mut self, path: &Path, label: &str) -> Option<String> {
        match read_text(path) {
            Ok(text) => Some(text),
            Err(ReadError::Missing) => None,
            Err(error) => {
                self.unmapped.push(note(label, error.reason()));
                None
            }
        }
    }

    pub fn bytes(&mut self, path: &Path, label: &str, limit: u64) -> Option<Vec<u8>> {
        match read_bytes(path, limit) {
            Ok(bytes) => Some(bytes),
            Err(ReadError::Missing) => None,
            Err(error) => {
                self.unmapped.push(note(label, error.reason()));
                None
            }
        }
    }

    pub fn json(&mut self, path: &Path, label: &str) -> Option<Value> {
        let text = self.text(path, label)?;
        match serde_json::from_str::<Value>(&text) {
            Ok(value) => Some(value),
            Err(_) => {
                self.unmapped.push(note(label, Reason::BadFormat));
                None
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;

    #[test]
    fn account_and_token_files_are_refused_even_when_small_and_valid() {
        let tmp = TempDir::new();
        for name in [
            "accounts.json",
            "account.txt",
            "accounts.local.json",
            "launcher_accounts.json",
            "launcher_accounts_microsoft_store.json",
            "my_credentials.json",
            "_IAS_ACCOUNTS.json",
            "token.txt",
        ] {
            tmp.write(name, "{}");
            assert!(
                matches!(read_text(&tmp.0.join(name)), Err(ReadError::Refused)),
                "{name}"
            );
        }
        tmp.write("mods.json", "{}");
        assert_eq!(read_text(&tmp.0.join("mods.json")).unwrap(), "{}");
    }

    #[test]
    fn oversized_and_missing_files_are_reported() {
        let tmp = TempDir::new();
        tmp.write("big.json", &" ".repeat(MAX_FILE_BYTES as usize + 1));
        assert!(matches!(
            read_text(&tmp.0.join("big.json")),
            Err(ReadError::TooLarge)
        ));
        assert!(matches!(
            read_text(&tmp.0.join("none.json")),
            Err(ReadError::Missing)
        ));
        tmp.write("edge.json", &" ".repeat(MAX_FILE_BYTES as usize));
        assert!(read_text(&tmp.0.join("edge.json")).is_ok());
    }

    #[test]
    fn names_with_separators_or_dots_are_not_valid_path_parts() {
        for bad in ["", "..", "a/b", "a\\b", ".hidden", "a..b", "x:y"] {
            assert!(!valid_name(bad), "{bad}");
        }
        for good in ["default", "pvp-1", "1.8", "My Profile"] {
            assert!(valid_name(good), "{good}");
        }
    }
}
