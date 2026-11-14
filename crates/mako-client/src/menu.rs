use std::borrow::Cow;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use mako_assets::{Image, MinecraftDir};
use mako_local::{Acceptance, GameMode, Local, NewWorld, WorldInfo, WorldType};
use mako_render::ui::ICON_SLOTS;
use mako_render::{Renderer, Ui, rgb};
use serde::{Deserialize, Serialize};
use winit::keyboard::KeyCode;

use crate::chat::{self, Span, Translations};
use crate::favicon;
use crate::font::{BitmapFont, LINE};
use crate::lan::{self, Discovery};
use crate::menu_theme::Palette;
use crate::net::Target;
use crate::widgets::{self, BUTTON_H, FIELD_H, Field, Rect, background, dim};
use crate::worlds_ui;

const PING_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_SERVERS: usize = 64;
const MAX_NAME: usize = 32;
const MAX_ADDRESS: usize = 128;
const ROW_H: f32 = 36.0;
const LIST_W: f32 = 305.0;
const ICON: f32 = 32.0;
const ICON_X: f32 = 2.0;
const TEXT_X: f32 = 38.0;
const DRAG_START: f32 = 4.0;
const DEFAULT_ICON: &str = "";
const UNKNOWN_SERVER: &str = "assets/minecraft/textures/misc/unknown_server.png";
const GRAY: u32 = 0xa0a0a0;
const DARK_GRAY: u32 = 0x808080;
const RED: u32 = 0xff5555;
const WHITE: u32 = 0xffffff;
const DEV_WORLD: bool = cfg!(any(debug_assertions, feature = "dev"));

fn on_off(value: bool) -> &'static str {
    if value { "ON" } else { "OFF" }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerEntry {
    pub name: String,
    pub address: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

pub fn config_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("MAKO_CONFIG_DIR").filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    if cfg!(windows) {
        return std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("mako-client"));
    }
    let home = std::env::var_os("HOME").map(PathBuf::from);
    if cfg!(target_os = "macos") {
        return home.map(|h| h.join("Library/Application Support/mako-client"));
    }
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .or_else(|| home.map(|h| h.join(".config")))
        .map(|d| d.join("mako-client"))
}

fn default_servers() -> Vec<ServerEntry> {
    vec![ServerEntry {
        name: "Local test server".into(),
        address: "127.0.0.1:25570".into(),
        icon: None,
    }]
}

pub fn load_servers(path: Option<&Path>) -> Vec<ServerEntry> {
    let Some(path) = path else {
        return Vec::new();
    };
    match std::fs::read_to_string(path) {
        Ok(text) => match serde_json::from_str::<Vec<ServerEntry>>(&text) {
            Ok(mut list) => {
                list.truncate(MAX_SERVERS);
                list
            }
            Err(error) => {
                log::warn!("ignoring broken server list {}: {error}", path.display());
                Vec::new()
            }
        },
        Err(_) => Vec::new(),
    }
}

pub fn save_servers(path: Option<&Path>, servers: &[ServerEntry]) {
    let Some(path) = path else { return };
    let result = (|| -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = serde_json::to_string_pretty(servers).map_err(std::io::Error::other)?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(tmp, path)
    })();
    if let Err(error) = result {
        log::warn!("cannot save server list {}: {error}", path.display());
    }
}

#[derive(Debug, Clone)]
pub enum Ping {
    Pending,
    Online {
        motd: Vec<Span>,
        online: i32,
        max: i32,
        millis: u128,
        version: String,
        protocol: i32,
        favicon: Option<String>,
    },
    Failed(String),
}

#[derive(Debug, Clone)]
struct Slot {
    id: u64,
    ping: Ping,
    icon: Option<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisconnectKind {
    Lost,
    Failed,
}

impl DisconnectKind {
    fn title(self, lang: &Translations) -> String {
        let (key, fallback) = match self {
            Self::Lost => ("disconnect.lost", "Connection Lost"),
            Self::Failed => ("connect.failed", "Failed to connect to the server"),
        };
        lang.get(key).unwrap_or(fallback).to_string()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Page {
    Title,
    Servers {
        selected: Option<usize>,
    },
    Edit {
        index: Option<usize>,
        name: Field,
        address: Field,
        focus: usize,
    },
    Direct {
        address: Field,
    },
    Connecting {
        target: String,
    },
    LoadingTerrain {
        target: String,
    },
    Disconnected {
        kind: DisconnectKind,
        reason: String,
    },
    Worlds {
        selected: Option<usize>,
    },
    Create {
        name: Field,
        seed: Field,
        mode: usize,
        kind: usize,
        structures: bool,
        cheats: bool,
        focus: usize,
    },
    Rename {
        id: String,
        name: Field,
    },
    ConfirmDelete {
        id: String,
        name: String,
    },
    Eula {
        world: String,
    },
    Preparing {
        status: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuEvent {
    Connect(Target),
    Demo,
    Quit,
    CancelConnect,
    Options,
    Launch(String, Acceptance),
    CancelLaunch,
    OpenUrl(String),
    Themes,
}

pub struct Menu {
    pub page: Page,
    pub servers: Vec<ServerEntry>,
    pings: Vec<Slot>,
    next_id: u64,
    generation: u64,
    results: Receiver<(u64, u64, Ping)>,
    sender: Sender<(u64, u64, Ping)>,
    path: Option<PathBuf>,
    username: String,
    cursor: (f32, f32),
    last_click: Option<(usize, Instant)>,
    direct_address: String,
    local: Option<Local>,
    worlds: Vec<WorldInfo>,
    from_local: bool,
    last_server: Option<String>,
    reconnect_allowed: bool,
    started_at: Instant,
    wallpaper: Option<(f32, f32)>,
    panorama: bool,
    lang: Arc<Translations>,
    lan: Option<Discovery>,
    lan_tried: bool,
    drag: Option<Drag>,
    icons: Icons,
    icons_dirty: bool,
    default_icon: Option<u16>,
}

#[derive(Debug, Clone, Copy)]
struct Drag {
    row: usize,
    start: (f32, f32),
    grab: (f32, f32),
    target: usize,
    active: bool,
}

#[derive(Default)]
struct Icons {
    slots: HashMap<String, u16>,
    pending: Vec<(u16, Image)>,
    next: u16,
    picture: Option<Image>,
    picture_tried: bool,
}

impl Icons {
    fn resolve(&mut self, key: &str) -> Option<u16> {
        if let Some(&slot) = self.slots.get(key) {
            return Some(slot);
        }
        let image = if key == DEFAULT_ICON {
            self.picture().cloned()
        } else {
            favicon::decode(key)
        }?;
        if self.next >= ICON_SLOTS {
            return None;
        }
        let slot = self.next;
        self.next += 1;
        self.slots.insert(key.to_string(), slot);
        self.pending.push((slot, image));
        Some(slot)
    }

    fn picture(&mut self) -> Option<&Image> {
        if !self.picture_tried {
            self.picture_tried = true;
            self.picture = load_default_icon();
        }
        self.picture.as_ref()
    }

    fn pump(&mut self, renderer: &Renderer) {
        for (slot, image) in self.pending.drain(..) {
            renderer.set_server_icon(slot, &image);
        }
    }

    fn full(&self) -> bool {
        self.next >= ICON_SLOTS
    }

    fn clear(&mut self) {
        self.slots.clear();
        self.pending.clear();
        self.next = 0;
    }
}

fn load_default_icon() -> Option<Image> {
    let load = || -> mako_assets::Result<Image> {
        let mut jar = MinecraftDir::locate()?.version("1.8.9")?;
        let bytes = jar.read(UNKNOWN_SERVER)?;
        mako_assets::decode_png(&bytes)
    };
    match load() {
        Ok(image) => Some(favicon::resize(&image)),
        Err(error) => {
            log::warn!("cannot load the default server picture: {error}");
            None
        }
    }
}

struct Item {
    rect: Rect,
    label: Cow<'static, str>,
    enabled: bool,
    id: Action,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Singleplayer,
    Play,
    CreatePage,
    RenamePage,
    DeleteAsk,
    CreateDone,
    RenameDone,
    CycleMode,
    CycleKind,
    ToggleStructures,
    ToggleCheats,
    Agree,
    OpenEula,
    CancelLaunch,
    Multiplayer,
    Demo,
    Options,
    Themes,
    Quit,
    Join,
    Direct,
    Add,
    Edit,
    Delete,
    Refresh,
    Back,
    Done,
    CancelConnect,
    Reconnect,
}

fn ping_entry(entry: &ServerEntry, lang: &Translations) -> Ping {
    let target = match Target::parse(&entry.address, "") {
        Ok(t) => t,
        Err(_) => return Ping::Failed("Can't resolve hostname".into()),
    };
    match mako_protocol::status::ping(&target.host, target.port, PING_TIMEOUT) {
        Ok(status) => {
            let json = serde_json::to_string(&status.description).unwrap_or_default();
            Ping::Online {
                motd: chat::parse(&json, lang),
                online: status.players.online,
                max: status.players.max,
                millis: status.latency.as_millis(),
                version: status.version.name,
                protocol: status.version.protocol,
                favicon: status.favicon.filter(|url| favicon::decode(url).is_some()),
            }
        }
        Err(error) => Ping::Failed(error.to_string()),
    }
}

impl Menu {
    pub fn new(username: &str) -> Self {
        let path = config_dir().map(|d| d.join("servers.json"));
        let servers = load_servers(path.as_deref());
        let (sender, results) = channel();
        let pings = (0..servers.len() as u64)
            .map(|id| Slot {
                id,
                ping: Ping::Pending,
                icon: None,
            })
            .collect();
        Self {
            page: Page::Title,
            pings,
            next_id: servers.len() as u64,
            servers,
            generation: 0,
            results,
            sender,
            path,
            username: username.to_string(),
            cursor: (-1.0, -1.0),
            last_click: None,
            direct_address: String::new(),
            local: config_dir().map(|dir| Local::official(dir.join("singleplayer"))),
            worlds: Vec::new(),
            from_local: false,
            last_server: None,
            reconnect_allowed: true,
            started_at: Instant::now(),
            wallpaper: None,
            panorama: false,
            lang: Arc::new(Translations::default()),
            lan: None,
            lan_tried: false,
            drag: None,
            icons: Icons::default(),
            icons_dirty: true,
            default_icon: None,
        }
    }

    pub fn with_local(username: &str, local: Option<Local>) -> Self {
        let mut menu = Self::new(username);
        menu.path = None;
        menu.servers = default_servers();
        menu.pings.clear();
        menu.sync_slots();
        menu.local = local;
        menu
    }

    pub fn local(&self) -> Option<&Local> {
        self.local.as_ref()
    }

    pub fn set_status(&mut self, text: String) {
        if let Page::Preparing { status } = &mut self.page {
            *status = text;
        }
    }

    pub fn fail(&mut self, reason: String) {
        self.page = Page::Disconnected {
            kind: DisconnectKind::Failed,
            reason,
        };
    }

    pub fn set_reconnect_allowed(&mut self, allowed: bool) {
        self.reconnect_allowed = allowed;
    }

    fn reconnect_shown(&self) -> bool {
        !self.from_local && self.reconnect_allowed && self.last_server.is_some()
    }

    fn connect_to(&mut self, address: String) -> Option<MenuEvent> {
        let target = self.target(&address)?;
        self.last_server = Some(address.clone());
        self.reconnect_allowed = true;
        self.page = Page::Connecting { target: address };
        Some(MenuEvent::Connect(target))
    }

    pub fn open_worlds(&mut self) {
        self.from_local = true;
        self.worlds = self
            .local
            .as_ref()
            .map(|local| local.worlds().list())
            .unwrap_or_default();
        self.page = Page::Worlds { selected: None };
    }

    pub fn set_wallpaper(&mut self, view: Option<(f32, f32)>) {
        self.wallpaper = view;
    }

    pub fn set_panorama(&mut self, active: bool) {
        self.panorama = active;
    }

    pub fn set_cursor(&mut self, x: f32, y: f32) {
        self.cursor = (x, y);
    }

    pub fn set_ping(&mut self, index: usize, ping: Ping) {
        self.sync_slots();
        if let Some(slot) = self.pings.get_mut(index) {
            slot.ping = ping;
        }
    }

    pub fn set_lan_games(&mut self, games: Vec<lan::Game>) {
        self.lan = Some(Discovery::with_games(games));
        self.lan_tried = true;
    }

    pub fn button_hovered(&self, size: (f32, f32)) -> bool {
        self.items(size)
            .iter()
            .any(|i| i.enabled && i.rect.contains(self.cursor))
    }

    pub fn refresh(&mut self, lang: &Arc<Translations>) {
        self.lang = Arc::clone(lang);
        self.sync_slots();
        self.generation += 1;
        for slot in &mut self.pings {
            slot.ping = Ping::Pending;
        }
        for (index, entry) in self.servers.iter().cloned().enumerate() {
            let sender = self.sender.clone();
            let generation = self.generation;
            let id = self.pings[index].id;
            let lang = Arc::clone(lang);
            std::thread::spawn(move || {
                let _ = sender.send((generation, id, ping_entry(&entry, &lang)));
            });
        }
    }

    pub fn poll(&mut self, now: Instant) {
        while let Ok((generation, id, ping)) = self.results.try_recv() {
            if generation != self.generation {
                continue;
            }
            let Some(index) = self.pings.iter().position(|slot| slot.id == id) else {
                continue;
            };
            if let Ping::Online { favicon, .. } = &ping
                && self.servers.get(index).is_some_and(|e| e.icon != *favicon)
            {
                if let Some(entry) = self.servers.get_mut(index) {
                    entry.icon = favicon.clone();
                }
                self.icons_dirty = true;
                self.save();
            }
            self.pings[index].ping = ping;
        }
        self.poll_lan(now);
    }

    pub fn pump_icons(&mut self, renderer: &Renderer) {
        self.icons.pump(renderer);
    }

    fn poll_lan(&mut self, now: Instant) {
        if matches!(self.page, Page::Servers { .. }) {
            if self.lan.is_none() && !self.lan_tried {
                self.lan_tried = true;
                self.lan = Discovery::start();
            }
            if let Some(lan) = &mut self.lan {
                lan.poll(now);
            }
        } else {
            self.lan_tried = false;
            self.drag = None;
            if let Some(mut lan) = self.lan.take() {
                lan.stop();
            }
        }
        let count = self.slot_count();
        if let Page::Servers { selected } = &mut self.page
            && selected.is_some_and(|slot| slot >= count)
        {
            *selected = None;
        }
    }

    fn sync_slots(&mut self) {
        if self.pings.len() == self.servers.len() {
            return;
        }
        while self.pings.len() < self.servers.len() {
            let id = self.next_id;
            self.next_id += 1;
            self.pings.push(Slot {
                id,
                ping: Ping::Pending,
                icon: None,
            });
        }
        self.pings.truncate(self.servers.len());
        self.icons_dirty = true;
    }

    fn refresh_icons(&mut self) {
        self.icons_dirty = false;
        if self.icons.full() {
            self.icons.clear();
        }
        for (slot, entry) in self.pings.iter_mut().zip(&self.servers) {
            slot.icon = self
                .icons
                .resolve(entry.icon.as_deref().unwrap_or(DEFAULT_ICON));
        }
        self.default_icon = self.icons.resolve(DEFAULT_ICON);
    }

    fn lan_games(&self) -> &[lan::Game] {
        match &self.lan {
            Some(lan) => lan.games(),
            None => &[],
        }
    }

    fn slot_count(&self) -> usize {
        self.servers.len() + 1 + self.lan_games().len()
    }

    fn lan_slot(&self, slot: usize) -> Option<usize> {
        let index = slot.checked_sub(self.servers.len() + 1)?;
        (index < self.lan_games().len()).then_some(index)
    }

    fn row_rect(area: Rect, slot: usize) -> Rect {
        Rect::new(area.x, area.y + slot as f32 * ROW_H, area.w, ROW_H)
    }

    fn icon_rect(area: Rect, slot: usize) -> Rect {
        let row = Self::row_rect(area, slot);
        Rect::new(row.x + ICON_X, row.y + 2.0, ICON, ICON)
    }

    fn slot_at(&self, size: (f32, f32)) -> Option<usize> {
        let area = Self::list_area(size);
        if !area.contains(self.cursor) {
            return None;
        }
        let slot = ((self.cursor.1 - area.y) / ROW_H) as usize;
        (slot < self.slot_count()).then_some(slot)
    }

    fn move_server(&mut self, from: usize, to: usize) {
        if from == to || from >= self.servers.len() || to >= self.servers.len() {
            return;
        }
        let entry = self.servers.remove(from);
        let slot = self.pings.remove(from);
        self.servers.insert(to, entry);
        self.pings.insert(to, slot);
        self.last_click = None;
        self.page = Page::Servers { selected: Some(to) };
        self.save();
    }

    fn move_by(&mut self, row: usize, delta: i32) {
        if row >= self.servers.len() {
            return;
        }
        let last = self.servers.len() as i32 - 1;
        let to = (row as i32 + delta).clamp(0, last) as usize;
        self.move_server(row, to);
    }

    fn drop_index(&self, drag: Drag) -> usize {
        if drag.target > drag.row {
            drag.target - 1
        } else {
            drag.target
        }
    }

    fn save(&self) {
        save_servers(self.path.as_deref(), &self.servers);
    }

    fn begin_play(&mut self, id: String) -> Option<MenuEvent> {
        let local = self.local.as_ref()?;
        if let Some(proof) = local.eula().acceptance() {
            self.page = Page::Preparing {
                status: "Checking files...".into(),
            };
            Some(MenuEvent::Launch(id, proof))
        } else {
            self.page = Page::Eula { world: id };
            None
        }
    }

    fn target(&self, address: &str) -> Option<Target> {
        Target::parse(address.trim(), &self.username).ok()
    }

    fn items(&self, (w, h): (f32, f32)) -> Vec<Item> {
        let cx = w / 2.0;
        let item = |x: f32, y: f32, width: f32, label: &'static str, enabled, id| Item {
            rect: Rect::new(x, y, width, BUTTON_H),
            label: Cow::Borrowed(label),
            enabled,
            id,
        };
        let owned = |x: f32, y: f32, width: f32, label: String, id| Item {
            rect: Rect::new(x, y, width, BUTTON_H),
            label: Cow::Owned(label),
            enabled: true,
            id,
        };
        match &self.page {
            Page::Title => {
                let top = (h / 4.0 + 48.0).min(h - 141.0).max(42.0);
                let mut items = vec![
                    item(
                        cx - 100.0,
                        top,
                        200.0,
                        "Singleplayer",
                        self.local.is_some(),
                        Action::Singleplayer,
                    ),
                    item(
                        cx - 100.0,
                        top + 24.0,
                        200.0,
                        "Multiplayer",
                        true,
                        Action::Multiplayer,
                    ),
                ];
                if DEV_WORLD {
                    items.push(item(
                        cx - 100.0,
                        top + 48.0,
                        200.0,
                        "Demo World",
                        true,
                        Action::Demo,
                    ));
                }
                items.push(item(
                    cx - 100.0,
                    top + 72.0,
                    200.0,
                    "Themes",
                    true,
                    Action::Themes,
                ));
                items.push(item(
                    cx - 100.0,
                    top + 108.0,
                    98.0,
                    "Options...",
                    true,
                    Action::Options,
                ));
                items.push(item(
                    cx + 2.0,
                    top + 108.0,
                    98.0,
                    "Quit Game",
                    true,
                    Action::Quit,
                ));
                items
            }
            Page::Servers { selected } => {
                let join = selected.is_some_and(|i| i < self.slot_count());
                let selected = selected.is_some_and(|i| i < self.servers.len());
                let row1 = h - 52.0;
                let row2 = h - 28.0;
                vec![
                    item(cx - 154.0, row1, 100.0, "Join Server", join, Action::Join),
                    item(
                        cx - 50.0,
                        row1,
                        100.0,
                        "Direct Connect",
                        true,
                        Action::Direct,
                    ),
                    item(
                        cx + 54.0,
                        row1,
                        100.0,
                        "Add Server",
                        self.servers.len() < MAX_SERVERS,
                        Action::Add,
                    ),
                    item(cx - 154.0, row2, 70.0, "Edit", selected, Action::Edit),
                    item(cx - 76.0, row2, 70.0, "Delete", selected, Action::Delete),
                    item(cx + 4.0, row2, 70.0, "Refresh", true, Action::Refresh),
                    item(cx + 80.0, row2, 75.0, "Cancel", true, Action::Back),
                ]
            }
            Page::Edit { address, .. } => vec![
                item(
                    cx - 100.0,
                    h / 4.0 + 96.0 + 18.0,
                    200.0,
                    "Done",
                    !address.text.trim().is_empty(),
                    Action::Done,
                ),
                item(
                    cx - 100.0,
                    h / 4.0 + 120.0 + 18.0,
                    200.0,
                    "Cancel",
                    true,
                    Action::Back,
                ),
            ],
            Page::Direct { address } => vec![
                item(
                    cx - 100.0,
                    h / 4.0 + 96.0 + 12.0,
                    200.0,
                    "Join Server",
                    !address.text.trim().is_empty(),
                    Action::Done,
                ),
                item(
                    cx - 100.0,
                    h / 4.0 + 120.0 + 12.0,
                    200.0,
                    "Cancel",
                    true,
                    Action::Back,
                ),
            ],
            Page::Connecting { .. } | Page::LoadingTerrain { .. } => vec![item(
                cx - 100.0,
                h / 4.0 + 120.0 + 12.0,
                200.0,
                "Cancel",
                true,
                Action::CancelConnect,
            )],
            Page::Disconnected { .. } => {
                let back = h / 2.0 + 30.0;
                let label = if self.from_local {
                    "Back to world list"
                } else {
                    "Back to server list"
                };
                let mut buttons = Vec::new();
                if self.reconnect_shown() {
                    buttons.push(item(
                        cx - 100.0,
                        back - BUTTON_H - 4.0,
                        200.0,
                        "Reconnect",
                        true,
                        Action::Reconnect,
                    ));
                }
                buttons.push(item(cx - 100.0, back, 200.0, label, true, Action::Back));
                buttons
            }
            Page::Worlds { selected } => {
                let selected = selected.is_some();
                let row1 = h - 52.0;
                let row2 = h - 28.0;
                vec![
                    item(
                        cx - 154.0,
                        row1,
                        150.0,
                        "Play Selected World",
                        selected,
                        Action::Play,
                    ),
                    item(
                        cx + 4.0,
                        row1,
                        150.0,
                        "Create New World",
                        self.worlds.len() < mako_local::MAX_WORLDS,
                        Action::CreatePage,
                    ),
                    item(
                        cx - 154.0,
                        row2,
                        72.0,
                        "Rename",
                        selected,
                        Action::RenamePage,
                    ),
                    item(cx - 76.0, row2, 72.0, "Delete", selected, Action::DeleteAsk),
                    item(cx + 4.0, row2, 150.0, "Cancel", true, Action::Back),
                ]
            }
            Page::Create {
                mode,
                kind,
                structures,
                cheats,
                ..
            } => vec![
                owned(
                    cx - 100.0,
                    116.0,
                    200.0,
                    format!(
                        "Game Mode: {}",
                        GameMode::ALL[*mode % GameMode::ALL.len()].label()
                    ),
                    Action::CycleMode,
                ),
                owned(
                    cx - 100.0,
                    138.0,
                    200.0,
                    format!(
                        "World Type: {}",
                        WorldType::ALL[*kind % WorldType::ALL.len()].label()
                    ),
                    Action::CycleKind,
                ),
                owned(
                    cx - 100.0,
                    160.0,
                    200.0,
                    format!("Generate Structures: {}", on_off(*structures)),
                    Action::ToggleStructures,
                ),
                owned(
                    cx - 100.0,
                    182.0,
                    200.0,
                    format!("Allow Cheats: {}", on_off(*cheats)),
                    Action::ToggleCheats,
                ),
                item(
                    cx - 155.0,
                    h - 28.0,
                    150.0,
                    "Create New World",
                    true,
                    Action::CreateDone,
                ),
                item(cx + 5.0, h - 28.0, 150.0, "Cancel", true, Action::Back),
            ],
            Page::Rename { name, .. } => vec![
                item(
                    cx - 100.0,
                    h / 4.0 + 96.0 + 18.0,
                    200.0,
                    "Done",
                    !name.text.trim().is_empty(),
                    Action::RenameDone,
                ),
                item(
                    cx - 100.0,
                    h / 4.0 + 120.0 + 18.0,
                    200.0,
                    "Cancel",
                    true,
                    Action::Back,
                ),
            ],
            Page::ConfirmDelete { .. } => vec![
                item(
                    cx - 155.0,
                    h / 6.0 + 96.0,
                    150.0,
                    "Delete",
                    true,
                    Action::DeleteAsk,
                ),
                item(
                    cx + 5.0,
                    h / 6.0 + 96.0,
                    150.0,
                    "Cancel",
                    true,
                    Action::Back,
                ),
            ],
            Page::Eula { .. } => vec![
                item(cx - 100.0, h - 76.0, 200.0, "I Agree", true, Action::Agree),
                item(
                    cx - 100.0,
                    h - 52.0,
                    200.0,
                    "Read the EULA",
                    true,
                    Action::OpenEula,
                ),
                item(cx - 100.0, h - 28.0, 200.0, "Cancel", true, Action::Back),
            ],
            Page::Preparing { .. } => vec![item(
                cx - 100.0,
                h / 4.0 + 120.0 + 12.0,
                200.0,
                "Cancel",
                true,
                Action::CancelLaunch,
            )],
        }
    }

    fn list_area((w, h): (f32, f32)) -> Rect {
        Rect::new(
            w / 2.0 - LIST_W / 2.0,
            32.0,
            LIST_W,
            (h - 64.0 - 32.0).max(ROW_H),
        )
    }

    fn fields((w, _): (f32, f32), page: &Page) -> Vec<Rect> {
        match page {
            Page::Edit { .. } => vec![
                Rect::new(w / 2.0 - 100.0, 66.0, 200.0, FIELD_H),
                Rect::new(w / 2.0 - 100.0, 106.0, 200.0, FIELD_H),
            ],
            Page::Direct { .. } => vec![Rect::new(w / 2.0 - 100.0, 116.0, 200.0, FIELD_H)],
            Page::Create { .. } => vec![
                Rect::new(w / 2.0 - 100.0, 44.0, 200.0, FIELD_H),
                Rect::new(w / 2.0 - 100.0, 82.0, 200.0, FIELD_H),
            ],
            Page::Rename { .. } => vec![Rect::new(w / 2.0 - 100.0, 66.0, 200.0, FIELD_H)],
            _ => Vec::new(),
        }
    }

    pub fn open_servers(&mut self, lang: &Arc<Translations>) {
        self.from_local = false;
        self.page = Page::Servers { selected: None };
        self.drag = None;
        self.refresh(lang);
    }

    fn act(&mut self, action: Action, lang: &Arc<Translations>) -> Option<MenuEvent> {
        match (action, self.page.clone()) {
            (Action::Singleplayer, _) => self.open_worlds(),
            (Action::Play, Page::Worlds { selected: Some(i) }) => {
                if let Some(world) = self.worlds.get(i) {
                    return self.begin_play(world.id.clone());
                }
            }
            (Action::CreatePage, _) => {
                self.page = Page::Create {
                    name: Field::new("New World", mako_local::MAX_NAME_CHARS),
                    seed: Field::new("", mako_local::MAX_SEED_CHARS),
                    mode: 0,
                    kind: 0,
                    structures: true,
                    cheats: false,
                    focus: 0,
                }
            }
            (Action::RenamePage, Page::Worlds { selected: Some(i) }) => {
                if let Some(world) = self.worlds.get(i) {
                    self.page = Page::Rename {
                        id: world.id.clone(),
                        name: Field::new(&world.name, mako_local::MAX_NAME_CHARS),
                    };
                }
            }
            (Action::DeleteAsk, Page::Worlds { selected: Some(i) }) => {
                if let Some(world) = self.worlds.get(i) {
                    self.page = Page::ConfirmDelete {
                        id: world.id.clone(),
                        name: world.name.clone(),
                    };
                }
            }
            (Action::DeleteAsk, Page::ConfirmDelete { id, .. }) => {
                let result = match &self.local {
                    Some(local) => local.worlds().delete(&id),
                    None => Ok(()),
                };
                match result {
                    Ok(()) => self.open_worlds(),
                    Err(error) => self.fail(error.to_string()),
                }
            }
            (Action::CycleMode, _) => {
                if let Page::Create { mode, .. } = &mut self.page {
                    *mode = (*mode + 1) % GameMode::ALL.len();
                }
            }
            (Action::CycleKind, _) => {
                if let Page::Create { kind, .. } = &mut self.page {
                    *kind = (*kind + 1) % WorldType::ALL.len();
                }
            }
            (Action::ToggleStructures, _) => {
                if let Page::Create { structures, .. } = &mut self.page {
                    *structures = !*structures;
                }
            }
            (Action::ToggleCheats, _) => {
                if let Page::Create { cheats, .. } = &mut self.page {
                    *cheats = !*cheats;
                }
            }
            (
                Action::CreateDone,
                Page::Create {
                    name,
                    seed,
                    mode,
                    kind,
                    structures,
                    cheats,
                    ..
                },
            ) => {
                let new = NewWorld {
                    name: name.text,
                    seed: seed.text,
                    mode: GameMode::ALL[mode % GameMode::ALL.len()],
                    world_type: WorldType::ALL[kind % WorldType::ALL.len()],
                    generate_structures: structures,
                    allow_cheats: cheats,
                };
                let created = match &self.local {
                    Some(local) => local
                        .worlds()
                        .create(&new, mako_local::now_ms())
                        .map_err(|error| error.to_string()),
                    None => Err("Singleplayer is not available.".into()),
                };
                match created {
                    Ok(info) => return self.begin_play(info.id),
                    Err(reason) => self.fail(reason),
                }
            }
            (Action::RenameDone, Page::Rename { id, name }) => {
                let result = match &self.local {
                    Some(local) => local.worlds().rename(&id, &name.text).map(|_| ()),
                    None => Ok(()),
                };
                match result {
                    Ok(()) => self.open_worlds(),
                    Err(error) => self.fail(error.to_string()),
                }
            }
            (Action::Agree, Page::Eula { world }) => {
                let accepted = match &self.local {
                    Some(local) => local.eula().accept().map_err(|error| error.to_string()),
                    None => Err("Singleplayer is not available.".into()),
                };
                match accepted {
                    Ok(proof) => {
                        self.page = Page::Preparing {
                            status: "Checking files...".into(),
                        };
                        return Some(MenuEvent::Launch(world, proof));
                    }
                    Err(reason) => self.fail(reason),
                }
            }
            (Action::OpenEula, _) => return Some(MenuEvent::OpenUrl(mako_local::EULA_URL.into())),
            (Action::CancelLaunch, _) => {
                self.open_worlds();
                return Some(MenuEvent::CancelLaunch);
            }
            (Action::Back, Page::Worlds { .. }) => self.page = Page::Title,
            (
                Action::Back,
                Page::Create { .. }
                | Page::Rename { .. }
                | Page::ConfirmDelete { .. }
                | Page::Eula { .. },
            ) => self.open_worlds(),
            (Action::Back, Page::Disconnected { .. }) if self.from_local => self.open_worlds(),
            (Action::Multiplayer, _) => self.open_servers(lang),
            (Action::Demo, _) => return Some(MenuEvent::Demo),
            (Action::Quit, _) => return Some(MenuEvent::Quit),
            (Action::Options, _) => return Some(MenuEvent::Options),
            (Action::Themes, _) => return Some(MenuEvent::Themes),
            (Action::Join, Page::Servers { selected: Some(i) }) => {
                let address = if let Some(entry) = self.servers.get(i) {
                    entry.address.clone()
                } else {
                    let index = self.lan_slot(i)?;
                    self.lan_games()[index].address.to_string()
                };
                return self.connect_to(address);
            }
            (Action::Direct, _) => {
                self.page = Page::Direct {
                    address: Field::new(&self.direct_address, MAX_ADDRESS),
                }
            }
            (Action::Add, _) => {
                self.page = Page::Edit {
                    index: None,
                    name: Field::new("Minecraft Server", MAX_NAME),
                    address: Field::new("", MAX_ADDRESS),
                    focus: 1,
                }
            }
            (Action::Edit, Page::Servers { selected: Some(i) }) => {
                if let Some(entry) = self.servers.get(i) {
                    self.page = Page::Edit {
                        index: Some(i),
                        name: Field::new(&entry.name, MAX_NAME),
                        address: Field::new(&entry.address, MAX_ADDRESS),
                        focus: 1,
                    };
                }
            }
            (Action::Delete, Page::Servers { selected: Some(i) }) => {
                if i < self.servers.len() {
                    self.servers.remove(i);
                    self.pings.remove(i);
                    self.save();
                    self.open_servers(lang);
                }
            }
            (Action::Refresh, _) => self.open_servers(lang),
            (Action::Back, Page::Servers { .. }) => self.page = Page::Title,
            (Action::Back, Page::Title) => {}
            (Action::Back, _) => self.open_servers(lang),
            (
                Action::Done,
                Page::Edit {
                    index,
                    name,
                    address,
                    ..
                },
            ) => {
                let entry = ServerEntry {
                    name: if name.text.trim().is_empty() {
                        "Minecraft Server".into()
                    } else {
                        name.text.trim().to_string()
                    },
                    address: address.text.trim().to_string(),
                    icon: None,
                };
                if entry.address.is_empty() {
                    return None;
                }
                match index {
                    Some(i) if i < self.servers.len() => {
                        let icon = self.servers[i].icon.clone();
                        self.servers[i] = ServerEntry { icon, ..entry };
                    }
                    _ => self.servers.push(entry),
                }
                self.save();
                self.open_servers(lang);
            }
            (Action::Done, Page::Direct { address }) => {
                self.direct_address = address.text.trim().to_string();
                let address = self.direct_address.clone();
                return self.connect_to(address);
            }
            (Action::Reconnect, Page::Disconnected { .. }) if self.reconnect_shown() => {
                let address = self.last_server.clone()?;
                return self.connect_to(address);
            }
            (Action::CancelConnect, _) => {
                self.open_servers(lang);
                return Some(MenuEvent::CancelConnect);
            }
            _ => {}
        }
        None
    }

    pub fn click(&mut self, size: (f32, f32), lang: &Arc<Translations>) -> Option<MenuEvent> {
        let cursor = self.cursor;
        if let Some(item) = self
            .items(size)
            .into_iter()
            .find(|i| i.enabled && i.rect.contains(cursor))
        {
            return self.act(item.id, lang);
        }
        let fields = Self::fields(size, &self.page);
        if let Page::Edit { focus, .. } = &mut self.page
            && let Some(i) = fields.iter().position(|r| r.contains(cursor))
        {
            *focus = i;
        }
        if let Page::Create { focus, .. } = &mut self.page
            && let Some(i) = fields.iter().position(|r| r.contains(cursor))
        {
            *focus = i;
        }
        if let Page::Worlds { selected } = &mut self.page {
            let area = Self::list_area(size);
            if area.contains(cursor) {
                let row = ((cursor.1 - area.y) / ROW_H) as usize;
                if row < self.worlds.len() {
                    let now = Instant::now();
                    let double = matches!(self.last_click, Some((r, t)) if r == row && now.duration_since(t) < Duration::from_millis(400));
                    *selected = Some(row);
                    self.last_click = Some((row, now));
                    if double {
                        return self.act(Action::Play, lang);
                    }
                }
            }
        }
        if !matches!(self.page, Page::Servers { .. }) {
            return None;
        }
        let slot = self.slot_at(size)?;
        if slot == self.servers.len() {
            return None;
        }
        let area = Self::list_area(size);
        if slot < self.servers.len() {
            let icon = Self::icon_rect(area, slot);
            if icon.contains(cursor) {
                let up = cursor.1 < icon.y + ICON / 2.0;
                if (up && slot > 0) || (!up && slot + 1 < self.servers.len()) {
                    self.move_by(slot, if up { -1 } else { 1 });
                    return None;
                }
            }
            let row = Self::row_rect(area, slot);
            self.drag = Some(Drag {
                row: slot,
                start: cursor,
                grab: (cursor.0 - row.x, cursor.1 - row.y),
                target: slot,
                active: false,
            });
        }
        let now = Instant::now();
        let double = matches!(self.last_click, Some((r, t)) if r == slot && now.duration_since(t) < Duration::from_millis(400));
        self.page = Page::Servers {
            selected: Some(slot),
        };
        self.last_click = Some((slot, now));
        if double {
            self.drag = None;
            return self.act(Action::Join, lang);
        }
        None
    }

    pub fn drag_move(&mut self, size: (f32, f32)) {
        let Some(drag) = &mut self.drag else {
            return;
        };
        let (dx, dy) = (self.cursor.0 - drag.start.0, self.cursor.1 - drag.start.1);
        if !drag.active {
            if dx * dx + dy * dy < DRAG_START * DRAG_START {
                return;
            }
            drag.active = true;
        }
        let area = Self::list_area(size);
        let count = self.servers.len() as f32;
        drag.target = ((self.cursor.1 - area.y) / ROW_H).floor().clamp(0.0, count) as usize;
    }

    pub fn release(&mut self) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        if drag.active {
            let to = self.drop_index(drag);
            self.move_server(drag.row, to);
        }
    }

    fn next_slot(&self, from: Option<usize>, up: bool) -> Option<usize> {
        let header = self.servers.len();
        let total = self.slot_count().checked_sub(1)?;
        if total == 0 {
            return None;
        }
        let current = from.map(|i| if i > header { i - 1 } else { i });
        let next = match (current, up) {
            (None, true) => total - 1,
            (None, false) => 0,
            (Some(i), true) => i.saturating_sub(1),
            (Some(i), false) => (i + 1).min(total - 1),
        };
        Some(if next >= header { next + 1 } else { next })
    }

    pub fn key(
        &mut self,
        code: KeyCode,
        text: Option<&str>,
        shift: bool,
        lang: &Arc<Translations>,
    ) -> Option<MenuEvent> {
        match code {
            KeyCode::Escape => {
                let back = match self.page {
                    Page::Title => return None,
                    Page::Connecting { .. } | Page::LoadingTerrain { .. } => Action::CancelConnect,
                    Page::Preparing { .. } => Action::CancelLaunch,
                    _ => Action::Back,
                };
                return self.act(back, lang);
            }
            KeyCode::Enter | KeyCode::NumpadEnter => match &self.page {
                Page::Edit { .. } | Page::Direct { .. } => return self.act(Action::Done, lang),
                Page::Servers { selected: Some(_) } => return self.act(Action::Join, lang),
                Page::Worlds { selected: Some(_) } => return self.act(Action::Play, lang),
                Page::Create { .. } => return self.act(Action::CreateDone, lang),
                Page::Rename { .. } => return self.act(Action::RenameDone, lang),
                _ => {}
            },
            KeyCode::Tab => {
                if let Page::Edit { focus, .. } = &mut self.page {
                    *focus = (*focus + 1) % 2;
                }
                if let Page::Create { focus, .. } = &mut self.page {
                    *focus = (*focus + 1) % 2;
                }
            }
            KeyCode::ArrowUp | KeyCode::ArrowDown => {
                if let Page::Worlds { selected } = &mut self.page
                    && !self.worlds.is_empty()
                {
                    let last = self.worlds.len() - 1;
                    *selected = Some(match (*selected, code) {
                        (None, _) => 0,
                        (Some(i), KeyCode::ArrowUp) => i.saturating_sub(1),
                        (Some(i), _) => (i + 1).min(last),
                    });
                }
                if let Page::Servers { selected } = self.page {
                    let up = code == KeyCode::ArrowUp;
                    if shift {
                        if let Some(i) = selected {
                            self.move_by(i, if up { -1 } else { 1 });
                        }
                    } else {
                        self.page = Page::Servers {
                            selected: self.next_slot(selected, up),
                        };
                    }
                }
            }
            KeyCode::Delete => {
                if matches!(self.page, Page::Worlds { selected: Some(_) }) {
                    return self.act(Action::DeleteAsk, lang);
                }
                if matches!(self.page, Page::Servers { selected: Some(_) }) {
                    return self.act(Action::Delete, lang);
                }
            }
            KeyCode::Backspace => {
                if let Some(field) = self.focused_field() {
                    field.backspace();
                }
            }
            _ => {
                if let (Some(text), Some(field)) = (text, self.focused_field()) {
                    field.type_text(text);
                }
            }
        }
        None
    }

    fn focused_field(&mut self) -> Option<&mut Field> {
        match &mut self.page {
            Page::Edit {
                name,
                address,
                focus,
                ..
            } => Some(if *focus == 0 { name } else { address }),
            Page::Direct { address } => Some(address),
            Page::Create {
                name, seed, focus, ..
            } => Some(if *focus == 0 { name } else { seed }),
            Page::Rename { name, .. } => Some(name),
            _ => None,
        }
    }

    pub fn draw(
        &mut self,
        ui: &mut Ui,
        font: &BitmapFont,
        now: Instant,
        accent: u32,
        lang: &Arc<Translations>,
    ) {
        self.sync_slots();
        if self.icons_dirty && matches!(self.page, Page::Servers { .. }) {
            self.refresh_icons();
        }
        let size = ui.size();
        let (w, h) = size;
        let palette = Palette::new(accent);
        let title = self.page == Page::Title;
        // The renderer draws the panorama behind the UI on these pages.
        let panorama = self.panorama && matches!(self.page, Page::Title | Page::Servers { .. });
        if !panorama {
            if title {
                palette.backdrop(ui);
                if let Some((aspect, alpha)) = self.wallpaper {
                    ui.image(0.0, 0.0, w, h, aspect, mako_render::rgba(WHITE, alpha));
                    ui.rect(0.0, 0.0, w, h, mako_render::rgba(0, 0.22 * alpha), 0.0);
                }
            } else {
                widgets::background(ui);
            }
        }
        let elapsed = now.saturating_duration_since(self.started_at).as_millis();
        let blink = (elapsed / 300).is_multiple_of(2);
        match &self.page {
            Page::Title => {
                let size = 20.0;
                let (width, height) = crate::brand::lockup_size(ui, size, true);
                let (x, y) = ((w - width) / 2.0, h / 4.0 - height / 2.0);
                let shadow = crate::brand::Colors::flat(mako_render::rgba(0, 0.55));
                crate::brand::lockup(ui, (x + 1.0, y + 1.0), size, true, shadow);
                crate::brand::lockup(ui, (x, y), size, true, palette.brand);
                font.draw(ui, 4.0, h - 13.0, "Mako Client 1.8.9", rgb(WHITE));
                let note = "Not affiliated with Mojang";
                let width = font.rendered_width(ui, note);
                font.draw(ui, w - width - 4.0, h - 13.0, note, rgb(WHITE));
            }
            Page::Servers { selected } => {
                let area = Self::list_area(size);
                ui.rect(
                    0.0,
                    area.y - 4.0,
                    w,
                    area.h + 8.0,
                    mako_render::rgba(0, 0.45),
                    0.0,
                );
                font.draw_centered(ui, w / 2.0, 12.0, "Play Multiplayer", rgb(WHITE));
                let drag = self.drag.filter(|d| d.active);
                for slot in 0..self.slot_count() {
                    let row = Self::row_rect(area, slot);
                    if row.y + ROW_H > area.y + area.h {
                        break;
                    }
                    if drag.is_some_and(|d| d.row == slot) {
                        continue;
                    }
                    if *selected == Some(slot) {
                        ui.rect(
                            row.x - 2.0,
                            row.y - 2.0,
                            row.w + 4.0,
                            ROW_H,
                            rgb(DARK_GRAY),
                            0.0,
                        );
                        ui.rect(
                            row.x - 1.0,
                            row.y - 1.0,
                            row.w + 2.0,
                            ROW_H - 2.0,
                            rgb(0),
                            0.0,
                        );
                    }
                    self.draw_slot(ui, font, slot, row, elapsed);
                }
                if self.servers.is_empty() && self.lan_games().is_empty() {
                    font.draw_centered(
                        ui,
                        w / 2.0,
                        area.y + ROW_H + 12.0,
                        "Enter an address with Direct Connect or Add Server.",
                        rgb(GRAY),
                    );
                }
                if let Some(drag) = drag {
                    let line = area.y + drag.target as f32 * ROW_H;
                    ui.rect(area.x - 2.0, line - 1.0, area.w + 4.0, 2.0, rgb(WHITE), 0.0);
                    let row = Rect::new(
                        self.cursor.0 - drag.grab.0,
                        self.cursor.1 - drag.grab.1,
                        area.w,
                        ROW_H,
                    );
                    ui.rect(row.x, row.y, row.w, row.h, mako_render::rgba(0, 0.7), 0.0);
                    ui.stroke(row.x, row.y, row.w, row.h, rgb(DARK_GRAY), 0.0, 1.0);
                    self.draw_saved(ui, font, drag.row, row);
                }
            }
            Page::Edit {
                name,
                address,
                focus,
                index,
            } => {
                let title = if index.is_some() {
                    "Edit Server Info"
                } else {
                    "Add Server"
                };
                font.draw_centered(ui, w / 2.0, 17.0, title, rgb(WHITE));
                let fields = Self::fields(size, &self.page);
                font.draw(
                    ui,
                    fields[0].x,
                    fields[0].y - 12.0,
                    "Server Name",
                    rgb(GRAY),
                );
                name.draw(ui, font, fields[0], *focus == 0, blink);
                font.draw(
                    ui,
                    fields[1].x,
                    fields[1].y - 12.0,
                    "Server Address",
                    rgb(GRAY),
                );
                address.draw(ui, font, fields[1], *focus == 1, blink);
            }
            Page::Direct { address } => {
                font.draw_centered(ui, w / 2.0, 20.0, "Direct Connect", rgb(WHITE));
                let fields = Self::fields(size, &self.page);
                font.draw(
                    ui,
                    fields[0].x,
                    fields[0].y - 12.0,
                    "Server Address",
                    rgb(GRAY),
                );
                address.draw(ui, font, fields[0], true, blink);
            }
            Page::Connecting { target } | Page::LoadingTerrain { target } => {
                let dots = ".".repeat((elapsed / 400 % 4) as usize);
                let message = if matches!(self.page, Page::LoadingTerrain { .. }) {
                    "Waiting for spawn"
                } else {
                    "Connecting to the server"
                };
                font.draw_centered(
                    ui,
                    w / 2.0,
                    h / 2.0 - 30.0,
                    &format!("{message}{dots}"),
                    rgb(WHITE),
                );
                font.draw_centered(ui, w / 2.0, h / 2.0 - 15.0, target, rgb(GRAY));
            }
            Page::Worlds { selected } => {
                background(ui);
                let area = Self::list_area(size);
                ui.rect(
                    0.0,
                    area.y - 4.0,
                    w,
                    area.h + 8.0,
                    mako_render::rgba(0, 0.45),
                    0.0,
                );
                font.draw_centered(ui, w / 2.0, 12.0, "Select World", rgb(WHITE));
                for (i, world) in self.worlds.iter().enumerate() {
                    let y = area.y + i as f32 * ROW_H;
                    if y + ROW_H > area.y + area.h {
                        break;
                    }
                    if *selected == Some(i) {
                        ui.rect(
                            area.x - 2.0,
                            y - 2.0,
                            area.w + 4.0,
                            ROW_H,
                            rgb(DARK_GRAY),
                            0.0,
                        );
                        ui.rect(
                            area.x - 1.0,
                            y - 1.0,
                            area.w + 2.0,
                            ROW_H - 2.0,
                            rgb(0),
                            0.0,
                        );
                    }
                    let x = area.x + 4.0;
                    font.draw(ui, x, y + 1.0, &world.name, rgb(WHITE));
                    font.draw(ui, x, y + 12.0, &worlds_ui::detail(world), rgb(GRAY));
                    font.draw(ui, x, y + 23.0, &worlds_ui::mode_line(world), rgb(GRAY));
                }
                if self.worlds.is_empty() {
                    font.draw_centered(
                        ui,
                        w / 2.0,
                        area.y + 20.0,
                        "No worlds yet. Create one!",
                        rgb(GRAY),
                    );
                }
            }
            Page::Create {
                name, seed, focus, ..
            } => {
                background(ui);
                font.draw_centered(ui, w / 2.0, 12.0, "Create New World", rgb(WHITE));
                let fields = Self::fields(size, &self.page);
                font.draw(ui, fields[0].x, fields[0].y - 12.0, "World Name", rgb(GRAY));
                name.draw(ui, font, fields[0], *focus == 0, blink);
                font.draw(
                    ui,
                    fields[1].x,
                    fields[1].y - 12.0,
                    "Seed for the World Generator",
                    rgb(GRAY),
                );
                seed.draw(ui, font, fields[1], *focus == 1, blink);
                font.draw(
                    ui,
                    fields[1].x,
                    fields[1].y + 23.0,
                    "Leave blank for a random seed",
                    rgb(DARK_GRAY),
                );
            }
            Page::Rename { name, .. } => {
                background(ui);
                font.draw_centered(ui, w / 2.0, 20.0, "Rename World", rgb(WHITE));
                let fields = Self::fields(size, &self.page);
                font.draw(ui, fields[0].x, fields[0].y - 12.0, "World Name", rgb(GRAY));
                name.draw(ui, font, fields[0], true, blink);
            }
            Page::ConfirmDelete { name, .. } => {
                background(ui);
                dim(ui);
                font.draw_centered(
                    ui,
                    w / 2.0,
                    h / 6.0 + 20.0,
                    "Are you sure you want to delete this world?",
                    rgb(WHITE),
                );
                let shown: String = name.chars().take(40).collect();
                font.draw_centered(
                    ui,
                    w / 2.0,
                    h / 6.0 + 44.0,
                    &format!("'{shown}' will be lost forever."),
                    rgb(RED),
                );
                font.draw_centered(
                    ui,
                    w / 2.0,
                    h / 6.0 + 58.0,
                    "This cannot be undone.",
                    rgb(GRAY),
                );
            }
            Page::Eula { .. } => {
                background(ui);
                font.draw_centered(ui, w / 2.0, 14.0, "Minecraft EULA", rgb(WHITE));
                let mut y = 36.0;
                for paragraph in worlds_ui::EULA_TEXT {
                    for line in wrap(ui, font, paragraph, w - 60.0) {
                        font.draw_centered(ui, w / 2.0, y, &line, rgb(GRAY));
                        y += LINE;
                    }
                    y += 6.0;
                }
                font.draw_centered(ui, w / 2.0, y, mako_local::EULA_URL, rgb(0x5555ff));
            }
            Page::Preparing { status } => {
                background(ui);
                let dots = ".".repeat((now.elapsed().as_millis() / 400 % 4) as usize);
                font.draw_centered(
                    ui,
                    w / 2.0,
                    h / 2.0 - 30.0,
                    &format!("Preparing the world{dots}"),
                    rgb(WHITE),
                );
                font.draw_centered(ui, w / 2.0, h / 2.0 - 15.0, status, rgb(GRAY));
            }
            Page::Disconnected { kind, reason } => {
                background(ui);
                dim(ui);
                let lift = if self.reconnect_shown() { 24.0 } else { 0.0 };
                font.draw_centered(
                    ui,
                    w / 2.0,
                    h / 2.0 - 40.0 - lift,
                    &kind.title(lang),
                    rgb(GRAY),
                );
                let mut y = h / 2.0 - 20.0 - lift;
                for line in wrap(ui, font, reason, w - 40.0).into_iter().take(5) {
                    font.draw_centered(ui, w / 2.0, y, &line, rgb(WHITE));
                    y += LINE;
                }
            }
        }
        for item in self.items(size) {
            if title {
                let hover = item.rect.contains(self.cursor);
                widgets::title_button(
                    ui,
                    font,
                    item.rect,
                    &item.label,
                    item.enabled,
                    hover,
                    palette,
                );
            } else {
                widgets::button(ui, font, item.rect, &item.label, item.enabled, self.cursor);
            }
        }
    }

    fn draw_slot(&self, ui: &mut Ui, font: &BitmapFont, slot: usize, row: Rect, elapsed: u128) {
        if slot < self.servers.len() {
            self.draw_saved(ui, font, slot, row);
            self.draw_arrows(ui, slot, row);
        } else if slot == self.servers.len() {
            let dots = ".".repeat((elapsed / 400 % 4) as usize);
            let scanning = self
                .lang
                .get("lanServer.scanning")
                .unwrap_or("Scanning for games on your local network");
            font.draw(
                ui,
                row.x + 4.0,
                row.y + 12.0,
                &format!("{scanning}{dots}"),
                rgb(GRAY),
            );
        } else if let Some(index) = self.lan_slot(slot) {
            self.draw_lan(ui, font, &self.lan_games()[index], row);
        }
    }

    fn draw_saved(&self, ui: &mut Ui, font: &BitmapFont, index: usize, row: Rect) {
        let entry = &self.servers[index];
        let icon = self.pings.get(index).and_then(|slot| slot.icon);
        self.draw_icon(ui, icon, row);
        font.draw(ui, row.x + TEXT_X, row.y + 1.0, &entry.name, rgb(WHITE));
        self.draw_ping(ui, font, index, row);
    }

    fn draw_lan(&self, ui: &mut Ui, font: &BitmapFont, game: &lan::Game, row: Rect) {
        self.draw_icon(ui, self.default_icon, row);
        let x = row.x + TEXT_X;
        let title = self.lang.get("lanServer.title").unwrap_or("LAN World");
        font.draw(ui, x, row.y + 1.0, title, rgb(WHITE));
        font.draw(ui, x, row.y + 12.0, &game.motd, rgb(WHITE));
        font.draw(
            ui,
            x,
            row.y + 23.0,
            &game.address.to_string(),
            rgb(DARK_GRAY),
        );
    }

    fn draw_icon(&self, ui: &mut Ui, icon: Option<u16>, row: Rect) {
        let (x, y) = (row.x + ICON_X, row.y + 2.0);
        match icon {
            Some(slot) => ui.icon(x, y, ICON, ICON, slot, rgb(WHITE)),
            None => ui.rect(x, y, ICON, ICON, rgb(0x202020), 0.0),
        }
    }

    fn draw_arrows(&self, ui: &mut Ui, slot: usize, row: Rect) {
        if self.drag.is_some_and(|drag| drag.active) {
            return;
        }
        let icon = Rect::new(row.x + ICON_X, row.y + 2.0, ICON, ICON);
        if !icon.contains(self.cursor) {
            return;
        }
        let cx = icon.x + ICON / 2.0;
        if slot > 0 {
            ui.rect(
                icon.x,
                icon.y,
                ICON,
                ICON / 2.0,
                mako_render::rgba(0, 0.55),
                0.0,
            );
            arrow(ui, cx, icon.y + 5.0, true);
        }
        if slot + 1 < self.servers.len() {
            ui.rect(
                icon.x,
                icon.y + ICON / 2.0,
                ICON,
                ICON / 2.0,
                mako_render::rgba(0, 0.55),
                0.0,
            );
            arrow(ui, cx, icon.y + ICON / 2.0 + 5.0, false);
        }
    }

    fn draw_ping(&self, ui: &mut Ui, font: &BitmapFont, i: usize, row: Rect) {
        let x = row.x + TEXT_X;
        let y = row.y;
        let right = row.x + row.w - 4.0;
        match self.pings.get(i).map(|slot| &slot.ping) {
            Some(Ping::Online {
                motd,
                online,
                max,
                millis,
                version,
                protocol,
                favicon: _,
            }) => {
                let mut pen = x;
                for span in motd {
                    if pen > right - 10.0 {
                        break;
                    }
                    pen += font.draw(ui, pen, y + 12.0, &span.text, span.color);
                }
                let players = format!("{online}/{max}");
                let width = font.rendered_width(ui, &players);
                font.draw(ui, right - width - 14.0, y + 1.0, &players, rgb(GRAY));
                let (bars, color) = match millis {
                    m if *m < 150 => (5, 0x55ff55),
                    m if *m < 300 => (4, 0x55ff55),
                    m if *m < 600 => (3, 0xffff55),
                    m if *m < 1000 => (2, 0xffaa00),
                    _ => (1, RED),
                };
                for b in 0..5 {
                    let bh = 2.0 + b as f32 * 1.5;
                    let col = if b < bars { color } else { 0x404040 };
                    ui.rect(
                        right - 10.0 + b as f32 * 2.0,
                        y + 9.0 - bh,
                        1.5,
                        bh,
                        rgb(col),
                        0.0,
                    );
                }
                if *protocol != mako_protocol::PROTOCOL_VERSION {
                    font.draw(ui, x, y + 23.0, &format!("Version: {version}"), rgb(RED));
                } else {
                    font.draw(ui, x, y + 23.0, &format!("{millis} ms"), rgb(DARK_GRAY));
                }
            }
            Some(Ping::Failed(reason)) => {
                font.draw(ui, x, y + 12.0, "Can't connect to server", rgb(RED));
                let short: String = reason.chars().take(48).collect();
                font.draw(ui, x, y + 23.0, &short, rgb(DARK_GRAY));
            }
            _ => {
                font.draw(ui, x, y + 12.0, "Pinging...", rgb(DARK_GRAY));
            }
        }
    }
}

fn arrow(ui: &mut Ui, cx: f32, top: f32, up: bool) {
    for step in 0..5 {
        let width = 1.0 + step as f32 * 2.0;
        let y = if up {
            top + step as f32
        } else {
            top + 4.0 - step as f32
        };
        ui.rect(cx - width / 2.0, y, width, 1.0, rgb(WHITE), 0.0);
    }
}

fn wrap(ui: &mut Ui, font: &BitmapFont, text: &str, max: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let candidate = if line.is_empty() {
            word.to_string()
        } else {
            format!("{line} {word}")
        };
        if font.rendered_width(ui, &candidate) > max && !line.is_empty() {
            lines.push(std::mem::take(&mut line));
            line = word.to_string();
        } else {
            line = candidate;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, address: &str) -> ServerEntry {
        ServerEntry {
            name: name.into(),
            address: address.into(),
            icon: None,
        }
    }

    fn slots(pings: Vec<Ping>) -> Vec<Slot> {
        pings
            .into_iter()
            .enumerate()
            .map(|(id, ping)| Slot {
                id: id as u64,
                ping,
                icon: None,
            })
            .collect()
    }

    fn menu() -> Menu {
        let mut m = Menu::new("Tester");
        m.path = None;
        m.servers = vec![entry("Local test server", "127.0.0.1:25570")];
        m.pings = slots(vec![Ping::Pending]);
        m.next_id = 1;
        m
    }

    fn list_menu(names: &[&str]) -> Menu {
        let mut m = menu();
        m.servers = names
            .iter()
            .map(|name| entry(name, "127.0.0.1:25565"))
            .collect();
        m.pings = slots(vec![Ping::Pending; names.len()]);
        m.next_id = names.len() as u64;
        m.page = Page::Servers { selected: None };
        m
    }

    fn click_label(m: &mut Menu, size: (f32, f32), label: &str) -> Option<MenuEvent> {
        let item = m
            .items(size)
            .into_iter()
            .find(|i| i.label == label)
            .expect(label);
        m.set_cursor(item.rect.x + 2.0, item.rect.y + 2.0);
        m.click(size, &Arc::new(Translations::default()))
    }

    #[test]
    fn server_list_round_trips_and_survives_bad_files() {
        let dir = std::env::temp_dir().join(format!("mako-menu-test-{}", std::process::id()));
        let path = dir.join("servers.json");
        let list = vec![entry("A", "a.example:25565")];
        save_servers(Some(&path), &list);
        assert_eq!(load_servers(Some(&path)), list);
        std::fs::write(&path, "not json").unwrap();
        assert!(load_servers(Some(&path)).is_empty());
        assert!(load_servers(None).is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn title_to_add_server_to_list() {
        let size = (427.0, 240.0);
        let mut m = menu();
        assert_eq!(click_label(&mut m, size, "Multiplayer"), None);
        assert!(matches!(m.page, Page::Servers { selected: None }));
        click_label(&mut m, size, "Add Server");
        let lang = Arc::new(Translations::default());
        for c in "play.example.net".chars() {
            m.key(KeyCode::KeyA, Some(&c.to_string()), false, &lang);
        }
        m.key(KeyCode::Enter, None, false, &lang);
        assert_eq!(m.servers.len(), 2);
        assert_eq!(m.servers[1].address, "play.example.net");
        assert_eq!(m.servers[1].name, "Minecraft Server");
    }

    #[test]
    fn join_needs_a_selection_and_connects_with_username() {
        let size = (427.0, 240.0);
        let mut m = menu();
        let lang = Arc::new(Translations::default());
        m.open_servers(&lang);
        assert_eq!(click_label(&mut m, size, "Join Server"), None);
        m.key(KeyCode::ArrowDown, None, false, &lang);
        let Some(MenuEvent::Connect(target)) = click_label(&mut m, size, "Join Server") else {
            panic!("expected connect");
        };
        assert_eq!(
            (target.host.as_str(), target.port, target.name.as_str()),
            ("127.0.0.1", 25570, "Tester")
        );
        assert!(matches!(m.page, Page::Connecting { .. }));
        assert_eq!(
            m.key(KeyCode::Escape, None, false, &lang),
            Some(MenuEvent::CancelConnect)
        );
    }

    #[test]
    fn direct_connect_and_delete() {
        let size = (427.0, 240.0);
        let mut m = menu();
        let lang = Arc::new(Translations::default());
        m.open_servers(&lang);
        click_label(&mut m, size, "Direct Connect");
        m.key(KeyCode::KeyA, Some("localhost"), false, &lang);
        assert!(matches!(
            m.key(KeyCode::Enter, None, false, &lang),
            Some(MenuEvent::Connect(_))
        ));
        m.open_servers(&lang);
        m.key(KeyCode::ArrowDown, None, false, &lang);
        m.key(KeyCode::Delete, None, false, &lang);
        assert!(m.servers.is_empty());
    }

    #[test]
    fn every_page_draws() {
        let mut ui = Ui::new();
        let font = BitmapFont::from_atlas(&[]);
        let mut m = menu();
        m.pings = slots(vec![Ping::Failed("refused".into())]);
        let pages = [
            Page::Title,
            Page::Servers { selected: Some(0) },
            Page::Edit {
                index: Some(0),
                name: Field::new("A", 32),
                address: Field::new("b", 64),
                focus: 0,
            },
            Page::Direct {
                address: Field::new("x", 64),
            },
            Page::Connecting { target: "x".into() },
            Page::LoadingTerrain { target: "x".into() },
            Page::Disconnected {
                kind: DisconnectKind::Lost,
                reason: "Kicked for flying ".repeat(20),
            },
        ];
        for page in pages {
            m.page = page;
            ui.begin(854, 480, 2.0);
            m.draw(
                &mut ui,
                &font,
                Instant::now(),
                mako_mods::DEFAULT_ACCENT,
                &Arc::new(Translations::default()),
            );
        }
        assert!(wrap(&mut ui, &font, "a b c", 1000.0).len() == 1);
    }

    fn local_menu(name: &str) -> (Menu, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("mako-menu-sp-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let local = Local::official(&dir);
        (Menu::with_local("Tester", Some(local)), dir)
    }

    fn has_label(m: &Menu, size: (f32, f32), label: &str) -> bool {
        m.items(size).iter().any(|i| i.label == label)
    }

    fn lost_from_server(address_entry: usize) -> Menu {
        let lang = Arc::new(Translations::default());
        let mut m = menu();
        m.page = Page::Servers {
            selected: Some(address_entry),
        };
        assert!(matches!(
            m.act(Action::Join, &lang),
            Some(MenuEvent::Connect(_))
        ));
        m.page = Page::Disconnected {
            kind: DisconnectKind::Lost,
            reason: "Kicked for flying".into(),
        };
        m
    }

    #[test]
    fn reconnect_sits_above_back_and_rejoins_the_same_address_once() {
        let size = (427.0, 240.0);
        let lang = Arc::new(Translations::default());
        let mut m = lost_from_server(0);
        let items = m.items(size);
        let reconnect = items
            .iter()
            .find(|i| i.label == "Reconnect")
            .expect("reconnect");
        let back = items
            .iter()
            .find(|i| i.label == "Back to server list")
            .expect("back");
        assert_eq!(
            (reconnect.rect.w, reconnect.rect.h),
            (back.rect.w, back.rect.h)
        );
        assert_eq!(reconnect.rect.x, back.rect.x);
        assert_eq!(reconnect.rect.y + reconnect.rect.h + 4.0, back.rect.y);

        let Some(MenuEvent::Connect(target)) = click_label(&mut m, size, "Reconnect") else {
            panic!("expected connect");
        };
        assert_eq!((target.host.as_str(), target.port), ("127.0.0.1", 25570));
        assert!(matches!(m.page, Page::Connecting { ref target } if target == "127.0.0.1:25570"));
        assert_eq!(m.act(Action::Reconnect, &lang), None);
    }

    #[test]
    fn reconnect_is_hidden_in_singleplayer_without_a_server_and_when_the_server_disabled_it() {
        let size = (427.0, 240.0);
        let mut fresh = menu();
        fresh.page = Page::Disconnected {
            kind: DisconnectKind::Failed,
            reason: "Nope".into(),
        };
        assert!(!has_label(&fresh, size, "Reconnect"));

        let mut m = lost_from_server(0);
        assert!(has_label(&m, size, "Reconnect"));
        m.set_reconnect_allowed(false);
        assert!(!has_label(&m, size, "Reconnect"));
        assert!(has_label(&m, size, "Back to server list"));
        assert_eq!(
            m.act(Action::Reconnect, &Arc::new(Translations::default())),
            None
        );

        m.set_reconnect_allowed(true);
        m.from_local = true;
        assert!(!has_label(&m, size, "Reconnect"));
        assert!(has_label(&m, size, "Back to world list"));
    }

    #[test]
    fn creating_a_world_asks_for_the_eula_and_writes_nothing_before_the_click() {
        let size = (427.0, 240.0);
        let (mut m, dir) = local_menu("eula");
        click_label(&mut m, size, "Singleplayer");
        assert!(matches!(m.page, Page::Worlds { .. }));
        click_label(&mut m, size, "Create New World");
        assert!(matches!(m.page, Page::Create { .. }));
        click_label(&mut m, size, "Game Mode: Survival");
        click_label(&mut m, size, "Allow Cheats: OFF");
        assert_eq!(click_label(&mut m, size, "Create New World"), None);
        let Page::Eula { world } = m.page.clone() else {
            panic!("expected the EULA page");
        };
        let local = m.local().expect("local").clone();
        assert!(!local.eula().is_accepted());
        let info = local.worlds().get(&world).expect("world");
        assert_eq!(info.mode, GameMode::Hardcore);
        assert!(info.allow_cheats);
        assert!(!dir.join("worlds").join(&world).join("eula.txt").exists());
        assert_eq!(
            click_label(&mut m, size, "Read the EULA"),
            Some(MenuEvent::OpenUrl(mako_local::EULA_URL.into()))
        );
        assert!(!local.eula().is_accepted());
        click_label(&mut m, size, "Cancel");
        assert!(matches!(m.page, Page::Worlds { .. }));
        assert!(!local.eula().is_accepted());
        m.key(
            KeyCode::ArrowDown,
            None,
            false,
            &Arc::new(Translations::default()),
        );
        click_label(&mut m, size, "Play Selected World");
        let Some(MenuEvent::Launch(id, _)) = click_label(&mut m, size, "I Agree") else {
            panic!("expected a launch");
        };
        assert_eq!(id, world);
        assert!(local.eula().is_accepted());
        assert!(matches!(m.page, Page::Preparing { .. }));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_accepted_eula_goes_straight_to_the_launch_and_cancel_backs_out() {
        let size = (427.0, 240.0);
        let (mut m, dir) = local_menu("launch");
        m.local().expect("local").eula().accept().expect("accept");
        click_label(&mut m, size, "Singleplayer");
        click_label(&mut m, size, "Create New World");
        let Some(MenuEvent::Launch(..)) = click_label(&mut m, size, "Create New World") else {
            panic!("expected a launch");
        };
        m.set_status("Downloading Java: 5%".into());
        assert!(matches!(&m.page, Page::Preparing { status } if status.contains("5%")));
        let lang = Arc::new(Translations::default());
        assert_eq!(
            m.key(KeyCode::Escape, None, false, &lang),
            Some(MenuEvent::CancelLaunch)
        );
        assert!(matches!(m.page, Page::Worlds { .. }));
        assert_eq!(m.worlds.len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn worlds_can_be_renamed_and_deleted_only_after_confirming() {
        let size = (427.0, 240.0);
        let (mut m, dir) = local_menu("manage");
        let local = m.local().expect("local").clone();
        for name in ["One", "Two"] {
            let new = NewWorld {
                name: name.into(),
                ..NewWorld::default()
            };
            local.worlds().create(&new, 10).expect("create");
        }
        let lang = Arc::new(Translations::default());
        click_label(&mut m, size, "Singleplayer");
        assert_eq!(click_label(&mut m, size, "Delete"), None);
        assert!(matches!(m.page, Page::Worlds { selected: None }));
        m.key(KeyCode::ArrowDown, None, false, &lang);
        click_label(&mut m, size, "Rename");
        for _ in 0..3 {
            m.key(KeyCode::Backspace, None, false, &lang);
        }
        m.key(KeyCode::KeyA, Some("Renamed"), false, &lang);
        m.key(KeyCode::Enter, None, false, &lang);
        assert!(m.worlds.iter().any(|w| w.name == "Renamed"));
        m.key(KeyCode::ArrowDown, None, false, &lang);
        click_label(&mut m, size, "Delete");
        assert!(matches!(m.page, Page::ConfirmDelete { .. }));
        click_label(&mut m, size, "Cancel");
        assert_eq!(local.worlds().list().len(), 2);
        m.key(KeyCode::ArrowDown, None, false, &lang);
        click_label(&mut m, size, "Delete");
        assert_eq!(local.worlds().list().len(), 2);
        click_label(&mut m, size, "Delete");
        assert_eq!(local.worlds().list().len(), 1);
        assert!(matches!(m.page, Page::Worlds { .. }));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_demo_world_is_a_dev_option_and_singleplayer_comes_first() {
        let m = menu();
        let labels: Vec<String> = m
            .items((427.0, 240.0))
            .into_iter()
            .map(|i| i.label.into_owned())
            .collect();
        assert_eq!(labels[0], "Singleplayer");
        assert_eq!(labels[1], "Multiplayer");
        assert_eq!(labels.iter().any(|l| l == "Demo World"), DEV_WORLD);
    }

    #[test]
    fn singleplayer_pages_draw() {
        let mut ui = Ui::new();
        let font = BitmapFont::from_atlas(&[]);
        let (mut m, dir) = local_menu("draw");
        m.open_worlds();
        let pages = [
            Page::Worlds { selected: None },
            Page::Create {
                name: Field::new("A", 64),
                seed: Field::new("", 64),
                mode: 1,
                kind: 2,
                structures: false,
                cheats: true,
                focus: 1,
            },
            Page::Rename {
                id: "a".into(),
                name: Field::new("A", 64),
            },
            Page::ConfirmDelete {
                id: "a".into(),
                name: "A".into(),
            },
            Page::Eula { world: "a".into() },
            Page::Preparing { status: "x".into() },
        ];
        for page in pages {
            m.page = page;
            ui.begin(854, 480, 2.0);
            m.draw(
                &mut ui,
                &font,
                Instant::now(),
                mako_mods::DEFAULT_ACCENT,
                &Arc::new(Translations::default()),
            );
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn title_keeps_the_vanilla_button_layout() {
        let m = menu();
        let items = m.items((427.0, 240.0));
        let all: Vec<_> = items.iter().filter(|i| i.label != "Demo World").collect();
        let labels: Vec<_> = all.iter().map(|i| i.label.to_string()).collect();
        assert_eq!(
            labels,
            [
                "Singleplayer",
                "Multiplayer",
                "Themes",
                "Options...",
                "Quit Game"
            ]
        );
        assert_eq!(all[3].rect.y, all[4].rect.y);
        assert_eq!(all[3].rect.y - all[2].rect.y, 36.0);
        assert!(all[4].rect.y + BUTTON_H <= 240.0 - 13.0);
    }

    fn names(m: &Menu) -> Vec<&str> {
        m.servers.iter().map(|e| e.name.as_str()).collect()
    }

    fn solid_icon() -> Image {
        Image {
            width: favicon::SIZE,
            height: favicon::SIZE,
            rgba: vec![0x40; (favicon::SIZE * favicon::SIZE * 4) as usize],
        }
    }

    #[test]
    fn old_server_files_load_and_icons_round_trip() {
        let dir = std::env::temp_dir().join(format!("mako-menu-icons-{}", std::process::id()));
        let path = dir.join("servers.json");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, r#"[{"name":"A","address":"a.example:25565"}]"#).unwrap();
        let mut list = load_servers(Some(&path));
        assert_eq!(list.len(), 1);
        assert!(list[0].icon.is_none());
        save_servers(Some(&path), &list);
        assert!(!std::fs::read_to_string(&path).unwrap().contains("icon"));
        list[0].icon = Some("data:image/png;base64,AAAA".into());
        save_servers(Some(&path), &list);
        assert_eq!(load_servers(Some(&path)), list);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn moving_a_server_keeps_pings_and_icons_with_it() {
        let mut m = list_menu(&["A", "B", "C"]);
        m.lan_tried = true;
        for (i, reason) in ["a", "b", "c"].into_iter().enumerate() {
            m.pings[i].ping = Ping::Failed(reason.into());
        }
        m.pings[0].icon = Some(7);
        m.page = Page::Servers { selected: Some(0) };
        m.move_server(0, 2);
        assert_eq!(names(&m), ["B", "C", "A"]);
        assert!(matches!(&m.pings[2].ping, Ping::Failed(r) if r == "a"));
        assert_eq!(m.pings[2].icon, Some(7));
        assert_eq!(m.page, Page::Servers { selected: Some(2) });
        let id = m.pings[2].id;
        m.sender
            .send((m.generation, id, Ping::Failed("late".into())))
            .unwrap();
        m.poll(Instant::now());
        assert!(matches!(&m.pings[2].ping, Ping::Failed(r) if r == "late"));
        assert!(matches!(&m.pings[0].ping, Ping::Failed(r) if r == "b"));
    }

    #[test]
    fn results_from_an_old_generation_are_dropped() {
        let mut m = list_menu(&["A"]);
        m.lan_tried = true;
        let id = m.pings[0].id;
        m.sender
            .send((m.generation + 1, id, Ping::Failed("stale".into())))
            .unwrap();
        m.poll(Instant::now());
        assert!(matches!(m.pings[0].ping, Ping::Pending));
    }

    #[test]
    fn shift_arrows_move_the_selected_server() {
        let lang = Arc::new(Translations::default());
        let mut m = list_menu(&["A", "B", "C"]);
        m.page = Page::Servers { selected: Some(1) };
        m.key(KeyCode::ArrowUp, None, true, &lang);
        assert_eq!(names(&m), ["B", "A", "C"]);
        assert_eq!(m.page, Page::Servers { selected: Some(0) });
        m.key(KeyCode::ArrowUp, None, true, &lang);
        assert_eq!(names(&m), ["B", "A", "C"]);
        m.key(KeyCode::ArrowDown, None, true, &lang);
        assert_eq!(names(&m), ["A", "B", "C"]);
        assert_eq!(m.page, Page::Servers { selected: Some(1) });
        m.key(KeyCode::ArrowDown, None, false, &lang);
        assert_eq!(names(&m), ["A", "B", "C"]);
        assert_eq!(m.page, Page::Servers { selected: Some(2) });
    }

    #[test]
    fn dragging_a_row_moves_it_on_release() {
        let size = (427.0, 240.0);
        let lang = Arc::new(Translations::default());
        let mut m = list_menu(&["A", "B", "C"]);
        let area = Menu::list_area(size);
        let row = Menu::row_rect(area, 0);
        m.set_cursor(row.x + 60.0, row.y + 10.0);
        m.click(size, &lang);
        assert_eq!(m.page, Page::Servers { selected: Some(0) });
        m.set_cursor(row.x + 61.0, row.y + 11.0);
        m.drag_move(size);
        assert!(!m.drag.unwrap().active);
        m.release();
        assert_eq!(names(&m), ["A", "B", "C"]);
        m.last_click = None;
        m.set_cursor(row.x + 60.0, row.y + 10.0);
        m.click(size, &lang);
        let target = Menu::row_rect(area, 2);
        m.set_cursor(row.x + 60.0, target.y + 10.0);
        m.drag_move(size);
        let drag = m.drag.unwrap();
        assert!(drag.active);
        assert_eq!(drag.target, 2);
        m.release();
        assert_eq!(names(&m), ["B", "A", "C"]);
        assert!(m.drag.is_none());
        assert_eq!(m.page, Page::Servers { selected: Some(1) });
    }

    #[test]
    fn clicking_the_icon_arrows_moves_the_row() {
        let size = (427.0, 240.0);
        let lang = Arc::new(Translations::default());
        let mut m = list_menu(&["A", "B", "C"]);
        let area = Menu::list_area(size);
        let icon = Menu::icon_rect(area, 1);
        m.set_cursor(icon.x + 16.0, icon.y + 4.0);
        m.click(size, &lang);
        assert_eq!(names(&m), ["B", "A", "C"]);
        assert_eq!(m.page, Page::Servers { selected: Some(0) });
        let icon = Menu::icon_rect(area, 0);
        m.set_cursor(icon.x + 16.0, icon.y + 28.0);
        m.click(size, &lang);
        assert_eq!(names(&m), ["A", "B", "C"]);
        let icon = Menu::icon_rect(area, 0);
        m.set_cursor(icon.x + 16.0, icon.y + 4.0);
        m.click(size, &lang);
        assert_eq!(names(&m), ["A", "B", "C"]);
        assert_eq!(m.page, Page::Servers { selected: Some(0) });
        let icon = Menu::icon_rect(area, 2);
        m.set_cursor(icon.x + 16.0, icon.y + 28.0);
        m.click(size, &lang);
        assert_eq!(names(&m), ["A", "B", "C"]);
        assert_eq!(m.page, Page::Servers { selected: Some(2) });
    }

    #[test]
    fn lan_rows_join_but_cannot_be_edited_or_moved() {
        let size = (427.0, 240.0);
        let lang = Arc::new(Translations::default());
        let mut m = list_menu(&["A"]);
        let game = lan::Game::new("My World", "192.168.1.20:25565".parse().unwrap());
        m.lan = Some(Discovery::with_games(vec![game]));
        m.lan_tried = true;
        assert_eq!(m.slot_count(), 3);
        let area = Menu::list_area(size);
        let scanning = Menu::row_rect(area, 1);
        m.set_cursor(scanning.x + 60.0, scanning.y + 10.0);
        assert_eq!(m.click(size, &lang), None);
        assert_eq!(m.page, Page::Servers { selected: None });
        let row = Menu::row_rect(area, 2);
        m.set_cursor(row.x + 60.0, row.y + 10.0);
        m.click(size, &lang);
        assert_eq!(m.page, Page::Servers { selected: Some(2) });
        let items = m.items(size);
        for label in ["Edit", "Delete"] {
            assert!(!items.iter().find(|i| i.label == label).unwrap().enabled);
        }
        assert!(
            items
                .iter()
                .find(|i| i.label == "Join Server")
                .unwrap()
                .enabled
        );
        m.key(KeyCode::ArrowDown, None, true, &lang);
        assert_eq!(names(&m), ["A"]);
        m.key(KeyCode::Delete, None, false, &lang);
        assert_eq!(names(&m), ["A"]);
        let Some(MenuEvent::Connect(target)) = m.act(Action::Join, &lang) else {
            panic!("expected connect");
        };
        assert_eq!((target.host.as_str(), target.port), ("192.168.1.20", 25565));
        m.page = Page::Servers { selected: Some(2) };
        m.last_click = None;
        m.set_cursor(row.x + 60.0, row.y + 10.0);
        assert_eq!(m.click(size, &lang), None);
        assert!(matches!(m.click(size, &lang), Some(MenuEvent::Connect(_))));
    }

    #[test]
    fn lan_discovery_stops_when_the_page_closes() {
        let mut m = list_menu(&["A"]);
        let game = lan::Game::new("My World", "192.168.1.20:25565".parse().unwrap());
        m.set_lan_games(vec![game]);
        assert_eq!(m.lan_games().len(), 1);
        m.page = Page::Title;
        m.poll(Instant::now());
        assert!(m.lan.is_none());
        assert!(m.lan_games().is_empty());
    }

    #[test]
    fn a_ping_result_caches_the_icon_on_the_entry() {
        let mut m = list_menu(&["A"]);
        m.lan_tried = true;
        let url = favicon::data_url(&solid_icon()).unwrap();
        let id = m.pings[0].id;
        m.sender
            .send((
                m.generation,
                id,
                Ping::Online {
                    motd: Vec::new(),
                    online: 1,
                    max: 20,
                    millis: 12,
                    version: "1.8.9".into(),
                    protocol: mako_protocol::PROTOCOL_VERSION,
                    favicon: Some(url.clone()),
                },
            ))
            .unwrap();
        m.poll(Instant::now());
        assert_eq!(m.servers[0].icon.as_deref(), Some(url.as_str()));
        assert!(m.icons_dirty);
        assert!(matches!(m.pings[0].ping, Ping::Online { .. }));
    }

    #[test]
    fn icon_slots_are_reused_and_follow_the_row() {
        let mut m = list_menu(&["A", "B"]);
        m.servers[0].icon = Some(favicon::data_url(&solid_icon()).unwrap());
        m.icons_dirty = true;
        m.refresh_icons();
        assert_eq!(m.pings[0].icon, Some(0));
        assert_eq!(m.pings[1].icon, m.default_icon);
        let allocated = m.icons.next;
        m.refresh_icons();
        assert_eq!(m.icons.next, allocated);
        m.move_server(0, 1);
        assert_eq!(m.pings[1].icon, Some(0));
    }

    #[test]
    fn disconnect_title_falls_back_to_english() {
        let lang = Translations::default();
        assert_eq!(DisconnectKind::Lost.title(&lang), "Connection Lost");
        assert_eq!(
            DisconnectKind::Failed.title(&lang),
            "Failed to connect to the server"
        );
    }

    #[test]
    fn disconnect_title_reads_lang_keys() {
        let lang = Translations::parse(
            "disconnect.lost=Lost connection\nconnect.failed=Could not connect",
        );
        assert_eq!(DisconnectKind::Lost.title(&lang), "Lost connection");
        assert_eq!(DisconnectKind::Failed.title(&lang), "Could not connect");

        let partial = Translations::parse("disconnect.lost=Lost connection");
        assert_eq!(DisconnectKind::Lost.title(&partial), "Lost connection");
        assert_eq!(
            DisconnectKind::Failed.title(&partial),
            "Failed to connect to the server"
        );
    }

    #[test]
    fn options_button_opens_options_and_buttons_report_hover() {
        let mut m = menu();
        let size = (427.0, 240.0);
        assert!(!m.button_hovered(size));
        assert_eq!(
            click_label(&mut m, size, "Options..."),
            Some(MenuEvent::Options)
        );
        assert!(m.button_hovered(size));
        m.set_cursor(0.0, 0.0);
        assert!(!m.button_hovered(size));
    }
}
