use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Result, ensure};
use mako_peakstone::store::write_atomic;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::cosmetics::{CapeArt, HdArt};

const CATALOG_URL: &str = "https://updates.makoclient.com/cosmetics/catalog.json";
const FILES_URL: &str = "https://updates.makoclient.com/cosmetics/files/";
const USER_AGENT: &str = concat!("MakoClient/", env!("CARGO_PKG_VERSION"));
const CATALOG_FILE: &str = "catalog.json";
const FILES_DIR: &str = "files";
const CATALOG_VERSION: u32 = 1;
const MAX_CATALOG_BYTES: u64 = 256 * 1024;
const MAX_TEXTURE_BYTES: u64 = 64 * 1024;
const MAX_HD_BYTES: u64 = 8 * 1024 * 1024;
const MAX_REMOTE_CAPES: usize = 256;
const MAX_HD_FRAMES: u32 = 256;
const MAX_FRAME_MS: u64 = 10_000;
const MAX_LABEL: usize = 40;
const MAX_HINT: usize = 120;
const MAX_ABOUT: usize = 600;
const DEFAULT_ORDER: i64 = 1000;

type Capes = Vec<(String, CapeArt)>;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct Catalog {
    version: u32,
    capes: Vec<Cape>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct Cape {
    item: String,
    label: String,
    #[serde(default)]
    hint: String,
    #[serde(default)]
    locked: String,
    #[serde(default)]
    about: String,
    #[serde(default = "default_order")]
    order: i64,
    texture: File,
    #[serde(default)]
    hd: Option<Hd>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct File {
    sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct Hd {
    sha256: String,
    frame_ms: u64,
}

fn default_order() -> i64 {
    DEFAULT_ORDER
}

pub fn start() {
    let dir = crate::menu::config_dir().map(|dir| dir.join("cosmetics"));
    let spawned = std::thread::Builder::new()
        .name("mako-capes".into())
        .spawn(move || run(dir));
    if let Err(error) = spawned {
        log::warn!("cannot start the cape catalog thread: {error}");
    }
}

fn run(dir: Option<PathBuf>) {
    let dir = dir.as_deref();
    if let Some(capes) = dir.and_then(load_cached) {
        crate::cosmetics::apply_catalog(capes);
    }
    match fetch(dir) {
        Ok(capes) => crate::cosmetics::apply_catalog(capes),
        Err(error) => log::info!("cannot update the cape catalog: {error:#}"),
    }
}

fn load_cached(dir: &Path) -> Option<Capes> {
    let raw = read_limited(&dir.join(CATALOG_FILE), MAX_CATALOG_BYTES)?;
    match parse(&raw) {
        Ok(catalog) => Some(load(&catalog, |sha, limit| {
            cached_file(dir, sha, limit).ok_or_else(|| anyhow::anyhow!("{sha}.png is not cached"))
        })),
        Err(error) => {
            log::info!("ignoring the cached cape catalog: {error:#}");
            None
        }
    }
}

fn fetch(dir: Option<&Path>) -> Result<Capes> {
    let client = reqwest::blocking::Client::builder()
        .https_only(true)
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(60))
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    let raw = download(&client, CATALOG_URL, MAX_CATALOG_BYTES)?;
    let catalog = parse(&raw)?;
    let capes = load(&catalog, |sha, limit| file(&client, dir, sha, limit));
    if let Some(dir) = dir {
        if let Err(error) = write_atomic(&dir.join(CATALOG_FILE), &raw) {
            log::info!("cannot cache the cape catalog: {error}");
        }
        prune(dir, &catalog);
    }
    Ok(capes)
}

fn parse(raw: &[u8]) -> Result<Catalog> {
    let mut catalog: Catalog = serde_json::from_slice(raw)?;
    ensure!(
        catalog.version == CATALOG_VERSION,
        "unknown cape catalog version {}",
        catalog.version
    );
    let mut seen = HashSet::new();
    catalog
        .capes
        .retain(|cape| valid(cape) && seen.insert(cape.item.clone()));
    catalog.capes.truncate(MAX_REMOTE_CAPES);
    Ok(catalog)
}

fn valid(cape: &Cape) -> bool {
    crate::cosmetics::valid_item(&cape.item)
        && !cape.label.trim().is_empty()
        && text(&cape.label, MAX_LABEL)
        && text(&cape.hint, MAX_HINT)
        && text(&cape.locked, MAX_HINT)
        && text(&cape.about, MAX_ABOUT)
        && valid_sha(&cape.texture.sha256)
        && cape
            .hd
            .as_ref()
            .is_none_or(|hd| valid_sha(&hd.sha256) && (1..=MAX_FRAME_MS).contains(&hd.frame_ms))
}

fn text(text: &str, max: usize) -> bool {
    text.chars().count() <= max && !text.chars().any(char::is_control)
}

fn valid_sha(sha: &str) -> bool {
    sha.len() == 64 && sha.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn load(catalog: &Catalog, mut get: impl FnMut(&str, u64) -> Result<Vec<u8>>) -> Capes {
    catalog
        .capes
        .iter()
        .filter_map(|cape| art(cape, &mut get))
        .collect()
}

fn art(
    cape: &Cape,
    get: &mut impl FnMut(&str, u64) -> Result<Vec<u8>>,
) -> Option<(String, CapeArt)> {
    let texture = cape.texture.sha256.as_str();
    let png = get(texture, MAX_TEXTURE_BYTES).and_then(|bytes| {
        mako_assets::player_cape(&bytes)?;
        Ok(bytes)
    });
    let png = match png {
        Ok(png) => png,
        Err(error) => {
            log::info!("skipping the cape {}: {error:#}", cape.item);
            return None;
        }
    };
    let hd = cape.hd.as_ref().and_then(|hd| {
        let frames = get(&hd.sha256, MAX_HD_BYTES).and_then(|bytes| {
            check_frames(&bytes)?;
            Ok(bytes)
        });
        match frames {
            Ok(frames) => Some(HdArt {
                frames: frames.into(),
                frame: Duration::from_millis(hd.frame_ms),
            }),
            Err(error) => {
                log::info!("the cape {} has no HD art: {error:#}", cape.item);
                None
            }
        }
    });
    let art = CapeArt {
        label: cape.label.trim().into(),
        hint: cape.hint.as_str().into(),
        locked: cape.locked.as_str().into(),
        about: cape.about.as_str().into(),
        order: cape.order,
        key: format!("mako-cape-{texture}").into(),
        png: png.into(),
        hd,
    };
    Some((cape.item.clone(), art))
}

fn check_frames(bytes: &[u8]) -> Result<()> {
    let image = mako_assets::decode_png(bytes)?;
    let (front_w, front_h) = mako_render::HD_CAPE_FRONT;
    ensure!(
        image.width % front_w == 0 && image.height % front_h == 0,
        "HD frames are {}x{}, not whole {front_w}x{front_h} faces",
        image.width,
        image.height
    );
    let frames = (image.width / front_w) * (image.height / front_h);
    ensure!(
        (1..=MAX_HD_FRAMES).contains(&frames),
        "HD art has {frames} frames"
    );
    Ok(())
}

fn download(client: &reqwest::blocking::Client, url: &str, limit: u64) -> Result<Vec<u8>> {
    let response = client.get(url).send()?.error_for_status()?;
    ensure!(
        response.content_length().is_none_or(|len| len <= limit),
        "{url} is too large"
    );
    let mut bytes = Vec::new();
    response.take(limit + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= limit, "{url} is too large");
    Ok(bytes)
}

fn file(
    client: &reqwest::blocking::Client,
    dir: Option<&Path>,
    sha: &str,
    limit: u64,
) -> Result<Vec<u8>> {
    if let Some(bytes) = dir.and_then(|dir| cached_file(dir, sha, limit)) {
        return Ok(bytes);
    }
    let bytes = download(client, &format!("{FILES_URL}{sha}.png"), limit)?;
    ensure!(
        sha256_hex(&bytes) == sha,
        "{sha}.png does not match its SHA-256"
    );
    if let Some(dir) = dir
        && let Err(error) = write_atomic(&file_path(dir, sha), &bytes)
    {
        log::info!("cannot cache {sha}.png: {error}");
    }
    Ok(bytes)
}

fn file_path(dir: &Path, sha: &str) -> PathBuf {
    dir.join(FILES_DIR).join(format!("{sha}.png"))
}

fn cached_file(dir: &Path, sha: &str, limit: u64) -> Option<Vec<u8>> {
    let bytes = read_limited(&file_path(dir, sha), limit)?;
    (sha256_hex(&bytes) == sha).then_some(bytes)
}

fn read_limited(path: &Path, limit: u64) -> Option<Vec<u8>> {
    let file = std::fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= limit).then_some(bytes)
}

fn prune(dir: &Path, catalog: &Catalog) {
    let keep: HashSet<&str> = catalog
        .capes
        .iter()
        .flat_map(|cape| {
            std::iter::once(cape.texture.sha256.as_str())
                .chain(cape.hd.as_ref().map(|hd| hd.sha256.as_str()))
        })
        .collect();
    let Ok(files) = std::fs::read_dir(dir.join(FILES_DIR)) else {
        return;
    };
    for file in files.flatten() {
        let name = file.file_name();
        let Some(sha) = name.to_str().and_then(|name| name.strip_suffix(".png")) else {
            continue;
        };
        if valid_sha(sha)
            && !keep.contains(sha)
            && let Err(error) = std::fs::remove_file(file.path())
        {
            log::info!("cannot remove the old cape file {sha}.png: {error}");
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const TEXTURE: &[u8] = include_bytes!("../assets/capes/mako-beta.png");
    const FRAMES: &[u8] = include_bytes!("../assets/capes/mako-beta-hd.png");

    fn catalog(capes: &str) -> String {
        format!(r#"{{"version":1,"capes":[{capes}]}}"#)
    }

    fn cape(item: &str, texture: &str, hd: Option<&str>) -> String {
        let hd = hd.map_or(String::new(), |sha| {
            format!(r#","hd":{{"sha256":"{sha}","frame_ms":125}}"#)
        });
        format!(
            r#"{{"item":"{item}","label":"Test","hint":"h","locked":"l","about":"a","order":5,"texture":{{"sha256":"{texture}"}}{hd}}}"#
        )
    }

    fn files() -> impl FnMut(&str, u64) -> Result<Vec<u8>> {
        let texture = sha256_hex(TEXTURE);
        let frames = sha256_hex(FRAMES);
        move |sha: &str, limit: u64| {
            let bytes = if sha == texture {
                TEXTURE
            } else if sha == frames {
                FRAMES
            } else {
                anyhow::bail!("missing {sha}")
            };
            ensure!(bytes.len() as u64 <= limit, "too large");
            Ok(bytes.to_vec())
        }
    }

    #[test]
    fn a_valid_catalog_loads_its_capes_with_hd_art() {
        let texture = sha256_hex(TEXTURE);
        let frames = sha256_hex(FRAMES);
        let raw = catalog(&cape("test_cape", &texture, Some(&frames)));
        let capes = load(&parse(raw.as_bytes()).unwrap(), files());
        assert_eq!(capes.len(), 1);
        let (item, art) = &capes[0];
        assert_eq!(item, "test_cape");
        assert_eq!(&*art.label, "Test");
        assert_eq!(art.order, 5);
        assert_eq!(&*art.png, TEXTURE);
        assert_eq!(&*art.key, format!("mako-cape-{texture}"));
        let hd = art.hd.as_ref().unwrap();
        assert_eq!(&*hd.frames, FRAMES);
        assert_eq!(hd.frame, Duration::from_millis(125));
    }

    #[test]
    fn bad_entries_are_dropped_and_the_rest_kept() {
        let texture = sha256_hex(TEXTURE);
        let frames = sha256_hex(FRAMES);
        let entries = [
            cape("good", &texture, None),
            cape("good", &texture, None),
            cape("Bad Item", &texture, None),
            cape("beta", &texture, None),
            cape("short_sha", "abc", None),
            cape("upper_sha", &texture.to_uppercase(), None),
            cape("bad_hd", &texture, Some("zz")),
            cape("missing", &"0".repeat(64), None),
            cape("hd_is_not_a_texture", &frames, None),
            cape("texture_is_not_hd", &texture, Some(&texture)),
        ];
        let parsed = parse(catalog(&entries.join(",")).as_bytes()).unwrap();
        let items: Vec<&str> = parsed.capes.iter().map(|c| c.item.as_str()).collect();
        assert_eq!(
            items,
            [
                "good",
                "missing",
                "hd_is_not_a_texture",
                "texture_is_not_hd"
            ]
        );
        let capes = load(&parsed, files());
        let loaded: Vec<(&str, bool)> = capes
            .iter()
            .map(|(item, art)| (item.as_str(), art.hd.is_some()))
            .collect();
        assert_eq!(loaded, [("good", false), ("texture_is_not_hd", false)]);
    }

    #[test]
    fn text_and_versions_are_checked() {
        assert!(parse(br#"{"version":2,"capes":[]}"#).is_err());
        assert!(parse(b"not json").is_err());
        assert!(parse(br#"{"version":1,"capes":[],"later":true}"#).is_ok());
        let texture = sha256_hex(TEXTURE);
        let long =
            cape("long", &texture, None).replace("\"Test\"", &format!("\"{}\"", "x".repeat(41)));
        let control = cape("control", &texture, None).replace("\"h\"", "\"a\\u0007b\"");
        let blank = cape("blank", &texture, None).replace("\"Test\"", "\"  \"");
        let raw = catalog(&[long, control, blank].join(","));
        assert!(parse(raw.as_bytes()).unwrap().capes.is_empty());
        let mut many = Vec::new();
        for n in 0..MAX_REMOTE_CAPES + 5 {
            many.push(cape(&format!("cape_{n}"), &texture, None));
        }
        let raw = catalog(&many.join(","));
        assert_eq!(parse(raw.as_bytes()).unwrap().capes.len(), MAX_REMOTE_CAPES);
    }

    #[test]
    fn files_are_cached_by_hash_and_old_ones_pruned() {
        let dir = tempfile::tempdir().unwrap();
        let texture = sha256_hex(TEXTURE);
        let old = "1".repeat(64);
        write_atomic(&file_path(dir.path(), &texture), TEXTURE).unwrap();
        write_atomic(&file_path(dir.path(), &old), b"old").unwrap();
        write_atomic(&dir.path().join(FILES_DIR).join("keep.txt"), b"x").unwrap();
        assert_eq!(
            cached_file(dir.path(), &texture, MAX_TEXTURE_BYTES).as_deref(),
            Some(TEXTURE)
        );
        assert!(cached_file(dir.path(), &old, MAX_TEXTURE_BYTES).is_none());
        assert!(cached_file(dir.path(), &texture, 10).is_none());

        let raw = catalog(&cape("cached", &texture, None));
        write_atomic(&dir.path().join(CATALOG_FILE), raw.as_bytes()).unwrap();
        let capes = load_cached(dir.path()).unwrap();
        assert_eq!(capes.len(), 1);

        prune(dir.path(), &parse(raw.as_bytes()).unwrap());
        assert!(file_path(dir.path(), &texture).exists());
        assert!(!file_path(dir.path(), &old).exists());
        assert!(dir.path().join(FILES_DIR).join("keep.txt").exists());
    }

    #[test]
    fn the_catalog_address_is_https() {
        assert!(CATALOG_URL.starts_with("https://"));
        assert!(FILES_URL.starts_with("https://") && FILES_URL.ends_with('/'));
    }
}
