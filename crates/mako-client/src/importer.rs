use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use mako_import::{
    Backup, Client, Env, Group, HintState, ImportPlan, ImportReport, ItemValue, LiveApplied,
    Player, Reason, Restored, Support,
};
use mako_mods::ModConfig;

use crate::keybinds::code_label;

pub const OFFER: &str =
    "Coming from {label}? Import your settings and play like you always do, with better FPS.";

pub struct Source {
    pub client: Client,
    pub detail: String,
    report: Option<ImportReport>,
}

impl Source {
    pub fn label(&self) -> &'static str {
        self.client.name()
    }

    pub fn supported(&self) -> bool {
        self.report.is_some()
    }
}

struct Scan {
    sources: Vec<Source>,
    backups: Vec<Backup>,
    hint: HintState,
}

enum Job {
    Scan(Receiver<Scan>),
    Apply(Receiver<Result<LiveApplied, String>>, ImportPlan),
    Undo(Receiver<Result<Restored, String>>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Idle,
    Working(&'static str),
    Done(String),
    Failed(String),
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Live {
    pub options: Option<String>,
    pub config: Option<ModConfig>,
}

pub struct Importer {
    dir: Option<PathBuf>,
    player: Player,
    pub sources: Vec<Source>,
    pub backups: Vec<Backup>,
    pub hint: HintState,
    pub scanned: bool,
    pub plan: Option<ImportPlan>,
    pub selected: HashSet<String>,
    pub show_unchanged: bool,
    pub show_unmapped: bool,
    pub status: Status,
    pub last_backup: Option<Backup>,
    pub hud_changed: bool,
    job: Option<Job>,
}

pub fn group_name(group: Group) -> &'static str {
    match group {
        Group::Video => "Video",
        Group::Controls => "Controls",
        Group::Mods => "Mods",
        Group::Hud => "HUD",
    }
}

pub fn reason_text(reason: Reason) -> &'static str {
    match reason {
        Reason::NoMakoMod => "No Mako mod yet",
        Reason::NoEquivalent => "Mako has no matching setting",
        Reason::NotAllowed => "Not allowed in Mako",
        Reason::NeedsCheck(_) => "Needs a check before we can import it",
        Reason::KeyCodesUnknown => "The key could not be read",
        Reason::KeyBindsSkipped => "Keybinds from this client are not imported yet",
        Reason::ReservedKey => "That key is used by Mako",
        Reason::NotSupportedYet => "Not supported yet",
        Reason::TooLarge => "The file is too large",
        Reason::Unreadable => "The file could not be read",
        Reason::Refused => "Skipped to keep your account safe",
        Reason::BadFormat => "The file format is not known",
    }
}

fn third(value: f32) -> usize {
    if value < 1.0 / 3.0 {
        0
    } else if value < 2.0 / 3.0 {
        1
    } else {
        2
    }
}

fn round(value: f32) -> String {
    format!("{}", (value * 100.0).round() / 100.0)
}

pub fn value_text(value: Option<&ItemValue>) -> String {
    let Some(value) = value else {
        return "default".into();
    };
    match value {
        ItemValue::Text { shown, .. } => shown.clone(),
        ItemValue::Switch { on } => if *on { "On" } else { "Off" }.into(),
        ItemValue::Number { number } => round(*number),
        ItemValue::Choice { index, name } => {
            name.map_or_else(|| format!("Option {}", index + 1), str::to_string)
        }
        ItemValue::Key { codes } if codes.is_empty() => "None".into(),
        ItemValue::Key { codes } => codes
            .iter()
            .map(|&code| code_label(code))
            .collect::<Vec<_>>()
            .join(" + "),
        ItemValue::Color { rgba } => {
            let hex = rgba.get(..7).unwrap_or(rgba).to_uppercase();
            match rgba.get(7..9).and_then(|a| u8::from_str_radix(a, 16).ok()) {
                Some(alpha) if alpha < 255 => {
                    format!("{hex} {}%", (f32::from(alpha) / 255.0 * 100.0).round())
                }
                _ => hex,
            }
        }
        ItemValue::Placement { x, y, scale } => {
            let row = ["Top", "Middle", "Bottom"][third(*y)];
            let column = ["left", "center", "right"][third(*x)];
            let place = if third(*y) == 1 && third(*x) == 1 {
                "Center".to_string()
            } else {
                format!("{row} {column}")
            };
            if (scale - 1.0).abs() < 0.005 {
                place
            } else {
                format!("{place} · {}×", round(*scale))
            }
        }
    }
}

pub fn color_of(value: Option<&ItemValue>) -> Option<u32> {
    match value {
        Some(ItemValue::Color { rgba }) => {
            u32::from_str_radix(rgba.trim_start_matches('#'), 16).ok()
        }
        _ => None,
    }
}

pub fn item_label(id: &str, label: &str) -> String {
    if !id.starts_with("key:") {
        return label.to_string();
    }
    let mut words = String::new();
    let mut last_lower = false;
    for c in label.trim_start_matches("key.").chars() {
        if c == '.' {
            words.push(' ');
        } else if c.is_ascii_uppercase() && last_lower {
            words.push(' ');
            words.push(c.to_ascii_lowercase());
        } else {
            words.push(c.to_ascii_lowercase());
        }
        last_lower = c.is_ascii_lowercase();
    }
    let mut chars = words.chars();
    chars
        .next()
        .map(|first| first.to_ascii_uppercase().to_string() + chars.as_str())
        .unwrap_or_default()
}

fn changed_ids(plan: &ImportPlan) -> Vec<String> {
    plan.items()
        .filter(|item| item.selected && !item.unchanged)
        .map(|item| item.id.clone())
        .collect()
}

fn summary(plan: &ImportPlan, applied: &[String]) -> String {
    let parts: Vec<String> = plan
        .groups
        .iter()
        .filter_map(|group| {
            let count = group
                .items
                .iter()
                .filter(|item| applied.contains(&item.id))
                .count();
            let name = match group.group {
                Group::Hud => "HUD".to_string(),
                other => group_name(other).to_lowercase(),
            };
            (count > 0).then(|| format!("{count} {name}"))
        })
        .collect();
    let noun = if applied.len() == 1 {
        "setting"
    } else {
        "settings"
    };
    format!(
        "Imported {} {noun} from {}: {}.",
        applied.len(),
        plan.label,
        parts.join(", ")
    )
}

fn scan(dir: Option<PathBuf>) -> Scan {
    let sources = mako_import::detect(&Env::from_process())
        .into_iter()
        .map(|install| {
            let report =
                (install.support == Support::Supported).then(|| mako_import::import(&install));
            let profile = report
                .as_ref()
                .and_then(|report| report.profile.clone())
                .or(install.profile.clone());
            let detail = [
                profile.map(|profile| format!("Profile {profile}")),
                install
                    .minecraft_version
                    .clone()
                    .map(|version| format!("Minecraft {version}")),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ");
            Source {
                client: install.client,
                detail: if detail.is_empty() {
                    "Settings found".into()
                } else {
                    detail
                },
                report,
            }
        })
        .collect();
    let (backups, hint) = match &dir {
        Some(dir) => (
            mako_import::list_backups(dir).unwrap_or_default(),
            mako_import::load_hint(dir),
        ),
        None => (Vec::new(), HintState::Shown),
    };
    Scan {
        sources,
        backups,
        hint,
    }
}

impl Importer {
    pub fn new(dir: Option<PathBuf>, player: Player) -> Self {
        Self {
            dir,
            player,
            sources: Vec::new(),
            backups: Vec::new(),
            hint: HintState::Open,
            scanned: false,
            plan: None,
            selected: HashSet::new(),
            show_unchanged: false,
            show_unmapped: false,
            status: Status::Idle,
            last_backup: None,
            hud_changed: false,
            job: None,
        }
    }

    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    pub fn scan(&mut self) {
        if self.busy() {
            return;
        }
        let (sender, receiver) = channel();
        let dir = self.dir.clone();
        std::thread::spawn(move || {
            let _ = sender.send(scan(dir));
        });
        if !self.scanned {
            self.status = Status::Working("Looking for other clients…");
        }
        self.job = Some(Job::Scan(receiver));
    }

    pub fn offer(&self, options: &str, config: &ModConfig) -> Option<usize> {
        if !self.scanned || self.hint != HintState::Open {
            return None;
        }
        self.sources.iter().position(|source| {
            source.client != Client::Vanilla
                && source.report.as_ref().is_some_and(|report| {
                    let plan = mako_import::preview_live(report, options, config);
                    !changed_ids(&plan).is_empty()
                })
        })
    }

    pub fn mark_hint(&mut self, state: HintState) {
        if state <= self.hint {
            return;
        }
        self.hint = state;
        if let Some(dir) = self.dir.clone() {
            std::thread::spawn(move || {
                if let Err(error) = mako_import::mark_hint(&dir, state) {
                    log::warn!("cannot save the import hint: {error}");
                }
            });
        }
    }

    fn plan_for(&self, index: usize, options: &str, config: &ModConfig) -> Option<ImportPlan> {
        let report = self.sources.get(index)?.report.as_ref()?;
        Some(mako_import::preview_live(report, options, config))
    }

    pub fn choose(&mut self, index: usize, options: &str, config: &ModConfig) {
        if self.busy() {
            return;
        }
        if let Some(plan) = self.plan_for(index, options, config) {
            self.selected = changed_ids(&plan).into_iter().collect();
            self.plan = Some(plan);
            self.show_unchanged = false;
            self.show_unmapped = false;
            self.status = Status::Idle;
        }
    }

    pub fn close_plan(&mut self) {
        self.plan = None;
    }

    pub fn quick(&mut self, index: usize, options: &str, config: &ModConfig) {
        if self.busy() {
            return;
        }
        let Some(plan) = self.plan_for(index, options, config) else {
            return;
        };
        let ids = changed_ids(&plan);
        if ids.is_empty() {
            self.status = Status::Done("Nothing to import. Your settings already match.".into());
            return;
        }
        self.start_apply(plan, &ids, options, config);
    }

    pub fn apply_chosen(&mut self, options: &str, config: &ModConfig) {
        let Some(plan) = self.plan.clone() else {
            return;
        };
        let ids: Vec<String> = changed_ids(&plan)
            .into_iter()
            .filter(|id| self.selected.contains(id))
            .collect();
        if !self.busy() && !ids.is_empty() {
            self.start_apply(plan, &ids, options, config);
        }
    }

    pub fn selected_count(&self) -> usize {
        self.plan.as_ref().map_or(0, |plan| {
            plan.items()
                .filter(|item| !item.unchanged && self.selected.contains(&item.id))
                .count()
        })
    }

    pub fn toggle_item(&mut self, id: &str) {
        if !self.selected.remove(id) {
            self.selected.insert(id.to_string());
        }
    }

    pub fn group_state(&self, group: usize) -> (usize, usize) {
        let Some(group) = self.plan.as_ref().and_then(|plan| plan.groups.get(group)) else {
            return (0, 0);
        };
        let changed = group.items.iter().filter(|item| !item.unchanged);
        let total = changed.clone().count();
        let picked = changed
            .filter(|item| self.selected.contains(&item.id))
            .count();
        (picked, total)
    }

    pub fn toggle_group(&mut self, group: usize) {
        let (picked, total) = self.group_state(group);
        let Some(group) = self.plan.as_ref().and_then(|plan| plan.groups.get(group)) else {
            return;
        };
        let select = picked < total;
        for item in group.items.iter().filter(|item| !item.unchanged) {
            if select {
                self.selected.insert(item.id.clone());
            } else {
                self.selected.remove(&item.id);
            }
        }
    }

    fn start_apply(
        &mut self,
        mut plan: ImportPlan,
        ids: &[String],
        options: &str,
        config: &ModConfig,
    ) {
        let Some(dir) = self.dir.clone() else {
            self.status = Status::Failed("Could not find the Mako settings folder.".into());
            return;
        };
        plan.select_only(ids);
        let (sender, receiver) = channel();
        let player = self.player.clone();
        let options = options.to_string();
        let config = config.clone();
        let work = plan.clone();
        std::thread::spawn(move || {
            let result = mako_import::apply_live(&work, &dir, &player, &options, &config)
                .map_err(|error| error.to_string());
            let _ = sender.send(result);
        });
        self.status = Status::Working("Importing…");
        self.job = Some(Job::Apply(receiver, plan));
    }

    pub fn undo(&mut self, backup_id: &str) {
        if self.busy() {
            return;
        }
        let Some(dir) = self.dir.clone() else {
            return;
        };
        let (sender, receiver) = channel();
        let player = self.player.clone();
        let id = backup_id.to_string();
        std::thread::spawn(move || {
            let result =
                mako_import::undo_live(&dir, &id, &player).map_err(|error| error.to_string());
            let _ = sender.send(result);
        });
        self.status = Status::Working("Undoing…");
        self.job = Some(Job::Undo(receiver));
    }

    pub fn poll(&mut self) -> Option<Live> {
        let job = self.job.take()?;
        match job {
            Job::Scan(receiver) => match receiver.try_recv() {
                Ok(scan) => {
                    self.sources = scan.sources;
                    self.backups = scan.backups;
                    self.hint = self.hint.max(scan.hint);
                    if !self.scanned {
                        self.status = Status::Idle;
                    }
                    self.scanned = true;
                    None
                }
                Err(TryRecvError::Empty) => {
                    self.job = Some(Job::Scan(receiver));
                    None
                }
                Err(TryRecvError::Disconnected) => {
                    self.scanned = true;
                    self.status = Status::Idle;
                    None
                }
            },
            Job::Apply(receiver, plan) => match receiver.try_recv() {
                Ok(Ok(live)) => {
                    let applied = &live.applied.applied;
                    self.hud_changed = applied.iter().any(|id| id.starts_with("hud:"));
                    self.status = Status::Done(if applied.is_empty() {
                        "Nothing changed. Your settings already match.".into()
                    } else {
                        summary(&plan, applied)
                    });
                    self.last_backup = live.applied.backup.clone();
                    if let Some(backup) = live.applied.backup {
                        self.backups.insert(0, backup);
                        self.backups.truncate(mako_import::MAX_BACKUPS);
                        self.mark_hint(HintState::Imported);
                    }
                    self.plan = None;
                    Some(Live {
                        options: live.options,
                        config: live.config,
                    })
                }
                Ok(Err(error)) => {
                    self.status = Status::Failed(sentence(&error));
                    None
                }
                Err(TryRecvError::Empty) => {
                    self.job = Some(Job::Apply(receiver, plan));
                    None
                }
                Err(TryRecvError::Disconnected) => {
                    self.status = Status::Failed("The import stopped unexpectedly.".into());
                    None
                }
            },
            Job::Undo(receiver) => match receiver.try_recv() {
                Ok(Ok(restored)) => {
                    self.backups
                        .retain(|backup| backup.id != restored.backup.id);
                    if self
                        .last_backup
                        .as_ref()
                        .is_some_and(|backup| backup.id == restored.backup.id)
                    {
                        self.last_backup = None;
                    }
                    self.hud_changed = false;
                    self.status = Status::Done("Import undone. Your old settings are back.".into());
                    Some(Live {
                        options: Some(restored.options),
                        config: Some(restored.config),
                    })
                }
                Ok(Err(error)) => {
                    self.status = Status::Failed(sentence(&error));
                    self.scan();
                    None
                }
                Err(TryRecvError::Empty) => {
                    self.job = Some(Job::Undo(receiver));
                    None
                }
                Err(TryRecvError::Disconnected) => {
                    self.status = Status::Failed("The undo stopped unexpectedly.".into());
                    None
                }
            },
        }
    }
    pub fn scene(name: &str) -> Self {
        use mako_import::{ModChange, Unmapped};
        use mako_mods::Placement;
        let options = crate::game_options::GameOptions::default().to_text();
        let config = ModConfig::default();
        let report = ImportReport {
            client: Client::Lunar,
            profile: Some("default".into()),
            minecraft_version: Some("1.8.9".into()),
            option_lines: [
                "fov:95.0",
                "renderDistance:8",
                "gamma:1.0",
                "mouseSensitivity:0.42",
                "key_key.drop:45",
            ]
            .map(str::to_string)
            .to_vec(),
            mod_changes: vec![
                ModChange {
                    id: mako_mods::KEYSTROKES,
                    enabled: Some(true),
                    placement: Some(Placement {
                        x: 0.02,
                        y: 0.1,
                        scale: 1.0,
                    }),
                    settings: Vec::new(),
                },
                ModChange {
                    id: mako_mods::FPS,
                    enabled: Some(true),
                    placement: Some(Placement {
                        x: 0.02,
                        y: 0.24,
                        scale: 1.25,
                    }),
                    settings: Vec::new(),
                },
            ],
            unmapped: vec![
                Unmapped {
                    item: "Hitboxes".into(),
                    reason: Reason::NotAllowed,
                },
                Unmapped {
                    item: "Waypoints".into(),
                    reason: Reason::NoMakoMod,
                },
            ],
        };
        let mut importer = Self::new(
            None,
            Player {
                uuid: None,
                name: "MakoDev".into(),
            },
        );
        importer.scanned = true;
        if name == "import-empty" {
            return importer;
        }
        importer.sources = vec![
            Source {
                client: Client::Lunar,
                detail: "Profile default · Minecraft 1.8.9".into(),
                report: Some(report),
            },
            Source {
                client: Client::Badlion,
                detail: "Settings found".into(),
                report: None,
            },
        ];
        importer.backups = vec![Backup {
            id: "20261120T153012Z-lunar".into(),
            source: "lunar".into(),
            label: "Lunar Client".into(),
            profile: Some("default".into()),
            created: "2026-11-20T15:30:12Z".into(),
            files: vec!["options.txt".into()],
            items: vec!["option:fov".into(); 7],
        }];
        match name {
            "import-plan" => importer.choose(0, &options, &config),
            "import-done" => {
                importer.status = Status::Done(
                    "Imported 7 settings from Lunar Client: 3 video, 2 controls, 2 HUD.".into(),
                );
                importer.last_backup = importer.backups.first().cloned();
                importer.hud_changed = true;
            }
            _ => {}
        }
        importer
    }
}

fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    let mut out = chars
        .next()
        .map(|first| first.to_uppercase().collect::<String>() + chars.as_str())
        .unwrap_or_default();
    if !out.ends_with(['.', '!', '?']) {
        out.push('.');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_read_like_the_launcher() {
        let place = ItemValue::Placement {
            x: 0.02,
            y: 0.1,
            scale: 1.25,
        };
        assert_eq!(value_text(Some(&place)), "Top left · 1.25×");
        let center = ItemValue::Placement {
            x: 0.5,
            y: 0.5,
            scale: 1.0,
        };
        assert_eq!(value_text(Some(&center)), "Center");
        assert_eq!(value_text(None), "default");
        let color = ItemValue::Color {
            rgba: "#ff3355cc".into(),
        };
        assert_eq!(value_text(Some(&color)), "#FF3355 80%");
        assert_eq!(color_of(Some(&color)), Some(0xff3355cc));
        let choice = ItemValue::Choice {
            index: 2,
            name: Some("Degrees"),
        };
        assert_eq!(value_text(Some(&choice)), "Degrees");
        assert_eq!(
            item_label("key:key.togglePerspective", "key.togglePerspective"),
            "Toggle perspective"
        );
        assert_eq!(item_label("key:key.hotbar.1", "key.hotbar.1"), "Hotbar 1");
        assert_eq!(item_label("option:fov", "FOV"), "FOV");
        assert_eq!(sentence("the backup is damaged"), "The backup is damaged.");
    }
}
