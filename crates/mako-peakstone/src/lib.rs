//! The launcher side of the Peakstone contract v1 (`docs/peakstone-api.md`): the catalog snapshot, keeping the last
//! good copy for offline use, verifying a package before it touches the disk, storing it per game version, and the
//! `mako://install/<id>@<version>` link, and the installed mods the launcher and the game share ([`mods`]). The HTTP
//! client is behind the `http` feature; tests pass their own [`sync::Fetch`].

pub mod catalog;
#[cfg(feature = "http")]
pub mod http;
pub mod link;
pub mod mods;
pub mod package;
pub mod store;
pub mod sync;

pub use catalog::{FileRef, Project, Snapshot, Version};
pub use package::{TRUSTED_KEYS, TrustedKey, Verified, verify_package};
