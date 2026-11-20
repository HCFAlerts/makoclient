use std::io::Read;
use std::path::Path;

use serde::{Deserialize, Serialize};

pub const HINT_FILE: &str = "import-hint.txt";
const MAX_HINT_BYTES: u64 = 32;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HintState {
    #[default]
    Open,
    Shown,
    Dismissed,
    Imported,
}

impl HintState {
    const ALL: [Self; 4] = [Self::Open, Self::Shown, Self::Dismissed, Self::Imported];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Shown => "shown",
            Self::Dismissed => "dismissed",
            Self::Imported => "imported",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|state| state.id() == id)
    }
}

pub fn load_hint(config_dir: &Path) -> HintState {
    let Ok(file) = std::fs::File::open(config_dir.join(HINT_FILE)) else {
        return HintState::Open;
    };
    let mut text = String::new();
    if file
        .take(MAX_HINT_BYTES + 1)
        .read_to_string(&mut text)
        .is_err()
        || text.len() as u64 > MAX_HINT_BYTES
    {
        return HintState::Shown;
    }
    HintState::from_id(text.trim()).unwrap_or(HintState::Shown)
}

pub fn mark_hint(config_dir: &Path, state: HintState) -> std::io::Result<()> {
    if !config_dir.is_absolute() {
        return Err(std::io::Error::other(
            "the Mako settings folder must be an absolute path",
        ));
    }
    if state <= load_hint(config_dir) {
        return Ok(());
    }
    crate::apply::write_atomic(&config_dir.join(HINT_FILE), state.id().as_bytes())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;

    #[test]
    fn the_hint_closes_once_and_never_reopens() {
        let tmp = TempDir::new();
        assert_eq!(load_hint(&tmp.0), HintState::Open);
        mark_hint(&tmp.0, HintState::Open).unwrap();
        assert!(!tmp.0.join(HINT_FILE).exists());
        mark_hint(&tmp.0, HintState::Shown).unwrap();
        assert_eq!(load_hint(&tmp.0), HintState::Shown);
        mark_hint(&tmp.0, HintState::Dismissed).unwrap();
        mark_hint(&tmp.0, HintState::Shown).unwrap();
        assert_eq!(load_hint(&tmp.0), HintState::Dismissed);
        mark_hint(&tmp.0, HintState::Imported).unwrap();
        mark_hint(&tmp.0, HintState::Dismissed).unwrap();
        assert_eq!(load_hint(&tmp.0), HintState::Imported);
        assert!(mark_hint(Path::new("relative"), HintState::Shown).is_err());
    }

    #[test]
    fn a_broken_hint_file_counts_as_seen() {
        let tmp = TempDir::new();
        tmp.write(HINT_FILE, "maybe");
        assert_eq!(load_hint(&tmp.0), HintState::Shown);
        tmp.write(HINT_FILE, &"x".repeat(100));
        assert_eq!(load_hint(&tmp.0), HintState::Shown);
        tmp.write(HINT_FILE, "dismissed\n");
        assert_eq!(load_hint(&tmp.0), HintState::Dismissed);
    }
}
