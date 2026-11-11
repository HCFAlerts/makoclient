mod animation;
mod app;
mod boss;
mod bot;
mod chat;
mod chat_view;
mod demo;
mod font;
mod headless;
mod heads;
mod hud;
mod input;
mod links;
mod menu;
mod net;
mod scoreboard_ui;
mod screenshot;
mod server_ui;
mod sim;
mod text;
mod titles;
mod view;
mod widgets;

use anyhow::{Context, Result, bail};
use app::{App, Capture, Options};
use net::Target;
use winit::event_loop::{ControlFlow, EventLoop};

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> Result<()> {
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("info,wgpu_hal=off,wgpu_core=warn"),
    )
    .init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let value = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .map(String::as_str)
    };
    let name = value("--name").unwrap_or("MakoDev");
    let connect = value("--connect")
        .map(|address| Target::parse(address, name))
        .transpose()?;

    if has("--headless") {
        let scenario_name = value("--bot");
        if connect.is_none() && scenario_name.is_none() {
            bail!("--headless needs --connect <host[:port]> or --bot <scenario>");
        }
        let scenario_name = scenario_name.unwrap_or("idle");
        let scenario = bot::Scenario::parse(scenario_name)?;
        let seconds = value("--seconds")
            .map(str::parse)
            .transpose()
            .context("invalid --seconds")?
            .unwrap_or(15);
        return headless::run(&headless::Config {
            target: connect.as_ref(),
            seconds,
            scenario,
            scenario_name,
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
        connect,
        name: name.to_string(),
        capture,
    };

    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App::new(options);
    event_loop.run_app(&mut app)?;
    app.finish()
}
