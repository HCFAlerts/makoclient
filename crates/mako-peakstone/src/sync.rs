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

/// Fetches `<base>/snapshot.json` with the saved ETag. A new snapshot is saved only when it parses and is not older than
/// the saved one (a stale CDN copy never rolls the catalog back); otherwise the last good snapshot is kept.
pub fn sync(fetch: &dyn Fetch, base: &str, cache: &Path) -> Result<(Snapshot, Synced), SyncError> {
    sync_from(fetch, &[base], cache)
}

/// Like [`sync`], trying each base address in order until one gives a usable answer: a new snapshot, or `304` for the
/// saved one. An address that is unreachable, answers another status, or sends a snapshot that does not parse or is
/// older than the saved one is skipped. When none works, the last good snapshot is kept.
///
/// Mako tries `peakstone.app` first and the staging bucket second, so the same build works before and after
/// peakstone.app serves the catalog.
pub fn sync_from(
    fetch: &dyn Fetch,
    bases: &[&str],
    cache: &Path,
) -> Result<(Snapshot, Synced), SyncError> {
    let last = saved(cache);
    let etag = last.as_ref().and_then(|(_, e)| e.as_deref());
    let mut why = "no catalog address".to_owned();
    for base in bases {
        let reply = match fetch.get(
            &format!("{}/snapshot.json", base.trim_end_matches('/')),
            etag,
        ) {
            Ok(reply) => reply,
            Err(e) => {
                why = e;
                continue;
            }
        };
        match reply.status {
            304 => match last {
                Some((snapshot, _)) => return Ok((snapshot, Synced::Unchanged)),
                None => why = "HTTP 304 without a saved catalog".to_owned(),
            },
            200 => match Snapshot::parse(&reply.body) {
                Err(e) => why = e.to_string(),
                Ok(snapshot)
                    if last
                        .as_ref()
                        .is_some_and(|(old, _)| snapshot.cursor_seq() < old.cursor_seq()) =>
                {
                    why = "the downloaded catalog is older than the saved one".to_owned();
                }
                Ok(snapshot) => {
                    write_atomic(&cache.join(SNAPSHOT_FILE), &reply.body)?;
                    match &reply.etag {
                        Some(e) => write_atomic(&cache.join(ETAG_FILE), e.as_bytes())?,
                        None => {
                            let _ = fs::remove_file(cache.join(ETAG_FILE));
                        }
                    }
                    return Ok((snapshot, Synced::Fresh));
                }
            },
            status => why = format!("Peakstone answered HTTP {status}"),
        }
    }
    fallback(last, why)
}
