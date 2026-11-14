use std::io::Cursor;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

const MAX_WIDTH: u32 = 2048;
const FADE: Duration = Duration::from_millis(350);

const FILES: [(&str, &[u8]); 16] = [
    (
        "graphite",
        include_bytes!("../../../docs/images/wallpapers/graphite.webp"),
    ),
    (
        "sakura",
        include_bytes!("../../../docs/images/wallpapers/sakura.webp"),
    ),
    (
        "ocean",
        include_bytes!("../../../docs/images/wallpapers/ocean.webp"),
    ),
    (
        "matcha",
        include_bytes!("../../../docs/images/wallpapers/matcha.webp"),
    ),
    (
        "lavender",
        include_bytes!("../../../docs/images/wallpapers/lavender.webp"),
    ),
    (
        "ember",
        include_bytes!("../../../docs/images/wallpapers/ember.webp"),
    ),
    (
        "frost",
        include_bytes!("../../../docs/images/wallpapers/frost.webp"),
    ),
    (
        "aurora",
        include_bytes!("../../../docs/images/wallpapers/aurora.webp"),
    ),
    (
        "dunes",
        include_bytes!("../../../docs/images/wallpapers/dunes.webp"),
    ),
    (
        "tidal",
        include_bytes!("../../../docs/images/wallpapers/tidal.webp"),
    ),
    (
        "rainfall",
        include_bytes!("../../../docs/images/wallpapers/rainfall.webp"),
    ),
    (
        "cloudbreak",
        include_bytes!("../../../docs/images/wallpapers/cloudbreak.webp"),
    ),
    (
        "inkwood",
        include_bytes!("../../../docs/images/wallpapers/inkwood.webp"),
    ),
    (
        "moonless-coast",
        include_bytes!("../../../docs/images/wallpapers/moonless-coast.webp"),
    ),
    (
        "plum-night",
        include_bytes!("../../../docs/images/wallpapers/plum-night.webp"),
    ),
    (
        "obsidian",
        include_bytes!("../../../docs/images/wallpapers/obsidian.webp"),
    ),
];

pub struct Picture {
    pub size: (u32, u32),
    pub rgba: Vec<u8>,
}

pub fn decode(key: &str) -> Option<Picture> {
    let bytes = FILES.iter().find(|(k, _)| *k == key)?.1;
    let mut decoder = image_webp::WebPDecoder::new(Cursor::new(bytes)).ok()?;
    let (mut width, mut height) = decoder.dimensions();
    let alpha = decoder.has_alpha();
    let mut data = vec![0; decoder.output_buffer_size()?];
    decoder.read_image(&mut data).ok()?;
    let mut rgba = if alpha {
        data
    } else {
        data.as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&[r, g, b]| [r, g, b, 255])
            .collect()
    };
    while width > MAX_WIDTH && height >= 2 {
        (rgba, width, height) = halve(&rgba, width, height);
    }
    Some(Picture {
        size: (width, height),
        rgba,
    })
}

fn halve(rgba: &[u8], width: u32, height: u32) -> (Vec<u8>, u32, u32) {
    let (w, h) = (width / 2, height / 2);
    let stride = width as usize * 4;
    let mut out = vec![0u8; w as usize * h as usize * 4];
    for y in 0..h as usize {
        let top = &rgba[2 * y * stride..][..stride];
        let bottom = &rgba[(2 * y + 1) * stride..][..stride];
        for x in 0..w as usize {
            for c in 0..4 {
                let at = 8 * x + c;
                let sum = u32::from(top[at])
                    + u32::from(top[at + 4])
                    + u32::from(bottom[at])
                    + u32::from(bottom[at + 4]);
                out[(y * w as usize + x) * 4 + c] = ((sum + 2) / 4) as u8;
            }
        }
    }
    (out, w, h)
}

pub fn panorama_faces() -> Option<[mako_assets::Image; 6]> {
    let mut jar = mako_assets::MinecraftDir::locate()
        .ok()?
        .version("1.8.9")
        .ok()?;
    let mut faces = Vec::with_capacity(6);
    for index in 0..6 {
        let path = format!("assets/minecraft/textures/gui/title/background/panorama_{index}.png");
        let bytes = jar.read(&path).ok()?;
        faces.push(mako_assets::decode_png(&bytes).ok()?);
    }
    faces.try_into().ok()
}

pub enum Change {
    Clear,
    Show(Picture),
}

#[derive(Default)]
pub struct Loader {
    wanted: Option<&'static str>,
    pending: Option<Receiver<(&'static str, Option<Picture>)>>,
    visible: Option<(f32, Instant)>,
}

impl Loader {
    pub fn poll(&mut self, wanted: Option<&'static str>) -> Option<Change> {
        if wanted != self.wanted {
            self.wanted = wanted;
            self.pending = None;
            match wanted {
                None => return Some(Change::Clear),
                Some(key) => {
                    let (sender, receiver) = channel();
                    std::thread::spawn(move || {
                        let _ = sender.send((key, decode(key)));
                    });
                    self.pending = Some(receiver);
                }
            }
        }
        let (key, picture) = self.pending.as_ref()?.try_recv().ok()?;
        self.pending = None;
        if Some(key) != self.wanted {
            return None;
        }
        match picture {
            Some(picture) => Some(Change::Show(picture)),
            None => {
                log::warn!("wallpaper {key} could not be decoded");
                Some(Change::Clear)
            }
        }
    }

    pub fn set_visible(&mut self, aspect: Option<f32>, now: Instant) {
        self.visible = aspect.map(|aspect| (aspect, now));
    }

    pub fn view(&self, now: Instant) -> Option<(f32, f32)> {
        let (aspect, since) = self.visible?;
        let fade = now.saturating_duration_since(since).as_secs_f32() / FADE.as_secs_f32();
        Some((aspect, fade.clamp(0.0, 1.0)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_wallpaper_is_bundled_and_decodes() {
        for (key, _) in mako_mods::WALLPAPERS {
            let bytes = FILES
                .iter()
                .find(|(k, _)| *k == key)
                .unwrap_or_else(|| panic!("{key} is not bundled"))
                .1;
            let decoder = image_webp::WebPDecoder::new(Cursor::new(bytes))
                .unwrap_or_else(|error| panic!("{key}: {error}"));
            let (width, height) = decoder.dimensions();
            assert!(width >= 1280 && height >= 720, "{key} {width}x{height}");
        }
        let picture = decode("obsidian").unwrap();
        assert!(picture.size.0 <= MAX_WIDTH, "{:?}", picture.size);
        assert_eq!(
            picture.rgba.len(),
            picture.size.0 as usize * picture.size.1 as usize * 4
        );
    }

    #[test]
    fn halving_averages_two_by_two_blocks() {
        let rgba = [
            0, 0, 0, 255, 4, 4, 4, 255, 8, 8, 8, 255, 8, 8, 8, 255, //
            8, 8, 8, 255, 4, 4, 4, 255, 8, 8, 8, 255, 8, 8, 8, 255,
        ];
        let (out, w, h) = halve(&rgba, 4, 2);
        assert_eq!((w, h), (2, 1));
        assert_eq!(out, vec![4, 4, 4, 255, 8, 8, 8, 255]);
    }
}
