use mako_assets::{LanguageInfo, MinecraftDir};

use crate::chat::Translations;

const VERSION: &str = "1.8.9";
const ASSET_INDEX: &str = "1.8";

pub fn available_languages() -> Vec<LanguageInfo> {
    let load = || -> mako_assets::Result<Vec<LanguageInfo>> {
        let dir = MinecraftDir::locate()?;
        let mut jar = dir.version(VERSION)?;
        let store = dir.asset_store(ASSET_INDEX)?;
        mako_assets::languages(&mut jar, &store)
    };
    match load() {
        Ok(list) => list,
        Err(error) => {
            log::warn!("cannot list 1.8.9 languages, only English is offered: {error}");
            vec![LanguageInfo::english()]
        }
    }
}

pub fn overlay(code: &str) -> Option<String> {
    if code == "en_US" {
        return None;
    }
    let load = || -> mako_assets::Result<Vec<u8>> {
        let dir = MinecraftDir::locate()?;
        let mut jar = dir.version(VERSION)?;
        let store = dir.asset_store(ASSET_INDEX)?;
        mako_assets::read_language(&mut jar, &store, code)
    };
    match load() {
        Ok(bytes) => Some(String::from_utf8_lossy(&bytes).into_owned()),
        Err(error) => {
            log::warn!("cannot load language {code}, using en_US: {error}");
            None
        }
    }
}
pub fn load_translations(code: &str) -> Translations {
    let load = || -> mako_assets::Result<Translations> {
        let dir = MinecraftDir::locate()?;
        let mut jar = dir.version(VERSION)?;
        let store = dir.asset_store(ASSET_INDEX)?;
        let base = mako_assets::read_language(&mut jar, &store, "en_US")?;
        let overlay = if code == "en_US" {
            None
        } else {
            match mako_assets::read_language(&mut jar, &store, code) {
                Ok(bytes) => Some(bytes),
                Err(error) => {
                    log::warn!("cannot load language {code}, using en_US: {error}");
                    None
                }
            }
        };
        Ok(Translations::parse(&merged_text(&base, overlay.as_deref())))
    };
    match load() {
        Ok(translations) => translations,
        Err(error) => {
            log::warn!("cannot load 1.8.9 translations, chat shows raw keys: {error}");
            Translations::default()
        }
    }
}

fn merged_text(base: &[u8], overlay: Option<&[u8]>) -> String {
    let mut text = String::from_utf8_lossy(base).into_owned();
    if let Some(bytes) = overlay {
        text.push('\n');
        text.push_str(&String::from_utf8_lossy(bytes));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_wins_and_base_fills_missing_keys() {
        let base = b"menu.game=Game\nmenu.quit=Quit Game\n";
        let overlay = b"menu.game=Hra\n";
        let t = Translations::parse(&merged_text(base, Some(overlay)));
        assert_eq!(t.get("menu.game"), Some("Hra"));
        assert_eq!(t.get("menu.quit"), Some("Quit Game"));
    }

    #[test]
    fn without_overlay_keeps_base() {
        let t = Translations::parse(&merged_text(b"a=1\n", None));
        assert_eq!(t.get("a"), Some("1"));
    }

    #[test]
    fn base_without_trailing_newline_still_merges() {
        let t = Translations::parse(&merged_text(b"a=1", Some(b"a=2\nb=3")));
        assert_eq!(t.get("a"), Some("2"));
        assert_eq!(t.get("b"), Some("3"));
    }

    #[test]
    fn comments_and_invalid_utf8_are_tolerated() {
        let base = b"# comment\na=1\n";
        let overlay = b"b=\xff\n";
        let t = Translations::parse(&merged_text(base, Some(overlay)));
        assert_eq!(t.get("a"), Some("1"));
        assert!(t.get("b").is_some());
    }
}
