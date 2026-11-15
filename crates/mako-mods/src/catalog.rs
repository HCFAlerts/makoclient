use crate::KeyBind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    PvpHud,
    Performance,
    Visual,
}

impl Category {
    pub const ALL: [Self; 3] = [Self::PvpHud, Self::Performance, Self::Visual];

    pub fn name(self) -> &'static str {
        match self {
            Self::PvpHud => "PvP HUD",
            Self::Performance => "Performance",
            Self::Visual => "Visual",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SettingKind {
    Toggle {
        default: bool,
    },
    Range {
        min: f32,
        max: f32,
        step: f32,
        default: f32,
    },
    Choice {
        options: &'static [&'static str],
        default: usize,
    },
    Key {
        default: KeyBind,
    },
    Color {
        default: u32,
        alpha: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SettingDef {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: SettingKind,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub category: Category,
    pub new: bool,
    pub hud: Option<(f32, f32)>,
    pub settings: &'static [SettingDef],
}

impl ModInfo {
    pub fn setting(&self, key: &str) -> Option<(usize, &'static SettingDef)> {
        self.settings.iter().enumerate().find(|(_, s)| s.key == key)
    }
}

const fn toggle(key: &'static str, label: &'static str, default: bool) -> SettingDef {
    SettingDef {
        key,
        label,
        kind: SettingKind::Toggle { default },
    }
}

const fn color(key: &'static str, label: &'static str, default: u32, alpha: bool) -> SettingDef {
    SettingDef {
        key,
        label,
        kind: SettingKind::Color { default, alpha },
    }
}

const fn key(label: &'static str, default: i32) -> SettingDef {
    SettingDef {
        key: "key",
        label,
        kind: SettingKind::Key {
            default: KeyBind::single(default),
        },
    }
}

const BACKGROUND: SettingDef = toggle("background", "Background", true);
const NO_BACKGROUND: SettingDef = toggle("background", "Background", false);
const BLUR: SettingDef = toggle("blur", "Blur behind", false);
const BACKGROUND_COLOR: SettingDef =
    color("background_color", "Background color", 0x0f121799, true);
const TEXT_COLOR: SettingDef = color("text_color", "Text color", 0xffffffff, false);
const BORDER: SettingDef = toggle("border", "Border", false);
const BORDER_COLOR: SettingDef = color("border_color", "Border color", 0xffffff66, true);
const MATCH_THEME: SettingDef = toggle("match_theme", "Match theme", false);

pub const STYLE_KEYS: &[&str] = &[
    "background",
    "blur",
    "background_color",
    "text_color",
    "border",
    "border_color",
    "match_theme",
];

pub const FREELOOK_MODES: &[&str] = &["Hold", "Toggle", "Snap"];
pub const COUNTER_ITEMS: &[&str] = &[
    "Arrows",
    "Golden apples",
    "Ender pearls",
    "Potions",
    "Snowballs",
];

pub const BUILTIN: &[ModInfo] = &[
    ModInfo {
        id: crate::KEYSTROKES,
        name: "Keystrokes",
        description: "Shows your movement keys and mouse buttons.",
        category: Category::PvpHud,
        new: false,
        hud: Some((1.0, 0.0)),
        settings: &[
            toggle("mouse", "Show mouse buttons", true),
            toggle("space", "Show space bar", true),
            toggle("mouse_cps", "Show CPS on mouse buttons", false),
            BACKGROUND,
            BLUR,
            BACKGROUND_COLOR,
            TEXT_COLOR,
            BORDER,
            BORDER_COLOR,
            MATCH_THEME,
        ],
    },
    ModInfo {
        id: crate::CPS,
        name: "CPS",
        description: "Shows your clicks per second.",
        category: Category::PvpHud,
        new: false,
        hud: Some((0.0, 0.072)),
        settings: &[
            toggle("right", "Show right clicks", true),
            BACKGROUND,
            BLUR,
            BACKGROUND_COLOR,
            TEXT_COLOR,
            BORDER,
            BORDER_COLOR,
            MATCH_THEME,
        ],
    },
    ModInfo {
        id: crate::FPS,
        name: "FPS",
        description: "Shows your frames per second.",
        category: Category::PvpHud,
        new: false,
        hud: Some((0.0, 0.0)),
        settings: &[
            BACKGROUND,
            BLUR,
            BACKGROUND_COLOR,
            TEXT_COLOR,
            BORDER,
            BORDER_COLOR,
            MATCH_THEME,
        ],
    },
    ModInfo {
        id: crate::ARMOR_STATUS,
        name: "Armor status",
        description: "Shows your armor and its durability.",
        category: Category::PvpHud,
        new: false,
        hud: Some((1.0, 0.92)),
        settings: &[
            toggle("durability", "Show durability", true),
            toggle("held", "Show held item", true),
            NO_BACKGROUND,
            BLUR,
            BACKGROUND_COLOR,
            TEXT_COLOR,
            BORDER,
            BORDER_COLOR,
            MATCH_THEME,
        ],
    },
    ModInfo {
        id: crate::POTION_STATUS,
        name: "Potion status",
        description: "Shows active potion effects and their time left.",
        category: Category::PvpHud,
        new: false,
        hud: Some((0.0, 0.7)),
        settings: &[
            toggle("icons", "Show icons", true),
            NO_BACKGROUND,
            BLUR,
            BACKGROUND_COLOR,
            TEXT_COLOR,
            BORDER,
            BORDER_COLOR,
            MATCH_THEME,
        ],
    },
    ModInfo {
        id: crate::COORDINATES,
        name: "Coordinates",
        description: "Shows your position and facing direction.",
        category: Category::PvpHud,
        new: false,
        hud: Some((0.0, 0.25)),
        settings: &[
            toggle("facing", "Show facing", true),
            BACKGROUND,
            BLUR,
            BACKGROUND_COLOR,
            TEXT_COLOR,
            BORDER,
            BORDER_COLOR,
            MATCH_THEME,
        ],
    },
    ModInfo {
        id: crate::TOGGLE_SPRINT,
        name: "Toggle sprint",
        description: "Press sprint once to keep sprinting.",
        category: Category::PvpHud,
        new: false,
        hud: Some((0.0, 0.4825)),
        settings: &[
            toggle("status", "Show status text", true),
            NO_BACKGROUND,
            BLUR,
            BACKGROUND_COLOR,
            TEXT_COLOR,
            BORDER,
            BORDER_COLOR,
            MATCH_THEME,
        ],
    },
    ModInfo {
        id: crate::FREELOOK,
        name: "Freelook",
        description: "Look around without turning your player.",
        category: Category::Visual,
        new: true,
        hud: None,
        settings: &[
            SettingDef {
                key: "mode",
                label: "Key mode",
                kind: SettingKind::Choice {
                    options: FREELOOK_MODES,
                    default: 0,
                },
            },
            key("Key", crate::keys::LEFT_ALT),
            toggle("third_person", "Third person view", true),
        ],
    },
    ModInfo {
        id: crate::PING,
        name: "Ping",
        description: "Shows your server-reported latency.",
        category: Category::PvpHud,
        new: true,
        hud: Some((0.0, 0.1441)),
        settings: &[
            toggle("label", "Show ping label", false),
            toggle("latency_colors", "Color by latency", false),
            toggle("hide_unavailable", "Hide when unavailable", false),
            BACKGROUND,
            BLUR,
            BACKGROUND_COLOR,
            TEXT_COLOR,
            BORDER,
            BORDER_COLOR,
            MATCH_THEME,
        ],
    },
    ModInfo {
        id: crate::DIRECTION,
        name: "Direction",
        description: "Shows your heading as a direction, compass point or degrees.",
        category: Category::PvpHud,
        new: true,
        hud: Some((0.0, 0.4234)),
        settings: &[
            SettingDef {
                key: "format",
                label: "Display",
                kind: SettingKind::Choice {
                    options: &["Name + axis", "Compass", "Degrees"],
                    default: 0,
                },
            },
            BACKGROUND,
            BLUR,
            BACKGROUND_COLOR,
            TEXT_COLOR,
            BORDER,
            BORDER_COLOR,
            MATCH_THEME,
        ],
    },
    ModInfo {
        id: crate::CUSTOM_CROSSHAIR,
        name: "Custom crosshair",
        description: "Customize the aiming mark at the center of your screen.",
        category: Category::Visual,
        new: true,
        hud: None,
        settings: &[
            SettingDef {
                key: "shape",
                label: "Shape",
                kind: SettingKind::Choice {
                    options: &["Cross", "Gapped cross", "Dot"],
                    default: 0,
                },
            },
            SettingDef {
                key: "size",
                label: "Size",
                kind: SettingKind::Range {
                    min: 2.0,
                    max: 10.0,
                    step: 1.0,
                    default: 5.0,
                },
            },
            SettingDef {
                key: "color",
                label: "Color",
                kind: SettingKind::Choice {
                    options: &["White", "Red", "Green", "Cyan", "Yellow"],
                    default: 0,
                },
            },
            SettingDef {
                key: "thickness",
                label: "Line thickness",
                kind: SettingKind::Range {
                    min: 1.0,
                    max: 3.0,
                    step: 0.5,
                    default: 1.0,
                },
            },
            SettingDef {
                key: "gap",
                label: "Center gap",
                kind: SettingKind::Range {
                    min: 1.0,
                    max: 5.0,
                    step: 0.5,
                    default: 1.0,
                },
            },
            toggle("outline", "Black outline", false),
        ],
    },
    ModInfo {
        id: crate::ZOOM,
        name: "Zoom",
        description: "Magnifies your view while you hold the zoom key.",
        category: Category::Visual,
        new: true,
        hud: None,
        settings: &[
            key("Zoom key", crate::keys::KEY_C),
            SettingDef {
                key: "fov_percent",
                label: "Starting field of view",
                kind: SettingKind::Range {
                    min: 10.0,
                    max: 75.0,
                    step: 5.0,
                    default: crate::zoom::DEFAULT_FOV_PERCENT,
                },
            },
            toggle("scroll", "Scroll to adjust", true),
            toggle("smooth", "Smooth transition", true),
        ],
    },
    ModInfo {
        id: crate::ITEM_COUNTER,
        name: "Item counter",
        description: "Counts one item across your inventory and hotbar.",
        category: Category::PvpHud,
        new: true,
        hud: Some((1.0, 0.3364)),
        settings: &[
            SettingDef {
                key: "item",
                label: "Item",
                kind: SettingKind::Choice {
                    options: COUNTER_ITEMS,
                    default: 0,
                },
            },
            BACKGROUND,
            BLUR,
            BACKGROUND_COLOR,
            TEXT_COLOR,
            BORDER,
            BORDER_COLOR,
            MATCH_THEME,
        ],
    },
    ModInfo {
        id: crate::PLAYTIME,
        name: "Playtime",
        description: "Shows how long you have been in this session.",
        category: Category::PvpHud,
        new: true,
        hud: Some((1.0, 0.4324)),
        settings: &[
            BACKGROUND,
            BLUR,
            BACKGROUND_COLOR,
            TEXT_COLOR,
            BORDER,
            BORDER_COLOR,
            MATCH_THEME,
        ],
    },
    ModInfo {
        id: crate::COMBO,
        name: "Combo counter",
        description: "Counts your hits on players in a row without taking damage.",
        category: Category::PvpHud,
        new: true,
        hud: Some((0.5, 0.0)),
        settings: &[
            toggle("hide_zero", "Hide at 0", false),
            BACKGROUND,
            BLUR,
            BACKGROUND_COLOR,
            TEXT_COLOR,
            BORDER,
            BORDER_COLOR,
            MATCH_THEME,
        ],
    },
    ModInfo {
        id: crate::HEALTH_INDICATOR,
        name: "Health indicator",
        description: "Shows the health of other players under their name tag and above mobs.",
        category: Category::PvpHud,
        new: true,
        hud: None,
        settings: &[
            SettingDef {
                key: "display",
                label: "Display",
                kind: SettingKind::Choice {
                    options: &["Hearts", "Number"],
                    default: 0,
                },
            },
            toggle("players", "Show on players", true),
            toggle("mobs", "Show above mobs", true),
        ],
    },
    ModInfo {
        id: crate::COOLDOWNS,
        name: "Cooldowns",
        description: "Shows a timer after you throw an ender pearl or eat a golden apple.",
        category: Category::PvpHud,
        new: true,
        hud: Some((0.5, 0.25)),
        settings: &[
            SettingDef {
                key: "pearl_seconds",
                label: "Ender pearl timer (0 = off)",
                kind: SettingKind::Range {
                    min: 0.0,
                    max: 60.0,
                    step: 1.0,
                    default: 15.0,
                },
            },
            SettingDef {
                key: "apple_seconds",
                label: "Golden apple timer (0 = off)",
                kind: SettingKind::Range {
                    min: 0.0,
                    max: 60.0,
                    step: 1.0,
                    default: 0.0,
                },
            },
            BACKGROUND,
            BLUR,
            BACKGROUND_COLOR,
            TEXT_COLOR,
            BORDER,
            BORDER_COLOR,
            MATCH_THEME,
        ],
    },
    ModInfo {
        id: crate::CLOCK,
        name: "Clock",
        description: "Shows the local time.",
        category: Category::PvpHud,
        new: true,
        hud: Some((0.5, 0.1)),
        settings: &[
            SettingDef {
                key: "format",
                label: "Time format",
                kind: SettingKind::Choice {
                    options: &["24-hour", "12-hour"],
                    default: 0,
                },
            },
            toggle("seconds", "Show seconds", false),
            BACKGROUND,
            BLUR,
            BACKGROUND_COLOR,
            TEXT_COLOR,
            BORDER,
            BORDER_COLOR,
            MATCH_THEME,
        ],
    },
    ModInfo {
        id: crate::SERVER_ADDRESS,
        name: "Server address",
        description: "Shows the address of the server you joined.",
        category: Category::PvpHud,
        new: true,
        hud: Some((0.0, 0.93)),
        settings: &[
            toggle("singleplayer", "Show Singleplayer", false),
            BACKGROUND,
            BLUR,
            BACKGROUND_COLOR,
            TEXT_COLOR,
            BORDER,
            BORDER_COLOR,
            MATCH_THEME,
        ],
    },
    ModInfo {
        id: crate::MEMORY,
        name: "Memory",
        description: "Shows how much memory the game process uses.",
        category: Category::Performance,
        new: true,
        hud: Some((1.0, 0.5)),
        settings: &[
            BACKGROUND,
            BLUR,
            BACKGROUND_COLOR,
            TEXT_COLOR,
            BORDER,
            BORDER_COLOR,
            MATCH_THEME,
        ],
    },
    ModInfo {
        id: crate::TOGGLE_SNEAK,
        name: "Toggle sneak",
        description: "Press sneak once to keep sneaking.",
        category: Category::PvpHud,
        new: true,
        hud: Some((0.0, 0.5375)),
        settings: &[
            toggle("status", "Show status text", true),
            NO_BACKGROUND,
            BLUR,
            BACKGROUND_COLOR,
            TEXT_COLOR,
            BORDER,
            BORDER_COLOR,
            MATCH_THEME,
        ],
    },
    ModInfo {
        id: crate::HURT_CAM,
        name: "Hurt cam",
        description: "Scales the camera tilt when you take damage.",
        category: Category::Visual,
        new: true,
        hud: None,
        settings: &[SettingDef {
            key: "strength",
            label: "Tilt strength",
            kind: SettingKind::Range {
                min: 0.0,
                max: 100.0,
                step: 5.0,
                default: 100.0,
            },
        }],
    },
    ModInfo {
        id: crate::BLOCK_OUTLINE,
        name: "Block outline",
        description: "Changes the colour, thickness and fill of the block selection outline.",
        category: Category::Visual,
        new: true,
        hud: None,
        settings: &[
            color("color", "Outline color", 0x00000066, true),
            SettingDef {
                key: "thickness",
                label: "Line thickness",
                kind: SettingKind::Range {
                    min: 1.0,
                    max: 5.0,
                    step: 0.5,
                    default: 2.0,
                },
            },
            toggle("fill", "Fill selected faces", false),
            color("fill_color", "Fill color", 0xffffff33, true),
        ],
    },
    ModInfo {
        id: crate::FOV_CHANGER,
        name: "FOV changer",
        description: "Stops sprinting and speed effects from changing your field of view.",
        category: Category::Visual,
        new: true,
        hud: None,
        settings: &[
            toggle("no_sprint", "Hide sprint FOV change", true),
            toggle("no_effects", "Hide speed and slowness FOV change", true),
        ],
    },
    ModInfo {
        id: crate::HIT_COLOUR,
        name: "Hit colour",
        description: "Changes the colour and strength of the red flash on hurt entities.",
        category: Category::Visual,
        new: true,
        hud: None,
        settings: &[
            color("color", "Flash color", 0xff0000ff, false),
            SettingDef {
                key: "strength",
                label: "Flash strength",
                kind: SettingKind::Range {
                    min: 0.0,
                    max: 100.0,
                    step: 5.0,
                    default: 30.0,
                },
            },
        ],
    },
    ModInfo {
        id: crate::NICK_HIDER,
        name: "Nick hider",
        description: "Replaces your own name with a custom text on your screen. Servers never see it.",
        category: Category::Visual,
        new: true,
        hud: None,
        settings: &[toggle("skin", "Hide skin (show Steve or Alex)", false)],
    },
    ModInfo {
        id: crate::GLINT_COLOR,
        name: "Glint color",
        description: "Changes the color of the enchantment glint.",
        category: Category::Visual,
        new: true,
        hud: None,
        settings: &[
            color("color", "Color", crate::glint::DEFAULT_COLOR, false),
            SettingDef {
                key: "strength",
                label: "Strength",
                kind: SettingKind::Range {
                    min: 20.0,
                    max: 200.0,
                    step: 10.0,
                    default: crate::glint::DEFAULT_STRENGTH,
                },
            },
            toggle("shiny_potions", "Shiny potions", false),
        ],
    },
    ModInfo {
        id: crate::MOTION_BLUR,
        name: "Motion blur",
        description: "Blends each frame of the world with the one before it.",
        category: Category::Visual,
        new: true,
        hud: None,
        settings: &[SettingDef {
            key: "strength",
            label: "Strength",
            kind: SettingKind::Range {
                min: crate::motion_blur::MIN_STRENGTH,
                max: crate::motion_blur::MAX_STRENGTH,
                step: 1.0,
                default: crate::motion_blur::DEFAULT_STRENGTH,
            },
        }],
    },
    ModInfo {
        id: crate::FULLBRIGHT,
        name: "Fullbright",
        description: "Lights up dark caves and nights so you can see everything.",
        category: Category::Visual,
        new: true,
        hud: None,
        settings: &[
            SettingDef {
                key: "brightness",
                label: "Brightness",
                kind: SettingKind::Range {
                    min: 10.0,
                    max: 100.0,
                    step: 5.0,
                    default: 100.0,
                },
            },
            SettingDef {
                key: "key",
                label: "Toggle key",
                kind: SettingKind::Key {
                    default: KeyBind::NONE,
                },
            },
        ],
    },
    ModInfo {
        id: crate::OLD_ANIMATIONS,
        name: "1.7 animations",
        description: "Brings back the 1.7 look of blocking, held items and eating. Drawing only.",
        category: Category::Visual,
        new: true,
        hud: None,
        settings: &[
            toggle("block_hit", "Swing while blocking", true),
            toggle(
                "first_person_items",
                "1.7 item positions (first person)",
                true,
            ),
            toggle("third_person_item", "1.7 held item (third person)", true),
            toggle("armour_tint", "Red armor when hurt", false),
            toggle("eating", "1.7 eating and drinking", true),
        ],
    },
];

pub fn find(id: &str) -> Option<&'static ModInfo> {
    BUILTIN.iter().find(|m| m.id == id)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn ids_and_setting_keys_are_unique_and_well_formed() {
        let ids: HashSet<_> = BUILTIN.iter().map(|m| m.id).collect();
        assert_eq!(ids.len(), BUILTIN.len());
        for info in BUILTIN {
            assert!(crate::control::valid_id(info.id), "{}", info.id);
            let keys: HashSet<_> = info.settings.iter().map(|s| s.key).collect();
            assert_eq!(keys.len(), info.settings.len(), "{}", info.id);
            for setting in info.settings {
                match setting.kind {
                    SettingKind::Choice { options, default } => assert!(default < options.len()),
                    SettingKind::Range {
                        min,
                        max,
                        default,
                        step,
                    } => assert!(min < max && (min..=max).contains(&default) && step > 0.0),
                    SettingKind::Toggle { .. } => {}
                    SettingKind::Key { default } => {
                        assert!(default.codes().all(crate::keys::valid_code))
                    }
                    SettingKind::Color { default, alpha } => {
                        assert!(alpha || default & 0xff == 0xff)
                    }
                }
            }
            if info.hud.is_some() {
                for style in STYLE_KEYS {
                    assert!(info.setting(style).is_some(), "{} {style}", info.id);
                }
            }
            if let Some((x, y)) = info.hud {
                assert!((0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y));
            }
        }
        assert_eq!(
            find(crate::FREELOOK).map(|m| m.category),
            Some(Category::Visual)
        );
        assert!(find("reach").is_none());
    }
}
