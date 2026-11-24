use mako_auth::Secret;
use zeroize::Zeroizing;

const SERVICE: &str = if cfg!(feature = "dev") {
    "eu.makomc.launcher.dev"
} else {
    "eu.makomc.launcher"
};
const ITEM: &str = "microsoft-refresh-token";
const PIECE_BYTES: usize = 2048;
const MAX_PIECES: usize = 8;

pub trait Items: Send + Sync {
    fn get(&self, name: &str) -> Result<Option<Vec<u8>>, String>;
    fn set(&self, name: &str, value: &[u8]) -> Result<(), String>;
    fn delete(&self, name: &str) -> Result<(), String>;
}

pub struct SystemKeychain;

fn entry(name: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, name).map_err(|error| error.to_string())
}

impl Items for SystemKeychain {
    fn get(&self, name: &str) -> Result<Option<Vec<u8>>, String> {
        match entry(name)?.get_secret() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    }

    fn set(&self, name: &str, value: &[u8]) -> Result<(), String> {
        entry(name)?
            .set_secret(value)
            .map_err(|error| error.to_string())
    }

    fn delete(&self, name: &str) -> Result<(), String> {
        match entry(name)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(error.to_string()),
        }
    }
}

fn piece_name(account: Option<&str>, index: usize) -> String {
    let base = match account {
        Some(uuid) => format!("{ITEM}.{uuid}"),
        None => ITEM.to_string(),
    };
    if index == 0 {
        base
    } else {
        format!("{base}.{index}")
    }
}

pub fn valid_profile_id(id: &str) -> bool {
    (1..=36).contains(&id.len()) && id.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-')
}

pub struct TokenStore {
    items: Box<dyn Items>,
}

impl TokenStore {
    pub fn new(items: Box<dyn Items>) -> Self {
        Self { items }
    }

    pub fn load(&self, account: Option<&str>) -> Result<Option<Secret>, String> {
        let mut bytes = Zeroizing::new(Vec::new());
        for index in 0..MAX_PIECES {
            match self.items.get(&piece_name(account, index))? {
                Some(piece) => bytes.extend_from_slice(&Zeroizing::new(piece)),
                None if index == 0 => return Ok(None),
                None => break,
            }
        }
        let text = std::str::from_utf8(&bytes).map_err(|_| "The saved sign-in is damaged.")?;
        if text.is_empty() {
            return Ok(None);
        }
        Ok(Some(Secret::new(text.to_string())))
    }

    pub fn save(&self, account: Option<&str>, token: &Secret) -> Result<(), String> {
        if account.is_some_and(|id| !valid_profile_id(id)) {
            return Err("The account id is not valid.".into());
        }
        let pieces: Vec<&[u8]> = token.expose().as_bytes().chunks(PIECE_BYTES).collect();
        if pieces.is_empty() || pieces.len() > MAX_PIECES {
            return Err("The sign-in is too large for the system keychain.".into());
        }
        for (index, piece) in pieces.iter().enumerate() {
            self.items.set(&piece_name(account, index), piece)?;
        }
        for index in pieces.len()..MAX_PIECES {
            self.items.delete(&piece_name(account, index))?;
        }
        Ok(())
    }

    pub fn delete(&self, account: Option<&str>) -> Result<(), String> {
        for index in 0..MAX_PIECES {
            self.items.delete(&piece_name(account, index))?;
        }
        Ok(())
    }
}

#[cfg(test)]
pub mod tests {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    use super::*;

    #[derive(Clone, Default)]
    pub struct MemoryItems(pub Arc<Mutex<HashMap<String, Vec<u8>>>>);

    impl Items for MemoryItems {
        fn get(&self, name: &str) -> Result<Option<Vec<u8>>, String> {
            Ok(self.0.lock().unwrap().get(name).cloned())
        }

        fn set(&self, name: &str, value: &[u8]) -> Result<(), String> {
            assert!(value.len() <= 2560, "Credential Manager limit");
            self.0.lock().unwrap().insert(name.into(), value.to_vec());
            Ok(())
        }

        fn delete(&self, name: &str) -> Result<(), String> {
            self.0.lock().unwrap().remove(name);
            Ok(())
        }
    }

    #[test]
    fn long_tokens_are_split_and_joined_and_old_pieces_are_removed() {
        let items = MemoryItems::default();
        let store = TokenStore::new(Box::new(items.clone()));
        assert_eq!(store.load(None).unwrap(), None);
        let long = Secret::new("M.C5".repeat(1500));
        store.save(None, &long).unwrap();
        assert_eq!(items.0.lock().unwrap().len(), 3);
        assert_eq!(store.load(None).unwrap(), Some(long));
        let short = Secret::new("short-token".into());
        store.save(None, &short).unwrap();
        assert_eq!(items.0.lock().unwrap().len(), 1);
        assert_eq!(store.load(None).unwrap(), Some(short));
        store.delete(None).unwrap();
        assert!(items.0.lock().unwrap().is_empty());
        assert_eq!(store.load(None).unwrap(), None);
        assert!(
            store
                .save(None, &Secret::new("x".repeat(PIECE_BYTES * MAX_PIECES + 1)))
                .is_err()
        );
    }

    #[test]
    fn each_account_has_its_own_entry_and_the_old_single_entry_stays_apart() {
        let items = MemoryItems::default();
        let store = TokenStore::new(Box::new(items.clone()));
        let (first, second) = (Some("aaaa"), Some("bbbb"));
        store.save(first, &Secret::new("one".into())).unwrap();
        store.save(second, &Secret::new("two".into())).unwrap();
        store.save(None, &Secret::new("old".into())).unwrap();
        assert_eq!(store.load(first).unwrap(), Some(Secret::new("one".into())));
        assert_eq!(store.load(second).unwrap(), Some(Secret::new("two".into())));
        assert_eq!(store.load(None).unwrap(), Some(Secret::new("old".into())));
        store.delete(first).unwrap();
        assert_eq!(store.load(first).unwrap(), None);
        assert_eq!(store.load(second).unwrap(), Some(Secret::new("two".into())));
        assert!(store.save(Some("../x"), &Secret::new("x".into())).is_err());
    }

    #[test]
    fn account_entries_are_named_after_the_profile_and_removal_deletes_every_piece() {
        let items = MemoryItems::default();
        let store = TokenStore::new(Box::new(items.clone()));
        let uuid = "069a79f444e94726a5befca90e38aaf5";
        let other = "853c80ef3c3749fdaa49938b674adae6";
        store
            .save(Some(uuid), &Secret::new("R".repeat(PIECE_BYTES * 2 + 1)))
            .unwrap();
        store
            .save(Some(other), &Secret::new("other".into()))
            .unwrap();
        let mut names: Vec<String> = items.0.lock().unwrap().keys().cloned().collect();
        names.sort();
        assert_eq!(
            names,
            [
                format!("{ITEM}.{uuid}"),
                format!("{ITEM}.{uuid}.1"),
                format!("{ITEM}.{uuid}.2"),
                format!("{ITEM}.{other}"),
            ]
        );
        store.delete(Some(uuid)).unwrap();
        let names: Vec<String> = items.0.lock().unwrap().keys().cloned().collect();
        assert_eq!(names, [format!("{ITEM}.{other}")]);
        store.delete(Some(other)).unwrap();
        assert!(items.0.lock().unwrap().is_empty());
    }
}
