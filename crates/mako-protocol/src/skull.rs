use mako_world::SkullOwner;
use mako_world::item_data::{ITEM_SKULL, PLAYER_SKULL};

use crate::nbt::{Nbt, read_root};
use crate::play::players::{TEXTURES_PROPERTY, parse_textures, texture_hash, valid_player_name};

const MAX_TEXTURE_VALUE: usize = 4096;

pub fn skin_url(value: &str) -> Option<String> {
    if value.len() > MAX_TEXTURE_VALUE {
        return None;
    }
    let url = parse_textures(value)?.skin_url?;
    texture_hash(&url)?;
    Some(url)
}

pub(crate) fn owner(nbt: &Nbt) -> Option<SkullOwner> {
    let value = nbt
        .get("Properties")
        .and_then(|properties| properties.get(TEXTURES_PROPERTY))
        .and_then(Nbt::as_list)
        .and_then(|textures| textures.first())
        .and_then(|entry| entry.str("Value"));
    if let Some(url) = value.and_then(skin_url) {
        return Some(SkullOwner::Texture(url));
    }
    let name = nbt.as_str().or_else(|| nbt.str("Name"))?;
    valid_player_name(name).then(|| SkullOwner::Name(name.to_ascii_lowercase()))
}

pub fn item_owner(item: u16, damage: i16, raw: Option<&[u8]>) -> Option<SkullOwner> {
    if item != ITEM_SKULL || damage != i16::from(PLAYER_SKULL) {
        return None;
    }
    let mut raw = raw?;
    let tag = read_root(&mut raw).ok()??;
    if !raw.is_empty() {
        return None;
    }
    owner(tag.get("SkullOwner")?)
}

#[cfg(test)]
mod tests {
    use base64::Engine;

    use super::*;

    fn tagged_owner(name: &str, value: &str) -> Nbt {
        Nbt::Compound(vec![
            ("Name".into(), Nbt::String(name.into())),
            (
                "Id".into(),
                Nbt::String("01234567-89ab-cdef-0123-456789abcdef".into()),
            ),
            (
                "Properties".into(),
                Nbt::Compound(vec![(
                    "textures".into(),
                    Nbt::List(vec![Nbt::Compound(vec![(
                        "Value".into(),
                        Nbt::String(value.into()),
                    )])]),
                )]),
            ),
        ])
    }

    fn property(url: &str) -> String {
        let json = format!(r#"{{"textures":{{"SKIN":{{"url":"{url}"}}}}}}"#);
        base64::engine::general_purpose::STANDARD.encode(json)
    }

    #[test]
    fn valid_embedded_texture_takes_priority_over_a_name() {
        let url = "http://textures.minecraft.net/texture/ab12";
        let tag = tagged_owner("Test_Player", &property(url));
        assert_eq!(owner(&tag), Some(SkullOwner::Texture(url.into())));
        let mut root = Vec::new();
        crate::nbt::write_root(
            &mut root,
            Some(&Nbt::Compound(vec![("SkullOwner".into(), tag)])),
        );
        assert_eq!(
            item_owner(ITEM_SKULL, i16::from(PLAYER_SKULL), Some(&root)),
            Some(SkullOwner::Texture(url.into()))
        );
    }

    #[test]
    fn unsafe_texture_urls_and_malformed_properties_fall_back_to_a_valid_name() {
        for value in [
            property("https://textures.minecraft.net.evil/texture/abc"),
            property("http://textures.minecraft.net/texture/ab?x=1"),
            property(&format!(
                "https://textures.minecraft.net/texture/{}",
                "a".repeat(129)
            )),
            "not base64!".into(),
            "A".repeat(MAX_TEXTURE_VALUE + 1),
        ] {
            assert_eq!(skin_url(&value), None);
            assert_eq!(
                owner(&tagged_owner("Valid_Name", &value)),
                Some(SkullOwner::Name("valid_name".into()))
            );
        }
        for name in ["", "../name", "x/y", "toolongforaplayername"] {
            assert_eq!(owner(&Nbt::String(name.into())), None);
        }
        assert_eq!(owner(&Nbt::Int(3)), None);
    }
}
