use std::fs;
use std::path::Path;

use thiserror::Error;

use crate::catalog::Snapshot;
use crate::store::write_atomic;

const SNAPSHOT_FILE: &str = "snapshot.json";
const ETAG_FILE: &str = "snapshot.etag";

/// One HTTP answer. The launcher implements [`Fetch`] with its own client (10 s timeout, size limit).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    pub etag: Option<String>,
    pub body: Vec<u8>,
}

pub trait Fetch {
    fn get(&self, url: &str, if_none_match: Option<&str>) -> Result<Reply, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Synced {
    /// A new snapshot was downloaded and saved.
    Fresh,
    /// `304`: the saved snapshot is current.
    Unchanged,
    /// Peakstone could not be used; the last good snapshot is used instead.
    Offline(String),
}

#[derive(Debug, Error)]
pub enum SyncError {
    #[error("Peakstone is unreachable and there is no saved catalog: {0}")]
    NoCatalog(String),
    #[error("the catalog could not be saved: {0}")]
    Save(#[from] std::io::Error),
}

fn saved(cache: &Path) -> Option<(Snapshot, Option<String>)> {
    let body = fs::read(cache.join(SNAPSHOT_FILE)).ok()?;
    let snapshot = Snapshot::parse(&body).ok()?;
    let etag = fs::read_to_string(cache.join(ETAG_FILE))
        .ok()
        .map(|e| e.trim().to_owned())
        .filter(|e| !e.is_empty());
    Some((snapshot, etag))
}

fn fallback(
    last: Option<(Snapshot, Option<String>)>,
    why: String,
) -> Result<(Snapshot, Synced), SyncError> {
    match last {
        Some((snapshot, _)) => Ok((snapshot, Synced::Offline(why))),
        None => Err(SyncError::NoCatalog(why)),
    }
}

/// Fetches `<base>/snapshot.json` (the staging catalog until peakstone.app serves the API) with the saved ETag. A new snapshot is saved only when it parses and is not older than the
/// saved one (a stale CDN copy never rolls the catalog back); otherwise the last good snapshot is kept.
pub fn sync(fetch: &dyn Fetch, base: &str, cache: &Path) -> Result<(Snapshot, Synced), SyncError> {
    let last = saved(cache);
    let etag = last.as_ref().and_then(|(_, e)| e.as_deref());
    let reply = match fetch.get(
        &format!("{}/snapshot.json", base.trim_end_matches('/')),
        etag,
    ) {
        Ok(reply) => reply,
        Err(e) => return fallback(last, e),
    };
    match reply.status {
        304 => match last {
            Some((snapshot, _)) => Ok((snapshot, Synced::Unchanged)),
            None => Err(SyncError::NoCatalog(
                "HTTP 304 without a saved catalog".to_owned(),
            )),
        },
        200 => {
            let snapshot = match Snapshot::parse(&reply.body) {
                Ok(s) => s,
                Err(e) => return fallback(last, e.to_string()),
            };
            if let Some((old, _)) = &last
                && snapshot.cursor_seq() < old.cursor_seq()
            {
                return fallback(
                    last,
                    "the downloaded catalog is older than the saved one".to_owned(),
                );
            }
            write_atomic(&cache.join(SNAPSHOT_FILE), &reply.body)?;
            match &reply.etag {
                Some(e) => write_atomic(&cache.join(ETAG_FILE), e.as_bytes())?,
                None => {
                    let _ = fs::remove_file(cache.join(ETAG_FILE));
                }
            }
            Ok((snapshot, Synced::Fresh))
        }
        status => fallback(last, format!("Peakstone answered HTTP {status}")),
    }
}
