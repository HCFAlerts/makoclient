use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use mako_assets::ResourcePack;
use reqwest::Url;
use sha1::{Digest, Sha1};

const MAX_DOWNLOAD: u64 = 50 * 1024 * 1024;
pub const MAX_PENDING: usize = 16;

fn http_url(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
        && url.host().is_some()
        && url.username().is_empty()
        && url.password().is_none()
}

fn checked_hash(hash: &str) -> Option<String> {
    (hash.len() == 40 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| hash.to_ascii_lowercase())
}

fn valid_hash(bytes: &[u8], hash: &str) -> bool {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    Sha1::digest(bytes)
        .iter()
        .flat_map(|&byte| [HEX[usize::from(byte >> 4)], HEX[usize::from(byte & 15)]])
        .eq(hash.bytes())
}

pub fn download(
    address: &str,
    hash: &str,
    cache: Option<&Path>,
    cancelled: &AtomicBool,
) -> Result<ResourcePack> {
    let url = Url::parse(address)
        .ok()
        .filter(http_url)
        .context("invalid resource pack URL")?;
    let hash = checked_hash(hash);
    let cached = cache.zip(hash.as_ref()).map(|(dir, name)| dir.join(name));
    if let Some(path) = &cached
        && let Ok(file) = std::fs::File::open(path)
    {
        let mut bytes = Vec::new();
        if file.take(MAX_DOWNLOAD + 1).read_to_end(&mut bytes).is_ok()
            && bytes.len() as u64 <= MAX_DOWNLOAD
            && hash.as_ref().is_some_and(|hash| valid_hash(&bytes, hash))
        {
            return ResourcePack::from_zip("Server Resource Pack".into(), bytes)
                .context("cannot open cached resource pack");
        }
    }
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(60))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 5 || !http_url(attempt.url()) {
                attempt.error("resource pack redirect rejected")
            } else {
                attempt.follow()
            }
        }))
        .build()
        .map_err(|_| anyhow::anyhow!("cannot start resource pack download"))?;
    let mut response = client
        .get(url)
        .send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(|_| anyhow::anyhow!("resource pack HTTP request failed"))?;
    ensure!(
        response
            .content_length()
            .is_none_or(|len| len <= MAX_DOWNLOAD),
        "resource pack exceeds the 50 MiB download limit"
    );
    let mut bytes = Vec::new();
    let mut buffer = [0; 32 * 1024];
    loop {
        ensure!(
            !cancelled.load(Ordering::Relaxed),
            "resource pack download cancelled"
        );
        let count = response
            .read(&mut buffer)
            .map_err(|_| anyhow::anyhow!("resource pack download was interrupted"))?;
        if count == 0 {
            break;
        }
        ensure!(
            (bytes.len() + count) as u64 <= MAX_DOWNLOAD,
            "resource pack exceeds the 50 MiB download limit"
        );
        bytes.extend_from_slice(&buffer[..count]);
    }
    ensure!(
        hash.as_ref().is_none_or(|hash| valid_hash(&bytes, hash)),
        "resource pack SHA-1 does not match"
    );
    let pack = ResourcePack::from_zip("Server Resource Pack".into(), bytes.clone())
        .context("cannot open downloaded resource pack")?;
    if let Some(path) = cached
        && let Some(parent) = path.parent()
        && let Err(error) = (|| -> std::io::Result<()> {
            use std::io::Write;
            std::fs::create_dir_all(parent)?;
            let mut file = tempfile::NamedTempFile::new_in(parent)?;
            file.write_all(&bytes)?;
            file.persist(&path)?;
            Ok(())
        })()
    {
        log::warn!("cannot cache resource pack: {error}");
    }
    Ok(pack)
}

pub fn open_folder(path: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(path)?;
    let executable = if cfg!(windows) {
        "explorer.exe"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let mut child = Command::new(executable)
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_http_and_https_without_credentials_are_allowed() {
        for (address, allowed) in [
            ("https://example.com/r.zip?signature=opaque", true),
            ("http://127.0.0.1:8080/r.zip", true),
            ("https://name:password@example.com/r.zip", false),
            ("file:///r.zip", false),
            ("level://world/resources.zip", false),
        ] {
            assert_eq!(
                Url::parse(address).ok().is_some_and(|url| http_url(&url)),
                allowed
            );
        }
    }

    #[test]
    #[allow(clippy::unwrap_used)]
    fn downloads_and_caches_a_pack_only_after_the_hash_matches() {
        use std::io::{BufRead, BufReader, Write};
        use std::net::TcpListener;

        let bytes = include_bytes!("../tests/fixtures/resource-pack.zip");
        let digest = Sha1::digest(bytes);
        let hash: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = format!("http://{}/pack.zip", listener.local_addr().unwrap());
        let worker = std::thread::spawn(move || {
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(&mut stream);
                loop {
                    let mut line = String::new();
                    let count = reader.read_line(&mut line).unwrap();
                    if count == 0 || line == "\r\n" {
                        break;
                    }
                }
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    bytes.len()
                )
                .unwrap();
                stream.write_all(bytes).unwrap();
            }
        });
        let cache = tempfile::tempdir().unwrap();
        let cancelled = AtomicBool::new(false);
        let wrong = "0".repeat(40);
        assert!(download(&address, &wrong, Some(cache.path()), &cancelled).is_err());
        assert!(!cache.path().join(&wrong).exists());
        let pack = download(&address, &hash, Some(cache.path()), &cancelled).unwrap();
        assert_eq!(pack.description, "Resource pack download test");
        worker.join().unwrap();
        assert!(download(&address, &hash, Some(cache.path()), &cancelled).is_ok());
    }

    #[test]
    fn cache_keys_require_a_full_hex_digest() {
        let sha = "da39a3ee5e6b4b0d3255bfef95601890afd80709";
        assert_eq!(checked_hash(&sha.to_uppercase()).as_deref(), Some(sha));
        assert!(valid_hash(&[], sha));
        assert!(!valid_hash(b"other", sha));
        assert_eq!(checked_hash("../anything"), None);
        assert_eq!(checked_hash(""), None);
    }
}
