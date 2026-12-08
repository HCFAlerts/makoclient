use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::keychain::valid_profile_id;

pub const MAX_ACCOUNTS: usize = 8;
const MAX_FILE_BYTES: u64 = 16 * 1024;
const MAX_NAME_BYTES: usize = 32;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Entry {
    pub uuid: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skin: Option<String>,
}

fn valid_skin(hash: &str) -> bool {
    (1..=128).contains(&hash.len()) && hash.bytes().all(|c| c.is_ascii_hexdigit())
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Roster {
    entries: Vec<Entry>,
    active: Option<String>,
}

impl Roster {
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn active(&self) -> Option<&str> {
        self.active.as_deref()
    }

    pub fn active_entry(&self) -> Option<&Entry> {
        let active = self.active.as_deref()?;
        self.entries.iter().find(|entry| entry.uuid == active)
    }

    pub fn set_skin(&mut self, uuid: &str, skin: Option<&str>) -> bool {
        let skin = skin.filter(|hash| valid_skin(hash)).map(str::to_string);
        match self.entries.iter_mut().find(|entry| entry.uuid == uuid) {
            Some(entry) if entry.skin != skin => {
                entry.skin = skin;
                true
            }
            _ => false,
        }
    }

    pub fn add(&mut self, uuid: &str, name: &str) -> bool {
        if !valid_profile_id(uuid) || name.len() > MAX_NAME_BYTES {
            return false;
        }
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.uuid == uuid) {
            entry.name = name.to_string();
        } else if self.entries.len() >= MAX_ACCOUNTS {
            return false;
        } else {
            self.entries.push(Entry {
                uuid: uuid.to_string(),
                name: name.to_string(),
                skin: None,
            });
        }
        self.active = Some(uuid.to_string());
        true
    }

    pub fn switch(&mut self, uuid: &str) -> bool {
        if self.entries.iter().all(|entry| entry.uuid != uuid) {
            return false;
        }
        self.active = Some(uuid.to_string());
        true
    }

    pub fn remove(&mut self, uuid: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|entry| entry.uuid != uuid);
        if self.entries.len() == before {
            return false;
        }
        if self.active.as_deref() == Some(uuid) {
            self.active = self.entries.first().map(|entry| entry.uuid.clone());
        }
        true
    }

    fn settle(&mut self) {
        let mut kept: Vec<Entry> = Vec::new();
        for mut entry in std::mem::take(&mut self.entries) {
            entry.skin = entry.skin.take().filter(|hash| valid_skin(hash));
            if valid_profile_id(&entry.uuid)
                && entry.name.len() <= MAX_NAME_BYTES
                && kept.len() < MAX_ACCOUNTS
                && kept.iter().all(|other| other.uuid != entry.uuid)
            {
                kept.push(entry);
            }
        }
        self.entries = kept;
        if self
            .active
            .as_deref()
            .is_none_or(|id| self.entries.iter().all(|entry| entry.uuid != id))
        {
            self.active = self.entries.first().map(|entry| entry.uuid.clone());
        }
    }

    pub fn load(path: &Path) -> Self {
        let mut bytes = Vec::new();
        let read =
            File::open(path).and_then(|file| file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes));
        if read.is_err() || bytes.len() as u64 > MAX_FILE_BYTES {
            return Self::default();
        }
        let mut roster: Self = serde_json::from_slice(&bytes).unwrap_or_default();
        roster.settle();
        roster
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let bytes = serde_json::to_vec_pretty(self)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let temporary = path.with_extension("tmp");
        let mut file = File::create(&temporary)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(temporary, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adding_an_account_makes_it_active_and_updates_a_renamed_one() {
        let mut roster = Roster::default();
        assert!(roster.add("aaaa", "Alpha"));
        assert!(roster.add("bbbb", "Beta"));
        assert_eq!(roster.active(), Some("bbbb"));
        assert!(roster.add("aaaa", "Alpha2"));
        assert_eq!(roster.entries().len(), 2);
        assert_eq!(roster.entries()[0].name, "Alpha2");
        assert_eq!(roster.active(), Some("aaaa"));
        assert!(!roster.add("../x", "Bad"));
        assert!(!roster.add("cccc", &"n".repeat(MAX_NAME_BYTES + 1)));
    }

    #[test]
    fn the_list_has_a_limit() {
        let mut roster = Roster::default();
        for index in 0..MAX_ACCOUNTS {
            assert!(roster.add(&format!("{index:04x}"), "Name"));
        }
        assert!(!roster.add("ffff", "Name"));
        assert!(roster.add("0003", "Renamed"));
        assert_eq!(roster.entries().len(), MAX_ACCOUNTS);
    }

    #[test]
    fn the_skin_hash_is_kept_for_the_head_and_must_be_a_plain_hash() {
        let mut roster = Roster::default();
        roster.add("aaaa", "Alpha");
        assert!(roster.set_skin("aaaa", Some("0123abcdEF")));
        assert!(!roster.set_skin("aaaa", Some("0123abcdEF")));
        assert_eq!(
            roster
                .active_entry()
                .and_then(|entry| entry.skin.as_deref()),
            Some("0123abcdEF")
        );
        assert!(roster.set_skin("aaaa", Some("../../x")));
        assert_eq!(roster.active_entry().unwrap().skin, None);
        assert!(!roster.set_skin("zzzz", Some("abcd")));
        assert!(roster.set_skin("aaaa", Some("abcd")));
        assert!(roster.set_skin("aaaa", None));
        assert_eq!(roster.active_entry().unwrap().skin, None);
        assert!(!serde_json::to_string(&roster).unwrap().contains("skin"));
    }

    #[test]
    fn switching_needs_a_known_account() {
        let mut roster = Roster::default();
        roster.add("aaaa", "Alpha");
        roster.add("bbbb", "Beta");
        assert!(roster.switch("aaaa"));
        assert_eq!(roster.active(), Some("aaaa"));
        assert!(!roster.switch("cccc"));
        assert_eq!(roster.active(), Some("aaaa"));
    }

    #[test]
    fn removing_the_active_account_picks_another_one() {
        let mut roster = Roster::default();
        roster.add("aaaa", "Alpha");
        roster.add("bbbb", "Beta");
        assert!(roster.remove("bbbb"));
        assert_eq!(roster.active(), Some("aaaa"));
        assert!(!roster.remove("bbbb"));
        assert!(roster.remove("aaaa"));
        assert!(roster.entries().is_empty());
        assert_eq!(roster.active(), None);
    }

    #[test]
    fn the_file_round_trips_and_bad_data_is_dropped() {
        let directory = std::env::temp_dir().join(format!("mako-roster-{}", std::process::id()));
        let path = directory.join("accounts.json");
        let _ = fs::remove_dir_all(&directory);
        assert!(Roster::load(&path).entries().is_empty());
        let mut roster = Roster::default();
        roster.add("aaaa", "Alpha");
        roster.add("bbbb", "Beta");
        roster.switch("aaaa");
        roster.save(&path).unwrap();
        assert_eq!(Roster::load(&path), roster);
        assert!(!fs::read_to_string(&path).unwrap().contains("token"));
        fs::write(
            &path,
            r#"{"entries":[{"uuid":"../x","name":"Bad"},{"uuid":"cccc","name":"Gamma"},{"uuid":"cccc","name":"Dup"}],"active":"zzzz"}"#,
        )
        .unwrap();
        let loaded = Roster::load(&path);
        assert_eq!(loaded.entries().len(), 1);
        assert_eq!(loaded.active(), Some("cccc"));
        fs::write(
            &path,
            r#"{"entries":[{"uuid":"cccc","name":"Gamma","skin":"../x"},{"uuid":"dddd","name":"Delta","skin":"ab12"},{"uuid":"eeee","name":"Old"}]}"#,
        )
        .unwrap();
        let loaded = Roster::load(&path);
        assert_eq!(loaded.entries()[0].skin, None);
        assert_eq!(loaded.entries()[1].skin.as_deref(), Some("ab12"));
        assert_eq!(loaded.entries()[2].skin, None);
        fs::write(&path, b"{").unwrap();
        assert!(Roster::load(&path).entries().is_empty());
        fs::remove_dir_all(directory).unwrap();
    }
}
