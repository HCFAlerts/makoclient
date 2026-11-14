use std::io::Write;
use std::path::Path;

use crate::keybinds::{Action, Bind, KeyBinds};

const MAX_FILE_BYTES: u64 = 1 << 20;
const MAX_EXTRA_LINES: usize = 512;
const KEY_PREFIX: &str = "key_";
pub const UNLIMITED_FPS: u32 = 260;
pub const GUI_SCALES: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slider {
    Fov,
    RenderDistance,
    MaxFps,
    Gamma,
    Sensitivity,
}

impl Slider {
    fn range(self) -> (f32, f32, f32) {
        match self {
            Self::Fov => (30.0, 110.0, 1.0),
            Self::RenderDistance => (2.0, 32.0, 1.0),
            Self::MaxFps => (10.0, UNLIMITED_FPS as f32, 10.0),
            Self::Gamma | Self::Sensitivity => (0.0, 1.0, 0.0),
        }
    }

    fn snap(self, value: f32) -> f32 {
        let (min, max, step) = self.range();
        let snapped = if step > 0.0 {
            step * (value / step + 0.5).floor()
        } else {
            value
        };
        snapped.clamp(min, max)
    }

    pub fn normalize(self, value: f32) -> f32 {
        let (min, max, _) = self.range();
        ((self.snap(value) - min) / (max - min)).clamp(0.0, 1.0)
    }

    pub fn denormalize(self, t: f32) -> f32 {
        let (min, max, _) = self.range();
        self.snap(min + (max - min) * t.clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GameOptions {
    pub fov: f32,
    pub render_distance: u8,
    pub max_fps: u32,
    pub vsync: bool,
    pub gui_scale: u8,
    pub particles: u8,
    pub fullscreen: bool,
    pub fancy_graphics: bool,
    pub clouds: bool,
    pub gamma: f32,
    pub sensitivity: f32,
    pub invert_mouse: bool,
    pub resource_packs: Vec<String>,
    pub keys: KeyBinds,
    extra: Vec<(String, String)>,
}

impl Default for GameOptions {
    fn default() -> Self {
        Self {
            fov: 70.0,
            render_distance: 12,
            max_fps: 120,
            vsync: true,
            gui_scale: 0,
            particles: 0,
            fullscreen: false,
            fancy_graphics: true,
            clouds: true,
            gamma: 0.0,
            sensitivity: 0.5,
            invert_mouse: false,
            resource_packs: Vec::new(),
            keys: KeyBinds::default(),
            extra: Vec::new(),
        }
    }
}

fn on_off(value: bool) -> &'static str {
    if value { "ON" } else { "OFF" }
}

fn parse_float(text: &str, slider: Slider) -> Option<f32> {
    text.trim()
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
        .map(|v| slider.snap(v))
}

fn parse_bool(text: &str) -> Option<bool> {
    match text.trim() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

impl GameOptions {
    pub fn get(&self, slider: Slider) -> f32 {
        match slider {
            Slider::Fov => self.fov,
            Slider::RenderDistance => f32::from(self.render_distance),
            Slider::MaxFps => self.max_fps as f32,
            Slider::Gamma => self.gamma,
            Slider::Sensitivity => self.sensitivity,
        }
    }

    pub fn set(&mut self, slider: Slider, value: f32) {
        let value = slider.snap(value);
        match slider {
            Slider::Fov => self.fov = value,
            Slider::RenderDistance => self.render_distance = value as u8,
            Slider::MaxFps => self.max_fps = value as u32,
            Slider::Gamma => self.gamma = value,
            Slider::Sensitivity => self.sensitivity = value,
        }
    }

    pub fn label(&self, slider: Slider) -> String {
        let t = slider.normalize(self.get(slider));
        match slider {
            Slider::Fov if self.fov == 70.0 => "FOV: Normal".into(),
            Slider::Fov if self.fov == 110.0 => "FOV: Quake Pro".into(),
            Slider::Fov => format!("FOV: {}", self.fov as i32),
            Slider::RenderDistance => format!("Render Distance: {} chunks", self.render_distance),
            Slider::MaxFps if self.max_fps >= UNLIMITED_FPS => "Max Framerate: Unlimited".into(),
            Slider::MaxFps => format!("Max Framerate: {} fps", self.max_fps),
            Slider::Gamma if t == 0.0 => "Brightness: Moody".into(),
            Slider::Gamma if t == 1.0 => "Brightness: Bright".into(),
            Slider::Gamma => format!("Brightness: +{}%", (t * 100.0) as i32),
            Slider::Sensitivity if t == 0.0 => "Sensitivity: *yawn*".into(),
            Slider::Sensitivity if t == 1.0 => "Sensitivity: HYPERSPEED!!!".into(),
            Slider::Sensitivity => format!("Sensitivity: {}%", (t * 200.0) as i32),
        }
    }

    pub fn gui_scale_label(&self) -> String {
        let name = match self.gui_scale {
            1 => "Small",
            2 => "Normal",
            3 => "Large",
            _ => "Auto",
        };
        format!("GUI Scale: {name}")
    }

    pub fn particles_label(&self) -> String {
        let name = match self.particles {
            1 => "Decreased",
            2 => "Minimal",
            _ => "All",
        };
        format!("Particles: {name}")
    }

    pub fn cycle_particles(&mut self) {
        self.particles = (self.particles + 1) % 3;
    }

    pub fn vsync_label(&self) -> String {
        format!("Use VSync: {}", on_off(self.vsync))
    }

    pub fn fullscreen_label(&self) -> String {
        format!("Fullscreen: {}", on_off(self.fullscreen))
    }

    pub fn graphics_label(&self) -> String {
        format!(
            "Graphics: {}",
            if self.fancy_graphics { "Fancy" } else { "Fast" }
        )
    }

    pub fn clouds_label(&self) -> String {
        format!("Clouds: {}", on_off(self.clouds))
    }

    pub fn invert_label(&self) -> String {
        format!("Invert Mouse: {}", on_off(self.invert_mouse))
    }

    pub fn cycle_gui_scale(&mut self) {
        self.gui_scale = (self.gui_scale + 1) % GUI_SCALES;
    }

    pub fn fps_limit(&self) -> Option<u32> {
        (self.max_fps < UNLIMITED_FPS).then_some(self.max_fps)
    }

    pub fn fov_radians(&self) -> f32 {
        self.fov.to_radians()
    }

    pub fn mouse_delta(&self, (x, y): (f64, f64)) -> (f64, f64) {
        if self.invert_mouse { (x, y) } else { (x, -y) }
    }

    pub fn parse(text: &str) -> Self {
        let mut options = Self::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once(':') else {
                continue;
            };
            if !options.apply(key, value) && options.extra.len() < MAX_EXTRA_LINES {
                options.extra.push((key.to_string(), value.to_string()));
            }
        }
        options
    }

    fn apply(&mut self, key: &str, value: &str) -> bool {
        match key {
            "fov" => {
                if let Some(v) = parse_float(value, Slider::Fov) {
                    self.fov = v;
                }
            }
            "renderDistance" => {
                if let Some(v) = parse_float(value, Slider::RenderDistance) {
                    self.render_distance = v as u8;
                }
            }
            "maxFps" => {
                if let Some(v) = parse_float(value, Slider::MaxFps) {
                    self.max_fps = v as u32;
                }
            }
            "gamma" => {
                if let Some(v) = parse_float(value, Slider::Gamma) {
                    self.gamma = v;
                }
            }
            "mouseSensitivity" => {
                if let Some(v) = parse_float(value, Slider::Sensitivity) {
                    self.sensitivity = v;
                }
            }
            "guiScale" => {
                if let Some(v) = value.trim().parse::<u8>().ok().filter(|v| *v < GUI_SCALES) {
                    self.gui_scale = v;
                }
            }
            "particles" => {
                if let Some(v) = value.trim().parse::<u8>().ok().filter(|v| *v < 3) {
                    self.particles = v;
                }
            }
            "enableVsync" => {
                if let Some(v) = parse_bool(value) {
                    self.vsync = v;
                }
            }
            "fullscreen" => {
                if let Some(v) = parse_bool(value) {
                    self.fullscreen = v;
                }
            }
            "resourcePacks" => {
                if let Ok(names) = serde_json::from_str::<Vec<String>>(value) {
                    self.resource_packs = names;
                }
            }
            "fancyGraphics" => {
                if let Some(v) = parse_bool(value) {
                    self.fancy_graphics = v;
                }
            }
            "clouds" => {
                if let Some(v) = parse_bool(value) {
                    self.clouds = v;
                }
            }
            "invertYMouse" => {
                if let Some(v) = parse_bool(value) {
                    self.invert_mouse = v;
                }
            }
            _ => {
                let Some(id) = key.strip_prefix(KEY_PREFIX) else {
                    return false;
                };
                let Some(action) = Action::ALL.iter().find(|a| a.id() == id) else {
                    return false;
                };
                if let Some(bind) = value.trim().parse::<i32>().ok().and_then(Bind::from_code) {
                    let _ = self.keys.set(*action, bind);
                }
            }
        }
        true
    }

    pub fn to_text(&self) -> String {
        let mut out = String::new();
        let mut line = |key: &str, value: String| {
            out.push_str(key);
            out.push(':');
            out.push_str(&value);
            out.push('\n');
        };
        line("fov", format!("{}", self.fov));
        line("renderDistance", self.render_distance.to_string());
        line("maxFps", self.max_fps.to_string());
        line("enableVsync", self.vsync.to_string());
        line("guiScale", self.gui_scale.to_string());
        line("particles", self.particles.to_string());
        line("fullscreen", self.fullscreen.to_string());
        line("fancyGraphics", self.fancy_graphics.to_string());
        line("clouds", self.clouds.to_string());
        line("gamma", format!("{}", self.gamma));
        line("mouseSensitivity", format!("{}", self.sensitivity));
        line("invertYMouse", self.invert_mouse.to_string());
        if let Ok(packs) = serde_json::to_string(&self.resource_packs) {
            line("resourcePacks", packs);
        }
        for action in Action::ALL {
            line(
                &format!("{KEY_PREFIX}{}", action.id()),
                self.keys.get(action).code().to_string(),
            );
        }
        for (key, value) in &self.extra {
            line(key, value.clone());
        }
        out
    }

    pub fn load(path: Option<&Path>) -> Self {
        let Some(path) = path else {
            return Self::default();
        };
        match std::fs::metadata(path) {
            Ok(meta) if meta.len() > MAX_FILE_BYTES => {
                log::warn!("{} is too large; using default options", path.display());
                Self::default()
            }
            Ok(_) => match std::fs::read(path) {
                Ok(bytes) => Self::parse(&String::from_utf8_lossy(&bytes)),
                Err(error) => {
                    log::warn!("cannot read {}: {error}", path.display());
                    Self::default()
                }
            },
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self, path: Option<&Path>) -> std::io::Result<()> {
        let Some(path) = path else {
            return Ok(());
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let temp = path.with_extension("txt.tmp");
        let mut file = std::fs::File::create(&temp)?;
        file.write_all(self.to_text().as_bytes())?;
        file.sync_all()?;
        std::fs::rename(temp, path)
    }
}

#[cfg(test)]
mod tests {
    use winit::keyboard::KeyCode;

    use super::*;

    #[test]
    fn options_round_trip_through_the_file() {
        let dir = std::env::temp_dir().join(format!("mako-options-{}", std::process::id()));
        let path = dir.join("options.txt");
        let mut options = GameOptions {
            fov: 95.0,
            render_distance: 6,
            max_fps: UNLIMITED_FPS,
            vsync: false,
            gui_scale: 2,
            fullscreen: true,
            fancy_graphics: false,
            clouds: false,
            gamma: 0.25,
            sensitivity: 0.75,
            invert_mouse: true,
            ..GameOptions::default()
        };
        options
            .keys
            .set(Action::Jump, Bind::Key(KeyCode::KeyX))
            .unwrap();
        options.keys.set(Action::Attack, Bind::Mouse(4)).unwrap();
        options.save(Some(&path)).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("fov:95\n"));
        assert!(text.contains("fancyGraphics:false\n"));
        assert!(text.contains("clouds:false\n"));
        assert!(text.contains("key_key.jump:45\n"));
        assert!(text.contains("key_key.attack:-96\n"));
        assert!(text.contains("key_key.hotbar.9:10\n"));
        assert_eq!(GameOptions::load(Some(&path)), options);
        assert_eq!(GameOptions::load(None), GameOptions::default());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn graphics_and_cloud_labels_follow_the_options() {
        let mut options = GameOptions::default();
        assert_eq!(options.graphics_label(), "Graphics: Fancy");
        assert_eq!(options.clouds_label(), "Clouds: ON");
        options.fancy_graphics = false;
        options.clouds = false;
        assert_eq!(options.graphics_label(), "Graphics: Fast");
        assert_eq!(options.clouds_label(), "Clouds: OFF");
        let bad = GameOptions::parse("fancyGraphics:2\nclouds:fast\n");
        assert!(bad.fancy_graphics && bad.clouds);
    }

    #[test]
    fn unknown_lines_are_kept() {
        let options = GameOptions::parse("lang:en_US\nfov:80\nkey_key.unknown:5\n");
        let text = options.to_text();
        assert!(text.contains("lang:en_US\n"));
        assert!(text.contains("key_key.unknown:5\n"));
        assert_eq!(GameOptions::parse(&text), options);
    }

    #[test]
    fn corrupt_values_fall_back_to_defaults_or_clamp() {
        let text = "fov:NaN\nrenderDistance:-4\nmaxFps:9999\nenableVsync:maybe\nguiScale:7\n\
                    gamma:inf\nmouseSensitivity:3\ninvertYMouse:\nkey_key.jump:54\n\
                    key_key.drop:abc\nkey_key.chat:-500\n\u{0}\u{1}garbage\n:::\nfullscreen:true";
        let options = GameOptions::parse(text);
        let defaults = GameOptions::default();
        assert_eq!(options.fov, defaults.fov);
        assert_eq!(options.render_distance, 2);
        assert_eq!(options.max_fps, UNLIMITED_FPS);
        assert_eq!(options.vsync, defaults.vsync);
        assert_eq!(options.gui_scale, 0);
        assert_eq!(options.gamma, 0.0);
        assert_eq!(options.sensitivity, 1.0);
        assert!(!options.invert_mouse);
        assert!(options.fullscreen);
        assert!(options.fancy_graphics && options.clouds);
        assert_eq!(options.keys, KeyBinds::default());
        let binary = String::from_utf8_lossy(&[0xff, 0xfe, b':', 0x80, b'\n']).into_owned();
        assert_eq!(
            GameOptions::parse(&binary).keys,
            GameOptions::default().keys
        );
    }

    #[test]
    fn too_large_or_missing_files_give_defaults() {
        let dir = std::env::temp_dir().join(format!("mako-options-big-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("options.txt");
        assert_eq!(GameOptions::load(Some(&path)), GameOptions::default());
        std::fs::write(&path, "fov:90\n".repeat(200_000)).unwrap();
        assert_eq!(GameOptions::load(Some(&path)), GameOptions::default());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn fov_slider_maps_like_vanilla() {
        let mut options = GameOptions::default();
        assert_eq!(options.label(Slider::Fov), "FOV: Normal");
        assert_eq!(Slider::Fov.normalize(70.0), 0.5);
        options.set(Slider::Fov, Slider::Fov.denormalize(1.0));
        assert_eq!(options.fov, 110.0);
        assert_eq!(options.label(Slider::Fov), "FOV: Quake Pro");
        options.set(Slider::Fov, Slider::Fov.denormalize(0.0));
        assert_eq!(options.label(Slider::Fov), "FOV: 30");
        assert_eq!(Slider::Fov.denormalize(0.3), 54.0);
        assert_eq!(Slider::Fov.denormalize(0.306), 54.0);
        assert_eq!(Slider::Fov.denormalize(0.307), 55.0);
        assert_eq!(Slider::Fov.denormalize(-2.0), 30.0);
    }

    #[test]
    fn sensitivity_maps_like_vanilla() {
        let mut options = GameOptions::default();
        assert_eq!(options.label(Slider::Sensitivity), "Sensitivity: 100%");
        options.set(Slider::Sensitivity, 0.0);
        assert_eq!(options.label(Slider::Sensitivity), "Sensitivity: *yawn*");
        options.set(Slider::Sensitivity, 1.0);
        assert_eq!(
            options.label(Slider::Sensitivity),
            "Sensitivity: HYPERSPEED!!!"
        );
        options.set(Slider::Sensitivity, 0.333);
        assert_eq!(options.label(Slider::Sensitivity), "Sensitivity: 66%");
        let mut player = mako_physics::Player::new(0.0, 64.0, 0.0, 0.0, 0.0);
        player.sensitivity = 0.5;
        player.turn(10.0, 0.0);
        assert_eq!(player.yaw, 1.5);
        player.sensitivity = 0.0;
        player.turn(10.0, 0.0);
        assert!((player.yaw - 1.5 - 0.096).abs() < 1e-5);
    }

    #[test]
    fn invert_mouse_flips_only_the_vertical_axis() {
        let mut options = GameOptions::default();
        assert_eq!(options.mouse_delta((3.0, 4.0)), (3.0, -4.0));
        options.invert_mouse = true;
        assert_eq!(options.mouse_delta((3.0, 4.0)), (3.0, 4.0));
    }

    #[test]
    fn max_fps_maps_like_vanilla() {
        let mut options = GameOptions::default();
        assert_eq!(options.label(Slider::MaxFps), "Max Framerate: 120 fps");
        assert_eq!(options.fps_limit(), Some(120));
        options.set(Slider::MaxFps, Slider::MaxFps.denormalize(1.0));
        assert_eq!(options.label(Slider::MaxFps), "Max Framerate: Unlimited");
        assert_eq!(options.fps_limit(), None);
        options.set(Slider::MaxFps, Slider::MaxFps.denormalize(0.0));
        assert_eq!(options.fps_limit(), Some(10));
        assert_eq!(Slider::MaxFps.denormalize(0.5), 140.0);
        assert_eq!(Slider::MaxFps.denormalize(0.51), 140.0);
        options.set(Slider::MaxFps, 133.0);
        assert_eq!(options.max_fps, 130);
    }

    #[test]
    fn render_distance_gamma_and_toggles_label_like_vanilla() {
        let mut options = GameOptions::default();
        assert_eq!(
            options.label(Slider::RenderDistance),
            "Render Distance: 12 chunks"
        );
        assert_eq!(Slider::RenderDistance.normalize(12.0), 1.0 / 3.0);
        options.set(
            Slider::RenderDistance,
            Slider::RenderDistance.denormalize(1.0),
        );
        assert_eq!(options.render_distance, 32);
        options.set(
            Slider::RenderDistance,
            Slider::RenderDistance.denormalize(0.0),
        );
        assert_eq!(options.render_distance, 2);
        assert_eq!(options.label(Slider::Gamma), "Brightness: Moody");
        options.set(Slider::Gamma, 0.5);
        assert_eq!(options.label(Slider::Gamma), "Brightness: +50%");
        options.set(Slider::Gamma, 1.0);
        assert_eq!(options.label(Slider::Gamma), "Brightness: Bright");
        assert_eq!(options.gui_scale_label(), "GUI Scale: Auto");
        for name in ["Small", "Normal", "Large", "Auto"] {
            options.cycle_gui_scale();
            assert_eq!(options.gui_scale_label(), format!("GUI Scale: {name}"));
        }
        assert_eq!(options.vsync_label(), "Use VSync: ON");
        assert_eq!(options.fullscreen_label(), "Fullscreen: OFF");
        assert_eq!(options.invert_label(), "Invert Mouse: OFF");
    }
}

#[cfg(test)]
mod resource_pack_tests {
    use super::GameOptions;

    #[test]
    fn resource_pack_order_and_special_characters_survive_save() {
        let configured = GameOptions::parse(r#"resourcePacks:["A: ZIP.zip","Another Pack"]"#);
        assert_eq!(configured.resource_packs, ["A: ZIP.zip", "Another Pack"]);
        assert_eq!(
            GameOptions::parse(&configured.to_text()).resource_packs,
            configured.resource_packs
        );
        assert!(
            GameOptions::parse("resourcePacks:no")
                .resource_packs
                .is_empty()
        );
    }
}
