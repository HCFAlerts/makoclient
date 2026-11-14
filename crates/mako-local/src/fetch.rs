use std::io::{Read, Write};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use sha1::{Digest, Sha1};
use url::Url;

use crate::error::{Error, Result};

pub const OFFICIAL_HOSTS: [&str; 4] = [
    "piston-meta.mojang.com",
    "piston-data.mojang.com",
    "launchermeta.mojang.com",
    "launcher.mojang.com",
];

const CHUNK: usize = 64 * 1024;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(900);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_REDIRECTS: usize = 5;

pub fn official(url: &str) -> Result<Url> {
    let parsed = Url::parse(url).map_err(|_| Error::UntrustedUrl(url.into()))?;
    let trusted = parsed.scheme() == "https"
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && parsed.port().is_none()
        && parsed
            .host_str()
            .is_some_and(|host| OFFICIAL_HOSTS.contains(&host));
    if trusted {
        Ok(parsed)
    } else {
        Err(Error::UntrustedUrl(url.into()))
    }
}

pub trait Fetch: Send + Sync {
    fn fetch(&self, url: &str, sink: &mut dyn Write) -> Result<()>;
}

pub struct HttpFetch {
    client: OnceLock<std::result::Result<reqwest::blocking::Client, String>>,
}

impl Default for HttpFetch {
    fn default() -> Self {
        Self::new()
    }
}

impl HttpFetch {
    pub fn new() -> Self {
        Self {
            client: OnceLock::new(),
        }
    }

    fn client(&self) -> Result<&reqwest::blocking::Client> {
        self.client
            .get_or_init(|| {
                let policy = reqwest::redirect::Policy::custom(|attempt| {
                    if attempt.previous().len() >= MAX_REDIRECTS {
                        attempt.error("too many redirects")
                    } else if official(attempt.url().as_str()).is_ok() {
                        attempt.follow()
                    } else {
                        attempt.error("redirect to an untrusted address")
                    }
                });
                reqwest::blocking::Client::builder()
                    .user_agent("mako-client")
                    .connect_timeout(CONNECT_TIMEOUT)
                    .timeout(REQUEST_TIMEOUT)
                    .redirect(policy)
                    .https_only(true)
                    .build()
                    .map_err(|error| error.to_string())
            })
            .as_ref()
            .map_err(|message| Error::Network(message.clone()))
    }
}

impl Fetch for HttpFetch {
    fn fetch(&self, url: &str, sink: &mut dyn Write) -> Result<()> {
        let url = official(url)?;
        let mut response = self
            .client()?
            .get(url)
            .send()
            .map_err(|error| Error::Network(error.without_url().to_string()))?;
        if !response.status().is_success() {
            return Err(Error::Network(format!(
                "server answered {}",
                response.status()
            )));
        }
        let mut buffer = vec![0u8; CHUNK];
        loop {
            let read = response
                .read(&mut buffer)
                .map_err(|error| Error::Network(error.to_string()))?;
            if read == 0 {
                return Ok(());
            }
            sink.write_all(&buffer[..read])?;
        }
    }
}

pub struct Hashing<'a, W: Write> {
    inner: W,
    hasher: Sha1,
    written: u64,
    limit: u64,
    cancel: &'a AtomicBool,
}

impl<'a, W: Write> Hashing<'a, W> {
    pub fn new(inner: W, limit: u64, cancel: &'a AtomicBool) -> Self {
        Self {
            inner,
            hasher: Sha1::new(),
            written: 0,
            limit,
            cancel,
        }
    }

    pub fn finish(mut self) -> std::io::Result<(u64, String, W)> {
        self.inner.flush()?;
        Ok((self.written, hex(&self.hasher.finalize()), self.inner))
    }
}

impl<W: Write> Write for Hashing<'_, W> {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(std::io::Error::other("cancelled"));
        }
        if self.written + data.len() as u64 > self.limit {
            return Err(std::io::Error::other(
                "the download is larger than announced",
            ));
        }
        self.hasher.update(data);
        self.written += data.len() as u64;
        self.inner.write_all(data)?;
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn hash_reader(mut reader: impl Read) -> std::io::Result<(u64, String)> {
    let mut hasher = Sha1::new();
    let mut buffer = vec![0u8; CHUNK];
    let mut total = 0u64;
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            return Ok((total, hex(&hasher.finalize())));
        }
        hasher.update(&buffer[..read]);
        total += read as u64;
    }
}

pub fn sha1_hex(data: &[u8]) -> String {
    hex(&Sha1::digest(data))
}

pub fn get(fetch: &dyn Fetch, url: &str, max: u64, cancel: &AtomicBool) -> Result<Vec<u8>> {
    let mut sink = Hashing::new(Vec::new(), max, cancel);
    fetch
        .fetch(url, &mut sink)
        .map_err(|error| cancelled(cancel, error))?;
    let (_, _, bytes) = sink.finish()?;
    Ok(bytes)
}

pub fn cancelled(cancel: &AtomicBool, error: Error) -> Error {
    match error {
        Error::Io(_) if cancel.load(Ordering::Relaxed) => Error::Cancelled,
        other => other,
    }
}
