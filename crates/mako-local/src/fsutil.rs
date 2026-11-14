use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};

pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut name = path
        .file_name()
        .map(|name| name.to_os_string())
        .unwrap_or_default();
    name.push(".tmp");
    let tmp = path.with_file_name(name);
    let mut file = std::fs::File::create(&tmp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&tmp, path)
}

pub fn safe_relative(text: &str) -> Option<PathBuf> {
    if text.is_empty() || text.contains(['\\', ':', '\0']) {
        return None;
    }
    let path = Path::new(text);
    let clean = path
        .components()
        .all(|component| matches!(component, Component::Normal(_)));
    clean.then(|| path.to_path_buf())
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}
