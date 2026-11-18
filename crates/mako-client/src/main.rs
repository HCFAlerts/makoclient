mod achievements;
mod ambient;
mod animation;
mod anvil;
mod app;
mod banner_tex;
mod block_properties;
mod block_ticks;
mod book;
mod border_view;
mod boss;
mod bot;
mod brand;
mod chat;
mod chat_item;
mod chat_view;
mod clipboard;
mod containers;
mod crash;
mod crosshair;
mod debug_screen;
mod demo;
mod enchant_book;
mod enchant_ui;
mod favicon;
mod font;
mod fov;
#[cfg(feature = "frame-log")]
mod framelog;
mod framestats;
mod game_options;
mod gear;
mod hand;
mod headless;
mod heads;
mod health_tag;
mod hud;
mod hud_mods;
mod input;
mod items;
mod keybinds;
mod lan;
mod language;
mod limiter;
mod links;
mod local_windows;
mod lod_source;
mod map_view;
mod menu;
mod menu_theme;
mod mobs;
mod mod_menu;
mod mod_preview;
mod mods;
mod needles;
mod net;
mod options;
mod options_menu;
mod pack_menu;
mod packs;
mod particles;
mod pickup;
mod plugin_channels;
mod projectiles;
mod sandbox;
mod saves;
mod scoreboard_ui;
mod screenshot;
mod server_ui;
mod settings;
mod sign_editor;
mod sim;
mod skins;
mod snapshot;
mod sound;
mod statistics;
mod stats_data;
mod survival;
mod tab_complete;
mod text;
mod text_field;
mod tile_view;
mod titles;
mod tooltip;
mod unicode_font;
mod view;
mod view_bob;
mod view_hurt;
mod visual;
mod vitals;
mod wallpaper;
mod weather;
mod widgets;
mod world_screen;
mod world_sounds;

use anyhow::{Context, Result, bail};
use app::{App, Capture, Options};
use mako_auth::GameSession;
use net::Target;
use winit::event_loop::{ControlFlow, EventLoop};

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

const OFFLINE_ALLOWED: bool = cfg!(any(debug_assertions, feature = "dev"));

fn main() -> Result<()> {
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("info,wgpu_hal=off,wgpu_core=warn"),
    )
    .init();

    crash::install();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let value = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .map(String::as_str)
    };
    let session = if has("--session-from-stdin") {
        Some(
            GameSession::read_from(std::io::stdin().lock())
                .context("cannot read the session from the launcher")?,
        )
    } else {
        None
    };
    if session.is_none() && !OFFLINE_ALLOWED {
        bail!(
            "Start Mako Client from the launcher and sign in with a Microsoft account that owns Minecraft: Java Edition."
        );
    }
    let name = session
        .as_ref()
        .map_or(value("--name").unwrap_or("MakoDev"), |s| s.name.as_str());
    let connect = value("--connect")
        .map(|address| Target::parse(address, name))
        .transpose()?
        .map(|target| target.with_session(session.clone()));

    if let Some(path) = value("--screenshot") {
        let size = value("--size").unwrap_or("1280x720");
        let (width, height) = size
            .split_once('x')
            .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
            .filter(|&(w, h): &(u32, u32)| (1..=8192).contains(&w) && (1..=8192).contains(&h))
            .context("--size must look like 1280x720")?;
        let scene = snapshot::Scene {
            name: value("--scene"),
            cursor: value("--cursor").and_then(|v| {
                let (x, y) = v.split_once(',')?;
                Some((x.parse().ok()?, y.parse().ok()?))
            }),
            skin: value("--skin").map(std::path::Path::new),
            cape: value("--cape").map(std::path::Path::new),
        };
        return snapshot::run(std::path::Path::new(path), width, height, &scene);
    }

    if has("--headless") {
        let scenario_name = value("--bot");
        let route_path = value("--bot-route");
        let route = route_path
            .map(|path| bot::route::Route::load(std::path::Path::new(path)))
            .transpose()?;
        if connect.is_none() && scenario_name.is_none() && route.is_none() {
            bail!(
                "--headless needs --connect <host[:port]>, --bot <scenario> or --bot-route <file>"
            );
        }
        let scenario_name = scenario_name.unwrap_or("idle");
        let scenario = bot::Scenario::parse(scenario_name)?;
        let seconds = value("--seconds")
            .map(str::parse)
            .transpose()
            .context("invalid --seconds")?
            .unwrap_or(if route.is_some() { 600 } else { 15 });
        return headless::run(&headless::Config {
            target: connect.as_ref(),
            seconds,
            scenario,
            scenario_name: route_path.unwrap_or(scenario_name),
            route: route.as_ref(),
        });
    }

    let capture = value("--capture")
        .map(|path| -> Result<Capture> {
            let mut capture = Capture::new(path.into());
            if let Some(frames) = value("--capture-after") {
                capture.after_frames = frames.parse().context("invalid --capture-after")?;
            }
            capture.hold_tab = has("--capture-tab");
            capture.open_chat = has("--capture-chat");
            capture.perspective = match value("--capture-view") {
                Some("back") => view::Perspective::Back,
                Some("front") => view::Perspective::Front,
                _ => view::Perspective::First,
            };
            Ok(capture)
        })
        .transpose()?;

    let options = Options {
        smoke: has("--smoke"),
        checker: has("--checker"),
        vsync: !has("--no-vsync"),
        singleplayer: has("--singleplayer") && (OFFLINE_ALLOWED || session.is_some()),
        connect,
        name: name.to_string(),
        capture,
        session,
    };

    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App::new(options);
    event_loop.run_app(&mut app)?;
    app.finish()
}
