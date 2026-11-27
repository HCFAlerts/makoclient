//! The launcher side of the Peakstone contract v1 (`docs/peakstone-api.md`): the catalog snapshot, keeping the last
//! good copy for offline use, verifying a package before it touches the disk, storing it per game version, and the
//! `mako://install/<id>@<version>` link. No HTTP client here: the launcher passes a [`sync::Fetch`].

pub mod catalog;
pub mod link;
pub mod package;
pub mod store;
pub mod sync;

pub use catalog::{FileRef, Project, Snapshot, Version};
pub use package::{TRUSTED_KEYS, TrustedKey, Verified, verify_package};
