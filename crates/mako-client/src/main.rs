mod animation;
mod app;
mod bot;
mod chat;
mod containers;
mod demo;
mod font;
mod headless;
mod hud;
mod input;
mod item_icons;
mod menu;
mod net;
mod sim;
mod tooltip;
mod widgets;

use anyhow::{Context, Result, bail};
use app::{App, Options};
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

    let options = Options {
        smoke: has("--smoke"),
        checker: has("--checker"),
        vsync: !has("--no-vsync"),
        open_inventory: has("--open-inventory"),
        screenshot: value("--screenshot").map(|path| app::Screenshot {
            path: path.into(),
            frame: value("--screenshot-frame")
                .and_then(|v| v.parse().ok())
                .unwrap_or(300),
            cursor: value("--screenshot-cursor").and_then(|v| {
                let (x, y) = v.split_once(',')?;
                Some((x.parse().ok()?, y.parse().ok()?))
            }),
        }),
        connect,
        name: name.to_string(),
    };

    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App::new(options);
    event_loop.run_app(&mut app)?;
    app.finish()
}
