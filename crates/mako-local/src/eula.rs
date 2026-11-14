use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::fsutil::{now_ms, write_atomic};

pub const EULA_URL: &str = "https://aka.ms/MinecraftEULA";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Acceptance(());

#[derive(Serialize, Deserialize)]
struct Marker {
    accepted: bool,
    url: String,
    accepted_at_ms: u64,
}

#[derive(Debug, Clone)]
pub struct EulaStore {
    marker: PathBuf,
}

impl EulaStore {
    pub fn new(marker: PathBuf) -> Self {
        Self { marker }
    }

    pub fn acceptance(&self) -> Option<Acceptance> {
        let marker: Marker = serde_json::from_slice(&std::fs::read(&self.marker).ok()?).ok()?;
        (marker.accepted && marker.url == EULA_URL).then_some(Acceptance(()))
    }

    pub fn is_accepted(&self) -> bool {
        self.acceptance().is_some()
    }

    pub fn accept(&self) -> Result<Acceptance> {
        let marker = Marker {
            accepted: true,
            url: EULA_URL.into(),
            accepted_at_ms: now_ms(),
        };
        let bytes = serde_json::to_vec_pretty(&marker)
            .map_err(|error| crate::error::Error::World(error.to_string()))?;
        write_atomic(&self.marker, &bytes)?;
        Ok(Acceptance(()))
    }
}

pub fn write_eula_file(world_dir: &Path, _proof: &Acceptance) -> Result<()> {
    let text = format!(
        "#By changing the setting below to TRUE you are indicating your agreement to the Minecraft EULA ({EULA_URL}).\n#Accepted in Mako Client.\neula=true\n"
    );
    write_atomic(&world_dir.join("eula.txt"), text.as_bytes())?;
    Ok(())
}

#[cfg(test)]
mod tests;
