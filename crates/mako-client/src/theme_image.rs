use std::path::PathBuf;

use mako_mods::MenuTheme;

fn candidates(theme: MenuTheme) -> Vec<PathBuf> {
    let file = format!("{}.png", theme.name().to_ascii_lowercase());
    let mut out = Vec::new();
    if let Some(dir) = crate::menu::config_dir() {
        out.push(dir.join("themes").join(&file));
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        out.push(dir.join("themes").join(&file));
    }
    #[cfg(feature = "dev")]
    out.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join("themes")
            .join(&file),
    );
    out
}

fn key_out_white(rgba: &mut [u8]) {
    if rgba.as_chunks::<4>().0.iter().any(|p| p[3] < 250) {
        return;
    }
    for p in rgba.as_chunks_mut::<4>().0 {
        let min = p[0].min(p[1]).min(p[2]);
        let alpha = 255 - min;
        if alpha == 0 {
            p[0] = 0;
            p[1] = 0;
            p[2] = 0;
        } else {
            for c in &mut p[..3] {
                let unmixed = (f32::from(*c) - 255.0) * 255.0 / f32::from(alpha) + 255.0;
                *c = unmixed.round().clamp(0.0, 255.0) as u8;
            }
        }
        p[3] = alpha;
    }
}

pub fn load(theme: MenuTheme) -> Option<((u32, u32), Vec<u8>)> {
    for path in candidates(theme) {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        match mako_assets::decode_png(&bytes) {
            Ok(mut image) => {
                key_out_white(&mut image.rgba);
                log::info!(
                    "theme picture {} loaded from {}",
                    theme.name(),
                    path.display()
                );
                return Some(((image.width, image.height), image.rgba));
            }
            Err(error) => log::warn!("theme picture {} is not usable: {error}", path.display()),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn white_becomes_see_through_only_when_there_is_no_alpha() {
        let mut flat = vec![255, 255, 255, 255, 255, 0, 0, 255, 128, 128, 128, 255];
        key_out_white(&mut flat);
        assert_eq!(flat[3], 0);
        assert_eq!(&flat[4..8], &[255, 0, 0, 255]);
        assert_eq!(flat[11], 127);
        let mut keyed = vec![255, 255, 255, 255, 0, 0, 0, 0];
        key_out_white(&mut keyed);
        assert_eq!(keyed[3], 255);
    }

    #[test]
    fn the_source_folder_is_searched_only_in_dev_builds() {
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let searched = candidates(MenuTheme::Sakura)
            .iter()
            .any(|path| path.starts_with(source));
        assert_eq!(searched, cfg!(feature = "dev"));
    }
}
