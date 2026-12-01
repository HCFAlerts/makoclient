// SPDX-License-Identifier: MIT OR Apache-2.0

//! The values that cross between a mod and the launcher, as plain Rust types. They mirror `wit/*.wit`.

use std::fmt;

/// A colour as `0xRRGGBBAA`. Example: `0xffffffff` is opaque white.
pub type Color = u32;

/// A size in HUD pixels. Example: `Size { width: 80, height: 10 }`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Size {
    /// Example: `80`.
    pub width: u32,
    /// Example: `10`.
    pub height: u32,
}

/// A keyboard key (USB HID usage id) or a mouse button. Example: `Button::Key(4)` is A, `Button::Mouse(0)` is left
/// click.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Button {
    /// A USB HID keyboard usage id (usage page 0x07). Example: `Key(44)` is Space.
    Key(u16),
    /// 0 left, 1 right, 2 middle, 3 and up side buttons. Example: `Mouse(1)`.
    Mouse(u8),
}

impl fmt::Display for Button {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Button::Key(k) => write!(f, "key {k}"),
            Button::Mouse(m) => write!(f, "mouse {m}"),
        }
    }
}

/// Something the launcher tells a mod with [`Mod::on_event`](crate::Mod::on_event). Example: `Event::WorldJoined`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Event {
    /// One of the mod's key binds went down. The id is [`Bind::id`]. Needs `input`.
    BindPressed(u32),
    /// One of the mod's key binds went up. Needs `input`.
    BindReleased(u32),
    /// The player pressed a key or mouse button. Needs `input`.
    ButtonPressed(Button),
    /// The player released a key or mouse button. Needs `input`.
    ButtonReleased(Button),
    /// The player resized the mod's HUD area. Needs `hud`.
    AreaResized(Size),
    /// The player joined a world or a server. Every mod gets it.
    WorldJoined,
    /// The player left the world or the server. Every mod gets it.
    WorldLeft,
}

impl fmt::Display for Event {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Event::BindPressed(id) => write!(f, "bind-pressed {id}"),
            Event::BindReleased(id) => write!(f, "bind-released {id}"),
            Event::ButtonPressed(b) => write!(f, "button-pressed {b}"),
            Event::ButtonReleased(b) => write!(f, "button-released {b}"),
            Event::AreaResized(s) => write!(f, "area-resized {} {}", s.width, s.height),
            Event::WorldJoined => f.write_str("world-joined"),
            Event::WorldLeft => f.write_str("world-left"),
        }
    }
}

/// A key bind a mod added in `init`. The launcher shows it in its settings and sends
/// [`Event::BindPressed`]`(id)` when the player presses it. Example: `Bind { id: 0, name: "toggle", .. }`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Bind {
    /// The id the mod got back, counting from 0.
    pub id: u32,
    /// 1 to 32 characters of `a-z`, `0-9` and `-`. Example: `"toggle"`.
    pub name: String,
    /// 1 to 64 characters, for the settings screen. Example: `"Show or hide"`.
    pub label: String,
    /// The button the mod suggests, if any. Example: `Some(Button::Key(11))`.
    pub default_button: Option<Button>,
}

/// Why `input.register-bind` failed. Mirrors `bind-error` in `wit/input.wit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BindError {
    /// The name is not 1 to 32 characters of `a-z`, `0-9` and `-`.
    InvalidName,
    /// The label is empty or longer than 64 characters.
    InvalidLabel,
    /// The mod already has a bind with this name.
    Duplicate,
    /// The mod already has 16 binds.
    TooMany,
    /// Binds can only be added during `init`.
    NotInInit,
}

/// Why `config.set` failed. Mirrors `config-error` in `wit/config.wit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConfigError {
    /// The key is not 1 to 64 characters of `a-z`, `0-9`, `-`, `_` and `.`.
    InvalidKey,
    /// The value is longer than 4096 bytes.
    TooLarge,
    /// The mod already keeps 256 keys or 64 KiB.
    Full,
}

/// Clicks in the last second. Example: `Clicks { left: 9, right: 2 }`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Clicks {
    /// Example: `9`.
    pub left: u32,
    /// Example: `2`.
    pub right: u32,
}

/// An armour slot. Example: `ArmorSlot::Head`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ArmorSlot {
    Head,
    Chest,
    Legs,
    Feet,
}

/// Durability of an item. Example: `Durability { left: 300, max: 363 }`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Durability {
    /// Example: `300`.
    pub left: u32,
    /// Example: `363`.
    pub max: u32,
}

/// One worn armour piece. Example: a diamond helmet in [`ArmorSlot::Head`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ArmorPiece {
    /// Example: `ArmorSlot::Head`.
    pub slot: ArmorSlot,
    /// The namespaced item id. Example: `"minecraft:diamond_helmet"`.
    pub item: String,
    /// `None` for items without durability.
    pub durability: Option<Durability>,
}

/// One active potion effect. Example: Speed II with 600 ticks left.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Effect {
    /// The namespaced effect id. Example: `"minecraft:speed"`.
    pub id: String,
    /// The level as players count it, starting at 1. Example: `2` for Speed II.
    pub level: u8,
    /// Game ticks left; `None` for an effect without an end. Example: `Some(600)`.
    pub ticks_left: Option<u32>,
}

/// A position in blocks. Example: `Vec3 { x: 12.5, y: 64.0, z: -30.25 }`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// Where the player looks, in degrees. Yaw from 0 up to 360 (0 south, 90 west); pitch from -90 (up) to 90 (down).
/// Example: `Rotation { yaw: 90.0, pitch: -10.0 }`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rotation {
    pub yaw: f32,
    pub pitch: f32,
}

/// Health in half hearts. Example: `HealthBar { current: 17.5, max: 20.0, absorption: 4.0 }`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HealthBar {
    /// From 0 to `max`. Example: `17.5`.
    pub current: f32,
    /// Example: `20.0`.
    pub max: f32,
    /// The extra (yellow) hearts, in half hearts. Example: `4.0`.
    pub absorption: f32,
}

/// The food bar. Example: `FoodBar { level: 18, saturation: 5.0 }`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FoodBar {
    /// From 0 to 20. Example: `18`.
    pub level: u32,
    /// From 0 to `level`. Example: `5.0`.
    pub saturation: f32,
}

/// Experience. Example: `ExperienceBar { level: 30, progress: 0.5 }`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ExperienceBar {
    /// Example: `30`.
    pub level: u32,
    /// From 0 up to, but not including, 1. Example: `0.5`.
    pub progress: f32,
}

/// A stack of items. Example: `ItemStack { item: "minecraft:bow".into(), count: 1, durability: None }`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ItemStack {
    /// The namespaced item id. Example: `"minecraft:bow"`.
    pub item: String,
    /// From 1. Example: `1`.
    pub count: u32,
    /// `None` for items without durability.
    pub durability: Option<Durability>,
}

/// A permission a mod declares in `manifest.json`. Each unlocks one interface.
/// Example: `Permission::parse("player_state")` is `Some(Permission::PlayerState)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Permission {
    /// `hud`: draw in the mod's own HUD area.
    Hud,
    /// `input`: the player's own keys and mouse, and the mod's own key binds.
    Input,
    /// `player_state`: the player's own FPS, clicks, armour, effects, position, facing, health, food, experience,
    /// held item and item counts.
    PlayerState,
    /// `config`: the mod's own settings.
    Config,
}

impl Permission {
    /// Every permission of `peakstone:mods@1.0.0`, in manifest order.
    pub const ALL: [Permission; 4] = [
        Permission::Hud,
        Permission::Input,
        Permission::PlayerState,
        Permission::Config,
    ];

    /// The manifest id. Example: `Permission::PlayerState.id()` is `"player_state"`.
    pub fn id(self) -> &'static str {
        match self {
            Permission::Hud => "hud",
            Permission::Input => "input",
            Permission::PlayerState => "player_state",
            Permission::Config => "config",
        }
    }

    /// The WIT interface it unlocks. Example: `Permission::PlayerState.interface()` is `"player-state"`.
    pub fn interface(self) -> &'static str {
        match self {
            Permission::Hud => "hud",
            Permission::Input => "input",
            Permission::PlayerState => "player-state",
            Permission::Config => "config",
        }
    }

    /// Reads a manifest id. Example: `Permission::parse("hud")` is `Some(Permission::Hud)`.
    pub fn parse(id: &str) -> Option<Permission> {
        Permission::ALL.into_iter().find(|p| p.id() == id)
    }

    /// The permission behind a WIT interface. Example: `Permission::of_interface("player-state")`.
    pub fn of_interface(interface: &str) -> Option<Permission> {
        Permission::ALL
            .into_iter()
            .find(|p| p.interface() == interface)
    }
}

impl fmt::Display for Permission {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}
