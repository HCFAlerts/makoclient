use std::path::Path;

use anyhow::{Context, Result, bail};
use mako_assets::Image;
use mako_render::Screenshot;

use crate::favicon;

pub const FILE: &str = "icon.png";
const MAX_FILE_BYTES: u64 = 256 * 1024;

pub fn from_screenshot(shot: &Screenshot) -> Option<Image> {
    let (w, h) = (shot.width, shot.height);
    if w == 0 || h == 0 || shot.rgba.len() != (w as usize) * (h as usize) * 4 {
        return None;
    }
    let edge = w.min(h);
    let (x0, y0) = ((w - edge) / 2, (h - edge) / 2);
    let mut rgba = Vec::with_capacity((edge * edge * 4) as usize);
    for y in y0..y0 + edge {
        let start = ((y * w + x0) * 4) as usize;
        for pixel in shot.rgba[start..start + (edge * 4) as usize]
            .as_chunks::<4>()
            .0
        {
            rgba.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
        }
    }
    Some(favicon::resize(&Image {
        width: edge,
        height: edge,
        rgba,
    }))
}

pub fn save(dir: &Path, shot: &Screenshot) -> Result<()> {
    let Some(icon) = from_screenshot(shot) else {
        bail!("the screenshot has an invalid size");
    };
    let bytes = mako_assets::encode_png(&icon).context("cannot encode the world icon")?;
    let path = dir.join(FILE);
    std::fs::write(&path, bytes).with_context(|| format!("cannot write {}", path.display()))
}

pub fn load(dir: &Path) -> Option<Image> {
    let path = dir.join(FILE);
    let size = std::fs::metadata(&path).ok()?.len();
    if size > MAX_FILE_BYTES {
        return None;
    }
    let bytes = std::fs::read(&path).ok()?;
    let image = mako_assets::decode_png(&bytes).ok()?;
    (image.width == favicon::SIZE && image.height == favicon::SIZE).then_some(image)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shot(width: u32, height: u32) -> Screenshot {
        let mut rgba = Vec::new();
        for _y in 0..height {
            for x in 0..width {
                let red = if x < (width - height) / 2 { 255 } else { 0 };
                rgba.extend_from_slice(&[red, 40, 80, 7]);
            }
        }
        Screenshot {
            width,
            height,
            rgba,
        }
    }

    #[test]
    fn the_icon_is_the_opaque_centre_square_scaled_to_64() {
        let icon = from_screenshot(&shot(200, 100)).expect("icon");
        assert_eq!((icon.width, icon.height), (64, 64));
        assert!(
            icon.rgba
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| *p == [0, 40, 80, 255])
        );
        let bad = Screenshot {
            width: 4,
            height: 4,
            rgba: vec![0; 3],
        };
        assert!(from_screenshot(&bad).is_none());
    }

    #[test]
    fn an_icon_round_trips_and_bad_files_are_ignored() {
        let dir = tempfile::tempdir().expect("dir");
        assert!(load(dir.path()).is_none());
        save(dir.path(), &shot(120, 90)).expect("save");
        let icon = load(dir.path()).expect("load");
        assert_eq!((icon.width, icon.height), (64, 64));
        std::fs::write(dir.path().join(FILE), b"not a png").expect("write");
        assert!(load(dir.path()).is_none());
        let small = Image {
            width: 8,
            height: 8,
            rgba: vec![9; 256],
        };
        let bytes = mako_assets::encode_png(&small).expect("png");
        std::fs::write(dir.path().join(FILE), bytes).expect("write");
        assert!(load(dir.path()).is_none());
    }
}
