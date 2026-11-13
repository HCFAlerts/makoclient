mod catalog;
mod clicks;
mod config;
pub mod control;
mod freelook;
mod sprint;

pub use catalog::{
    BUILTIN, Category, FREELOOK_KEYS, FREELOOK_MODES, ModInfo, SettingDef, SettingKind, find,
};
pub use clicks::ClickRate;
pub use config::{ConfigError, MAX_CONFIG_BYTES, ModConfig, Placement, SettingValue};
pub use control::{ControlError, ServerPolicy};
pub use freelook::FreeLook;
pub use sprint::SprintToggle;

pub const KEYSTROKES: &str = "keystrokes";
pub const CPS: &str = "cps";
pub const FPS: &str = "fps";
pub const PING: &str = "ping";
pub const DIRECTION: &str = "direction";
pub const ARMOR_STATUS: &str = "armor_status";
pub const POTION_STATUS: &str = "potion_status";
pub const COORDINATES: &str = "coordinates";
pub const TOGGLE_SPRINT: &str = "toggle_sprint";
pub const FREELOOK: &str = "freelook";
pub const CUSTOM_CROSSHAIR: &str = "custom_crosshair";
