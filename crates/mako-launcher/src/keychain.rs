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

fn piece_name(index: usize) -> String {
    if index == 0 {
        ITEM.to_string()
    } else {
        format!("{ITEM}.{index}")
    }
}

pub struct TokenStore {
    items: Box<dyn Items>,
}

impl TokenStore {
    pub fn new(items: Box<dyn Items>) -> Self {
        Self { items }
    }

    pub fn load(&self) -> Result<Option<Secret>, String> {
        let mut bytes = Zeroizing::new(Vec::new());
        for index in 0..MAX_PIECES {
            match self.items.get(&piece_name(index))? {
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

    pub fn save(&self, token: &Secret) -> Result<(), String> {
        let pieces: Vec<&[u8]> = token.expose().as_bytes().chunks(PIECE_BYTES).collect();
        if pieces.is_empty() || pieces.len() > MAX_PIECES {
            return Err("The sign-in is too large for the system keychain.".into());
        }
        for (index, piece) in pieces.iter().enumerate() {
            self.items.set(&piece_name(index), piece)?;
        }
        for index in pieces.len()..MAX_PIECES {
            self.items.delete(&piece_name(index))?;
        }
        Ok(())
    }

    pub fn delete(&self) -> Result<(), String> {
        for index in 0..MAX_PIECES {
            self.items.delete(&piece_name(index))?;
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
        assert_eq!(store.load().unwrap(), None);
        let long = Secret::new("M.C5".repeat(1500));
        store.save(&long).unwrap();
        assert_eq!(items.0.lock().unwrap().len(), 3);
        assert_eq!(store.load().unwrap(), Some(long));
        let short = Secret::new("short-token".into());
        store.save(&short).unwrap();
        assert_eq!(items.0.lock().unwrap().len(), 1);
        assert_eq!(store.load().unwrap(), Some(short));
        store.delete().unwrap();
        assert!(items.0.lock().unwrap().is_empty());
        assert_eq!(store.load().unwrap(), None);
        assert!(
            store
                .save(&Secret::new("x".repeat(PIECE_BYTES * MAX_PIECES + 1)))
                .is_err()
        );
    }
}
