use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::path::Path;

use base64::Engine as _;
use serde_json::{Map, Value};

use crate::catalog::BUILTIN;
use crate::config::{
    MAX_PEAKSTONE_PLACEMENTS, PEAKSTONE_PREFIX, number, parse_color, placement_to,
    valid_peakstone_id, write_atomically,
};
use crate::{CROSSHAIR_GRID, CrosshairPixels, MenuTheme, ModConfig, Placement, Wallpaper};

pub const THEME_VERSION: u32 = 1;
pub const THEME_CODE_PREFIX: &str = "MAKO1.";
pub const THEME_FILE_EXTENSION: &str = "makotheme";
pub const MAX_CODE_CHARS: usize = 64 * 1024;
pub const MAX_THEME_BYTES: u64 = 64 * 1024;
pub const MAX_FILE_BYTES: u64 = 8 * 1024 * 1024;
const MAX_FILE_ENTRIES: usize = 64;
const MAX_ENTRY_BYTES: u64 = 8 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 32 * 1024 * 1024;
const MAX_NAME_CHARS: usize = 32;
const MAX_HUD_KEYS: usize = 512;
const THEME_JSON: &str = "theme.json";

#[derive(Debug, thiserror::Error)]
pub enum ThemeError {
    #[error("this is not a Mako theme code")]
    NotACode,
    #[error("the theme code is longer than {MAX_CODE_CHARS} characters")]
    CodeTooLong,
    #[error("the theme code is damaged")]
    BadCode,
    #[error("the theme is larger than {MAX_THEME_BYTES} bytes")]
    TooLarge,
    #[error("the theme file is larger than the allowed size")]
    FileTooLarge,
    #[error("the theme is not valid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("the theme is not a JSON object")]
    NotObject,
    #[error("the theme has no version number")]
    NoVersion,
    #[error(
        "this theme needs a newer Mako Client (theme version {found}, this client reads up to {THEME_VERSION})"
    )]
    Newer { found: u64 },
    #[error("the theme name is missing or not valid")]
    BadName,
    #[error("the theme value \"{0}\" is not valid")]
    Invalid(&'static str),
    #[error("the theme file is not a valid zip: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("the theme file has too many entries")]
    TooManyEntries,
    #[error("the theme file holds a part that is too large")]
    EntryTooLarge,
    #[error("the theme file has no {THEME_JSON}")]
    MissingJson,
    #[error("cannot read or write the theme: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub name: String,
    pub menu_theme: Option<MenuTheme>,
    pub wallpaper: Option<Wallpaper>,
    pub accent: Option<u32>,
    pub panel_opacity: Option<f32>,
    pub crosshair: Option<Option<CrosshairPixels>>,
    pub hud: Option<BTreeMap<String, Placement>>,
}

fn clean_name(text: &str) -> Option<String> {
    let name = text.trim();
    let valid = !name.is_empty()
        && name.chars().count() <= MAX_NAME_CHARS
        && !name.chars().any(char::is_control);
    valid.then(|| name.to_string())
}

fn section<'a>(root: &'a Map<String, Value>, key: &str) -> Option<&'a Value> {
    root.get(key).filter(|value| !value.is_null())
}

fn strict_placement(entry: &Value) -> Result<Placement, ThemeError> {
    let entry = entry.as_object().ok_or(ThemeError::Invalid("hud"))?;
    let x = number(entry, "x").ok_or(ThemeError::Invalid("hud"))?;
    let y = number(entry, "y").ok_or(ThemeError::Invalid("hud"))?;
    let scale = match entry.get("scale") {
        None => 1.0,
        Some(_) => number(entry, "scale").ok_or(ThemeError::Invalid("hud"))?,
    };
    let in_range = (0.0..=1.0).contains(&x)
        && (0.0..=1.0).contains(&y)
        && (Placement::MIN_SCALE..=Placement::MAX_SCALE).contains(&scale);
    if in_range {
        Ok(Placement { x, y, scale })
    } else {
        Err(ThemeError::Invalid("hud"))
    }
}

fn hud_key_known(id: &str) -> bool {
    match id.strip_prefix(PEAKSTONE_PREFIX) {
        Some(mod_id) => valid_peakstone_id(mod_id),
        None => BUILTIN.iter().any(|m| m.id == id && m.movable_hud()),
    }
}

impl Theme {
    pub const DEFAULT_NAME: &'static str = "My theme";

    pub fn from_config(config: &ModConfig, name: &str) -> Self {
        let placed = BUILTIN
            .iter()
            .filter(|info| info.movable_hud())
            .filter_map(|info| {
                config
                    .saved_placement(info.id)
                    .map(|placement| (info.id.to_string(), placement))
            });
        let peakstone = config
            .peakstone_placements()
            .map(|(id, placement)| (format!("{PEAKSTONE_PREFIX}{id}"), placement));
        Self {
            name: clean_name(name).unwrap_or_else(|| Self::DEFAULT_NAME.to_string()),
            menu_theme: Some(config.menu_theme),
            wallpaper: Some(config.wallpaper),
            accent: Some(config.accent & 0xff_ffff),
            panel_opacity: Some(config.panel_opacity),
            crosshair: Some(config.crosshair_pixels()),
            hud: Some(placed.chain(peakstone).collect()),
        }
    }

    pub fn apply(&self, config: &mut ModConfig) {
        if let Some(theme) = self.menu_theme {
            config.menu_theme = theme;
        }
        if let Some(wallpaper) = self.wallpaper {
            config.wallpaper = wallpaper;
        }
        if let Some(accent) = self.accent {
            config.accent = accent & 0xff_ffff;
        }
        if let Some(opacity) = self.panel_opacity {
            config.panel_opacity = opacity.clamp(0.0, 1.0);
        }
        if let Some(pixels) = self.crosshair {
            config.set_crosshair_pixels(pixels);
        }
        if let Some(hud) = &self.hud {
            for info in BUILTIN.iter().filter(|info| info.movable_hud()) {
                config.set_placement(info.id, hud.get(info.id).copied());
            }
            config.clear_peakstone_placements();
            for (id, placement) in hud {
                if id.starts_with(PEAKSTONE_PREFIX) {
                    config.set_placement(id, Some(*placement));
                }
            }
        }
    }

    pub fn to_json(&self) -> String {
        let mut root = Map::new();
        root.insert("theme_version".into(), Value::from(THEME_VERSION));
        root.insert("name".into(), Value::from(self.name.as_str()));
        if let Some(theme) = self.menu_theme {
            root.insert("menu_theme".into(), Value::from(theme.name()));
        }
        if let Some(wallpaper) = self.wallpaper {
            root.insert("wallpaper".into(), Value::from(wallpaper.key()));
        }
        if let Some(accent) = self.accent {
            root.insert(
                "accent".into(),
                Value::from(format!("#{:06x}", accent & 0xff_ffff)),
            );
        }
        if let Some(number) = self
            .panel_opacity
            .and_then(|opacity| serde_json::Number::from_f64(f64::from(opacity)))
        {
            root.insert("panel_opacity".into(), Value::Number(number));
        }
        match self.crosshair {
            Some(Some(pixels)) => {
                root.insert("crosshair".into(), Value::from(pixels.rows().as_slice()));
            }
            Some(None) => {
                root.insert("crosshair".into(), Value::from("shape"));
            }
            None => {}
        }
        if let Some(hud) = &self.hud {
            let placed: Map<String, Value> = hud
                .iter()
                .map(|(id, placement)| (id.clone(), placement_to(*placement)))
                .collect();
            root.insert("hud".into(), Value::Object(placed));
        }
        serde_json::to_string_pretty(&Value::Object(root)).unwrap_or_default()
    }

    pub fn from_json(text: &str) -> Result<Self, ThemeError> {
        if text.len() as u64 > MAX_THEME_BYTES {
            return Err(ThemeError::TooLarge);
        }
        let root: Value = serde_json::from_str(text)?;
        let root = root.as_object().ok_or(ThemeError::NotObject)?;
        let version = root
            .get("theme_version")
            .and_then(Value::as_u64)
            .ok_or(ThemeError::NoVersion)?;
        if version > u64::from(THEME_VERSION) {
            return Err(ThemeError::Newer { found: version });
        }
        if version == 0 {
            return Err(ThemeError::Invalid("theme_version"));
        }
        let name = root
            .get("name")
            .and_then(Value::as_str)
            .and_then(clean_name)
            .ok_or(ThemeError::BadName)?;
        let menu_theme = section(root, "menu_theme")
            .map(|value| {
                let text = value.as_str();
                MenuTheme::ALL
                    .into_iter()
                    .find(|preset| Some(preset.name()) == text)
                    .ok_or(ThemeError::Invalid("menu_theme"))
            })
            .transpose()?;
        let wallpaper = section(root, "wallpaper")
            .map(|value| {
                value
                    .as_str()
                    .and_then(Wallpaper::from_key)
                    .ok_or(ThemeError::Invalid("wallpaper"))
            })
            .transpose()?;
        let accent = section(root, "accent")
            .map(|value| {
                value
                    .as_str()
                    .filter(|text| text.len() == 7)
                    .and_then(parse_color)
                    .map(|rgba| rgba >> 8)
                    .ok_or(ThemeError::Invalid("accent"))
            })
            .transpose()?;
        let panel_opacity = section(root, "panel_opacity")
            .map(|value| {
                value
                    .as_f64()
                    .map(|opacity| opacity as f32)
                    .filter(|opacity| (0.0..=1.0).contains(opacity))
                    .ok_or(ThemeError::Invalid("panel_opacity"))
            })
            .transpose()?;
        let crosshair = section(root, "crosshair")
            .map(|value| {
                if value.as_str() == Some("shape") {
                    return Ok(None);
                }
                serde_json::from_value::<[u16; CROSSHAIR_GRID]>(value.clone())
                    .ok()
                    .and_then(CrosshairPixels::from_rows)
                    .map(Some)
                    .ok_or(ThemeError::Invalid("crosshair"))
            })
            .transpose()?;
        let hud = section(root, "hud")
            .map(|value| {
                let entries = value.as_object().ok_or(ThemeError::Invalid("hud"))?;
                if entries.len() > MAX_HUD_KEYS {
                    return Err(ThemeError::Invalid("hud"));
                }
                let mut placed = BTreeMap::new();
                for (id, entry) in entries.iter().filter(|(id, _)| hud_key_known(id)) {
                    placed.insert(id.clone(), strict_placement(entry)?);
                }
                let peakstone = placed
                    .keys()
                    .filter(|id| id.starts_with(PEAKSTONE_PREFIX))
                    .count();
                if peakstone > MAX_PEAKSTONE_PLACEMENTS {
                    return Err(ThemeError::Invalid("hud"));
                }
                Ok(placed)
            })
            .transpose()?;
        Ok(Self {
            name,
            menu_theme,
            wallpaper,
            accent,
            panel_opacity,
            crosshair,
            hud,
        })
    }

    pub fn to_code(&self) -> Result<String, ThemeError> {
        let mut packed =
            flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
        packed.write_all(self.to_json().as_bytes())?;
        let bytes = packed.finish()?;
        Ok(format!(
            "{THEME_CODE_PREFIX}{}",
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
        ))
    }

    pub fn from_code(text: &str) -> Result<Self, ThemeError> {
        let text = text.trim();
        let body = text
            .strip_prefix(THEME_CODE_PREFIX)
            .ok_or(ThemeError::NotACode)?;
        if body.len() > MAX_CODE_CHARS {
            return Err(ThemeError::CodeTooLong);
        }
        let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(body.trim_end_matches('='))
            .map_err(|_| ThemeError::BadCode)?;
        let mut json = Vec::new();
        flate2::read::DeflateDecoder::new(bytes.as_slice())
            .take(MAX_THEME_BYTES + 1)
            .read_to_end(&mut json)
            .map_err(|_| ThemeError::BadCode)?;
        if json.len() as u64 > MAX_THEME_BYTES {
            return Err(ThemeError::TooLarge);
        }
        let json = String::from_utf8(json).map_err(|_| ThemeError::BadCode)?;
        Self::from_json(&json)
    }

    pub fn to_file_bytes(&self) -> Result<Vec<u8>, ThemeError> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file(THEME_JSON, zip::write::SimpleFileOptions::default())?;
        zip.write_all(self.to_json().as_bytes())?;
        Ok(zip.finish()?.into_inner())
    }

    pub fn from_file_bytes(bytes: &[u8]) -> Result<Self, ThemeError> {
        if bytes.len() as u64 > MAX_FILE_BYTES {
            return Err(ThemeError::FileTooLarge);
        }
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
        if archive.len() > MAX_FILE_ENTRIES {
            return Err(ThemeError::TooManyEntries);
        }
        let mut total = 0u64;
        for index in 0..archive.len() {
            let size = archive.by_index_raw(index)?.size();
            total = total.saturating_add(size);
            if size > MAX_ENTRY_BYTES || total > MAX_TOTAL_BYTES {
                return Err(ThemeError::EntryTooLarge);
            }
        }
        let mut json = Vec::new();
        {
            let entry = match archive.by_name(THEME_JSON) {
                Ok(entry) => entry,
                Err(zip::result::ZipError::FileNotFound) => return Err(ThemeError::MissingJson),
                Err(error) => return Err(error.into()),
            };
            if entry.size() > MAX_THEME_BYTES {
                return Err(ThemeError::TooLarge);
            }
            entry.take(MAX_THEME_BYTES + 1).read_to_end(&mut json)?;
        }
        if json.len() as u64 > MAX_THEME_BYTES {
            return Err(ThemeError::TooLarge);
        }
        let json = String::from_utf8(json).map_err(|_| ThemeError::BadCode)?;
        Self::from_json(&json)
    }

    pub fn load_file(path: &Path) -> Result<Self, ThemeError> {
        let mut bytes = Vec::new();
        std::fs::File::open(path)?
            .take(MAX_FILE_BYTES + 1)
            .read_to_end(&mut bytes)?;
        Self::from_file_bytes(&bytes)
    }

    pub fn save_file(&self, path: &Path) -> Result<(), ThemeError> {
        write_atomically(path, &self.to_file_bytes()?)?;
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use serde_json::json;

    use super::*;

    fn styled() -> ModConfig {
        let mut config = ModConfig::default();
        config.menu_theme = MenuTheme::Sakura;
        config.wallpaper = Wallpaper::Panorama;
        config.accent = 0xe14a8f;
        config.panel_opacity = 0.5;
        let mut pixels = CrosshairPixels::EMPTY;
        pixels.set(3, 4, true);
        pixels.set(14, 14, true);
        config.set_crosshair_pixels(Some(pixels));
        config.set_placement(
            crate::KEYSTROKES,
            Some(Placement {
                x: 0.25,
                y: 0.75,
                scale: 1.5,
            }),
        );
        config.set_placement(
            "peakstone:my-mod",
            Some(Placement {
                x: 0.5,
                y: 0.5,
                scale: 2.0,
            }),
        );
        config
    }

    fn same_look(a: &ModConfig, b: &ModConfig) -> bool {
        a.menu_theme == b.menu_theme
            && a.wallpaper == b.wallpaper
            && a.accent == b.accent
            && a.panel_opacity == b.panel_opacity
            && a.crosshair_pixels() == b.crosshair_pixels()
            && a.saved_placement(crate::KEYSTROKES) == b.saved_placement(crate::KEYSTROKES)
            && a.saved_placement("peakstone:my-mod") == b.saved_placement("peakstone:my-mod")
    }

    fn with(extra: Value) -> String {
        let mut root = json!({ "theme_version": 1, "name": "Test" });
        root.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        root.to_string()
    }

    fn code_of(json: &[u8]) -> String {
        let mut packed =
            flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
        packed.write_all(json).unwrap();
        format!(
            "{THEME_CODE_PREFIX}{}",
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(packed.finish().unwrap())
        )
    }

    fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, bytes) in entries {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn a_code_round_trips() {
        let config = styled();
        let theme = Theme::from_config(&config, "Pink");
        let code = theme.to_code().unwrap();
        assert!(code.starts_with(THEME_CODE_PREFIX));
        let read = Theme::from_code(&format!("  {code}\n")).unwrap();
        assert_eq!(read, theme);
        let mut other = ModConfig::default();
        read.apply(&mut other);
        assert!(same_look(&config, &other));
    }

    #[test]
    fn a_file_round_trips() {
        let config = styled();
        let theme = Theme::from_config(&config, "Pink");
        let read = Theme::from_file_bytes(&theme.to_file_bytes().unwrap()).unwrap();
        assert_eq!(read, theme);
        let dir = tempfile_dir();
        let path = dir.join("pink.makotheme");
        theme.save_file(&path).unwrap();
        assert_eq!(Theme::load_file(&path).unwrap(), theme);
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn tempfile_dir() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "mako-theme-test-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_newer_version_is_refused() {
        let text = json!({ "theme_version": 2, "name": "Future", "layout": [] }).to_string();
        assert!(matches!(
            Theme::from_json(&text),
            Err(ThemeError::Newer { found: 2 })
        ));
        let code = code_of(text.as_bytes());
        assert!(matches!(
            Theme::from_code(&code),
            Err(ThemeError::Newer { found: 2 })
        ));
        let file = zip_of(&[(THEME_JSON, text.as_bytes())]);
        assert!(matches!(
            Theme::from_file_bytes(&file),
            Err(ThemeError::Newer { found: 2 })
        ));
    }

    #[test]
    fn a_missing_or_zero_version_is_refused() {
        let missing = json!({ "name": "Old" }).to_string();
        assert!(matches!(
            Theme::from_json(&missing),
            Err(ThemeError::NoVersion)
        ));
        let zero = json!({ "theme_version": 0, "name": "Zero" }).to_string();
        assert!(matches!(
            Theme::from_json(&zero),
            Err(ThemeError::Invalid("theme_version"))
        ));
    }

    #[test]
    fn an_oversized_code_is_refused_before_decoding() {
        let code = format!("{THEME_CODE_PREFIX}{}", "A".repeat(MAX_CODE_CHARS + 1));
        assert!(matches!(
            Theme::from_code(&code),
            Err(ThemeError::CodeTooLong)
        ));
    }

    #[test]
    fn oversized_inflated_data_is_refused() {
        let bomb = vec![b' '; MAX_THEME_BYTES as usize * 64];
        let code = code_of(&bomb);
        assert!(code.len() < MAX_CODE_CHARS);
        assert!(matches!(Theme::from_code(&code), Err(ThemeError::TooLarge)));
        let file = zip_of(&[(THEME_JSON, &bomb)]);
        assert!(matches!(
            Theme::from_file_bytes(&file),
            Err(ThemeError::TooLarge)
        ));
    }

    #[test]
    fn garbage_is_refused() {
        for text in [
            "",
            "hello",
            "MAKO1.",
            "MAKO1.!!!!",
            "MAKO1.AAAA",
            "MAKO2.AAAA",
        ] {
            assert!(Theme::from_code(text).is_err(), "{text:?}");
        }
        assert!(Theme::from_code(&code_of(b"not json")).is_err());
        assert!(Theme::from_code(&code_of(b"[1,2]")).is_err());
        assert!(Theme::from_file_bytes(b"not a zip").is_err());
        assert!(Theme::from_json("{").is_err());
    }

    #[test]
    fn a_file_needs_theme_json_and_few_entries() {
        let none = zip_of(&[("other.txt", b"x")]);
        assert!(matches!(
            Theme::from_file_bytes(&none),
            Err(ThemeError::MissingJson)
        ));
        let names: Vec<String> = (0..=MAX_FILE_ENTRIES).map(|n| format!("f{n}")).collect();
        let entries: Vec<(&str, &[u8])> = names.iter().map(|n| (n.as_str(), &b"x"[..])).collect();
        assert!(matches!(
            Theme::from_file_bytes(&zip_of(&entries)),
            Err(ThemeError::TooManyEntries)
        ));
    }

    #[test]
    fn missing_sections_keep_the_current_values() {
        let theme = Theme::from_json(&with(json!({ "accent": "#112233" }))).unwrap();
        assert_eq!(theme.menu_theme, None);
        assert_eq!(theme.hud, None);
        let mut config = styled();
        let before = config.clone();
        theme.apply(&mut config);
        assert_eq!(config.accent, 0x112233);
        assert_eq!(config.menu_theme, before.menu_theme);
        assert_eq!(config.wallpaper, before.wallpaper);
        assert_eq!(config.panel_opacity, before.panel_opacity);
        assert_eq!(config.crosshair_pixels(), before.crosshair_pixels());
        assert_eq!(
            config.saved_placement(crate::KEYSTROKES),
            before.saved_placement(crate::KEYSTROKES)
        );
    }

    #[test]
    fn a_hud_section_replaces_the_layout() {
        let theme = Theme::from_json(&with(json!({
            "hud": { "cps": { "x": 0.1, "y": 0.2 } }
        })))
        .unwrap();
        let mut config = styled();
        theme.apply(&mut config);
        assert_eq!(config.saved_placement(crate::KEYSTROKES), None);
        assert_eq!(config.saved_placement("peakstone:my-mod"), None);
        assert_eq!(
            config.saved_placement(crate::CPS),
            Some(Placement {
                x: 0.1,
                y: 0.2,
                scale: 1.0
            })
        );
    }

    #[test]
    fn unknown_fields_and_unknown_hud_elements_are_ignored() {
        let theme = Theme::from_json(&with(json!({
            "future": { "a": 1 },
            "accent": "#aabbcc",
            "hud": { "not_a_mod": { "x": 9, "y": 9 }, "peakstone:Bad Id": 5 }
        })))
        .unwrap();
        assert_eq!(theme.accent, Some(0xaabbcc));
        assert_eq!(theme.hud, Some(BTreeMap::new()));
    }

    #[test]
    fn invalid_numbers_and_values_are_refused() {
        let bad = [
            json!({ "accent": "#12345" }),
            json!({ "accent": "#gggggg" }),
            json!({ "accent": "#112233ff" }),
            json!({ "accent": 5 }),
            json!({ "panel_opacity": 1.5 }),
            json!({ "panel_opacity": -0.1 }),
            json!({ "panel_opacity": "half" }),
            json!({ "menu_theme": "Neon" }),
            json!({ "wallpaper": "../../etc/passwd" }),
            json!({ "crosshair": [0, 1, 2] }),
            json!({ "crosshair": vec![0u32; CROSSHAIR_GRID + 1] }),
            json!({ "crosshair": vec![0x8000u32; CROSSHAIR_GRID] }),
            json!({ "crosshair": vec![70000u32; CROSSHAIR_GRID] }),
            json!({ "hud": { "cps": { "x": 1.5, "y": 0.5 } } }),
            json!({ "hud": { "cps": { "x": 0.5, "y": -0.5 } } }),
            json!({ "hud": { "cps": { "x": 0.5, "y": 0.5, "scale": 99 } } }),
            json!({ "hud": { "cps": { "x": 0.5, "y": 0.5, "scale": 0.1 } } }),
            json!({ "hud": { "cps": { "x": 0.5 } } }),
            json!({ "hud": { "cps": "left" } }),
            json!({ "hud": [] }),
        ];
        for extra in bad {
            assert!(
                Theme::from_json(&with(extra.clone())).is_err(),
                "{extra} was accepted"
            );
        }
        assert!(matches!(
            Theme::from_json(r#"{"theme_version":1,"name":""}"#),
            Err(ThemeError::BadName)
        ));
        let long = json!({ "theme_version": 1, "name": "x".repeat(MAX_NAME_CHARS + 1) });
        assert!(matches!(
            Theme::from_json(&long.to_string()),
            Err(ThemeError::BadName)
        ));
    }

    #[test]
    fn shape_mode_clears_the_recipients_pixel_grid() {
        let sender = ModConfig::default();
        let theme = Theme::from_config(&sender, "Shape");
        assert_eq!(theme.crosshair, Some(None));
        let read = Theme::from_code(&theme.to_code().unwrap()).unwrap();
        assert_eq!(read.crosshair, Some(None));
        let mut recipient = styled();
        assert!(recipient.crosshair_pixels().is_some());
        read.apply(&mut recipient);
        assert_eq!(recipient.crosshair_pixels(), None);
    }

    #[test]
    fn an_old_theme_without_a_crosshair_section_leaves_the_crosshair_alone() {
        let theme = Theme::from_json(&with(json!({ "accent": "#112233" }))).unwrap();
        assert_eq!(theme.crosshair, None);
        let mut config = styled();
        let before = config.crosshair_pixels();
        theme.apply(&mut config);
        assert_eq!(config.crosshair_pixels(), before);
    }

    #[test]
    fn a_bad_name_falls_back_when_exporting() {
        let theme = Theme::from_config(&ModConfig::default(), "  ");
        assert_eq!(theme.name, Theme::DEFAULT_NAME);
    }
}
