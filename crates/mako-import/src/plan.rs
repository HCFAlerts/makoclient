use mako_mods::{ModConfig, Placement, SettingValue, format_color};
use serde::Serialize;

use crate::merge::{option_value, same_value};
use crate::report::{Client, ImportReport, Unmapped};

const CONTROL_OPTIONS: &[&str] = &["mouseSensitivity", "invertYMouse"];

const LABELS: &[(&str, &str)] = &[
    ("fov", "FOV"),
    ("renderDistance", "Render distance"),
    ("maxFps", "Max framerate"),
    ("guiScale", "GUI scale"),
    ("mipmapLevels", "Mipmap levels"),
    ("particles", "Particles"),
    ("gamma", "Brightness"),
    ("mouseSensitivity", "Mouse sensitivity"),
    ("invertYMouse", "Invert mouse"),
    ("enableVsync", "VSync"),
    ("fullscreen", "Fullscreen"),
    ("fancyGraphics", "Graphics"),
    ("bobView", "View bobbing"),
    ("entityShadows", "Entity shadows"),
    ("ao", "Smooth lighting"),
    ("renderClouds", "Clouds"),
    ("lang", "Language"),
    ("chatVisibility", "Chat"),
    ("chatOpacity", "Chat opacity"),
    ("chatScale", "Chat scale"),
    ("chatWidth", "Chat width"),
    ("chatHeightFocused", "Chat height (open)"),
    ("chatHeightUnfocused", "Chat height (closed)"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    Video,
    Controls,
    Mods,
    Hud,
}

impl Group {
    pub const ALL: [Self; 4] = [Self::Video, Self::Controls, Self::Mods, Self::Hud];
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ItemValue {
    Text { text: String },
    Switch { on: bool },
    Number { number: f32 },
    Choice { index: usize },
    Key { codes: Vec<i32> },
    Color { rgba: String },
    Placement { x: f32, y: f32, scale: f32 },
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Action {
    Option {
        key: String,
        value: String,
    },
    Enable {
        id: &'static str,
        on: bool,
    },
    Setting {
        id: &'static str,
        key: &'static str,
        value: SettingValue,
    },
    Place {
        id: &'static str,
        placement: Placement,
    },
}

impl Action {
    pub(crate) fn apply(&self, config: &mut ModConfig) {
        match self {
            Self::Option { .. } => {}
            Self::Enable { id, on } => config.set_enabled(id, *on),
            Self::Setting { id, key, value } => {
                config.set_value(id, key, *value);
            }
            Self::Place { id, placement } => config.set_placement(id, Some(*placement)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlanItem {
    pub id: String,
    pub group: Group,
    pub label: String,
    pub current: Option<ItemValue>,
    pub imported: ItemValue,
    pub selected: bool,
    pub unchanged: bool,
    pub best_effort: bool,
    #[serde(skip)]
    pub(crate) action: Action,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlanGroup {
    pub group: Group,
    pub items: Vec<PlanItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ImportPlan {
    pub source: Client,
    pub label: &'static str,
    pub profile: Option<String>,
    pub minecraft_version: Option<String>,
    pub groups: Vec<PlanGroup>,
    pub unmapped: Vec<Unmapped>,
}

impl ImportPlan {
    pub fn items(&self) -> impl Iterator<Item = &PlanItem> {
        self.groups.iter().flat_map(|group| group.items.iter())
    }

    pub fn item(&self, id: &str) -> Option<&PlanItem> {
        self.items().find(|item| item.id == id)
    }

    pub fn set_selected(&mut self, id: &str, selected: bool) -> bool {
        match self
            .groups
            .iter_mut()
            .flat_map(|group| group.items.iter_mut())
            .find(|item| item.id == id)
        {
            Some(item) => {
                item.selected = selected;
                true
            }
            None => false,
        }
    }

    pub fn select_only<S: AsRef<str>>(&mut self, ids: &[S]) {
        for item in self
            .groups
            .iter_mut()
            .flat_map(|group| group.items.iter_mut())
        {
            item.selected = ids.iter().any(|id| id.as_ref() == item.id);
        }
    }

    pub fn pending(&self) -> impl Iterator<Item = &PlanItem> {
        self.items().filter(|item| item.selected && !item.unchanged)
    }
}

fn label_for(key: &str) -> String {
    LABELS
        .iter()
        .find(|(name, _)| *name == key)
        .map_or_else(|| key.to_string(), |(_, label)| (*label).to_string())
}

fn option_item_value(key: &str, value: &str) -> ItemValue {
    match value.trim().parse::<i32>() {
        Ok(code) if key.starts_with("key_") => ItemValue::Key {
            codes: if code == 0 { Vec::new() } else { vec![code] },
        },
        _ => ItemValue::Text {
            text: value.trim().to_string(),
        },
    }
}

fn setting_item_value(value: SettingValue) -> ItemValue {
    match value {
        SettingValue::Bool(on) => ItemValue::Switch { on },
        SettingValue::Number(number) => ItemValue::Number { number },
        SettingValue::Choice(index) => ItemValue::Choice { index },
        SettingValue::Key(bind) => ItemValue::Key {
            codes: bind.codes().collect(),
        },
        SettingValue::Color(rgba) => ItemValue::Color {
            rgba: format_color(rgba),
        },
    }
}

fn placement_value(placement: Placement) -> ItemValue {
    ItemValue::Placement {
        x: placement.x,
        y: placement.y,
        scale: placement.scale,
    }
}

fn option_items(report: &ImportReport, options: &str, items: &mut Vec<PlanItem>) {
    for line in &report.option_lines {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let current = option_value(options, key);
        let (id, group, label) = match key.strip_prefix("key_") {
            Some(action) => (format!("key:{action}"), Group::Controls, action.to_string()),
            None if CONTROL_OPTIONS.contains(&key) => {
                (format!("option:{key}"), Group::Controls, label_for(key))
            }
            None => (format!("option:{key}"), Group::Video, label_for(key)),
        };
        items.push(PlanItem {
            id,
            group,
            label,
            current: current.map(|text| option_item_value(key, text)),
            imported: option_item_value(key, value),
            selected: true,
            unchanged: current.is_some_and(|text| same_value(text, value)),
            best_effort: false,
            action: Action::Option {
                key: key.to_string(),
                value: value.to_string(),
            },
        });
    }
}

fn mod_item(
    config: &ModConfig,
    id: String,
    group: Group,
    label: String,
    action: Action,
    read: impl Fn(&ModConfig) -> Option<ItemValue>,
) -> Option<PlanItem> {
    let mut probe = config.clone();
    action.apply(&mut probe);
    let imported = read(&probe)?;
    Some(PlanItem {
        id,
        group,
        label,
        current: read(config),
        imported,
        selected: true,
        unchanged: probe == *config,
        best_effort: matches!(action, Action::Place { .. }),
        action,
    })
}

fn mod_items(report: &ImportReport, config: &ModConfig, items: &mut Vec<PlanItem>) {
    for change in &report.mod_changes {
        let Some(info) = mako_mods::find(change.id) else {
            continue;
        };
        let id = info.id;
        if let Some(on) = change.enabled {
            items.extend(mod_item(
                config,
                format!("mod:{id}"),
                Group::Mods,
                info.name.to_string(),
                Action::Enable { id, on },
                |config| {
                    Some(ItemValue::Switch {
                        on: config.enabled(id),
                    })
                },
            ));
        }
        for &(key, value) in &change.settings {
            let Some((_, def)) = info.setting(key) else {
                continue;
            };
            if !config.clone().set_value(id, key, value) {
                continue;
            }
            let group = if matches!(value, SettingValue::Key(_)) {
                Group::Controls
            } else {
                Group::Mods
            };
            items.extend(mod_item(
                config,
                format!("mod:{id}:{key}"),
                group,
                format!("{}: {}", info.name, def.label),
                Action::Setting { id, key, value },
                |config| config.value(id, key).map(setting_item_value),
            ));
        }
        if let Some(placement) = change.placement
            && info.hud.is_some()
        {
            items.extend(mod_item(
                config,
                format!("hud:{id}"),
                Group::Hud,
                info.name.to_string(),
                Action::Place { id, placement },
                |config| config.placement(id).map(placement_value),
            ));
        }
    }
}

pub(crate) fn build(report: &ImportReport, options: &str, config: &ModConfig) -> ImportPlan {
    let mut items = Vec::new();
    option_items(report, options, &mut items);
    mod_items(report, config, &mut items);
    let groups = Group::ALL
        .into_iter()
        .map(|group| PlanGroup {
            group,
            items: items
                .iter()
                .filter(|item| item.group == group)
                .cloned()
                .collect(),
        })
        .filter(|group| !group.items.is_empty())
        .collect();
    ImportPlan {
        source: report.client,
        label: report.client.name(),
        profile: report.profile.clone(),
        minecraft_version: report.minecraft_version.clone(),
        groups,
        unmapped: report.unmapped.clone(),
    }
}
