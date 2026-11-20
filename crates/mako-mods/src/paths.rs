use std::ffi::OsString;
use std::path::PathBuf;

const MAX_NAME_CHARS: usize = 16;

pub fn config_dir() -> Option<PathBuf> {
    config_dir_from(|key| std::env::var_os(key))
}

pub fn config_dir_from(get: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    if let Some(dir) = get("MAKO_CONFIG_DIR").filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    if cfg!(windows) {
        return get("APPDATA").map(|p| PathBuf::from(p).join("mako-client"));
    }
    let home = get("HOME").map(PathBuf::from);
    if cfg!(target_os = "macos") {
        return home.map(|h| h.join("Library/Application Support/mako-client"));
    }
    get("XDG_CONFIG_HOME")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .or_else(|| home.map(|h| h.join(".config")))
        .map(|d| d.join("mako-client"))
}

pub fn player_file(uuid: Option<&str>, name: &str) -> String {
    let hex: String = uuid
        .unwrap_or_default()
        .chars()
        .filter(char::is_ascii_hexdigit)
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if hex.len() == 32 {
        return format!("{hex}.json");
    }
    let clean: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .take(MAX_NAME_CHARS)
        .collect();
    if clean.is_empty() {
        "offline-player.json".to_string()
    } else {
        format!("offline-{clean}.json")
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn player_files_are_safe_names() {
        assert_eq!(
            player_file(Some("069A79F4-44E9-4726-A5BE-FCA90E38AAF5"), "Notch"),
            "069a79f444e94726a5befca90e38aaf5.json"
        );
        assert_eq!(player_file(None, "MakoDev"), "offline-MakoDev.json");
        assert_eq!(
            player_file(Some("short"), "../../evil"),
            "offline-evil.json"
        );
        assert_eq!(player_file(None, "..."), "offline-player.json");
        assert_eq!(
            player_file(None, &"a".repeat(40)),
            format!("offline-{}.json", "a".repeat(16))
        );
    }

    #[test]
    fn the_override_wins_and_empty_values_are_ignored() {
        let dir = config_dir_from(|key| match key {
            "MAKO_CONFIG_DIR" => Some("/custom".into()),
            "APPDATA" => Some("/appdata".into()),
            "HOME" => Some("/home/x".into()),
            _ => None,
        });
        assert_eq!(dir.as_deref(), Some(Path::new("/custom")));
        let fallback = config_dir_from(|key| match key {
            "MAKO_CONFIG_DIR" | "XDG_CONFIG_HOME" => Some("".into()),
            "APPDATA" => Some("/appdata".into()),
            "HOME" => Some("/home/x".into()),
            _ => None,
        });
        let expected = if cfg!(windows) {
            PathBuf::from("/appdata").join("mako-client")
        } else if cfg!(target_os = "macos") {
            PathBuf::from("/home/x").join("Library/Application Support/mako-client")
        } else {
            PathBuf::from("/home/x").join(".config").join("mako-client")
        };
        assert_eq!(fallback, Some(expected));
    }

    #[test]
    fn xdg_config_home_is_used_on_linux() {
        let dir = config_dir_from(|key| match key {
            "XDG_CONFIG_HOME" => Some("/xdg".into()),
            "HOME" => Some("/home/x".into()),
            "APPDATA" => Some("/appdata".into()),
            _ => None,
        });
        if cfg!(windows) {
            assert_eq!(dir, Some(PathBuf::from("/appdata").join("mako-client")));
        } else if !cfg!(target_os = "macos") {
            assert_eq!(dir, Some(PathBuf::from("/xdg").join("mako-client")));
        }
        assert_eq!(config_dir_from(|_| None), None);
    }
}
