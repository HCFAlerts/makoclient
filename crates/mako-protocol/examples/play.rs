use std::collections::BTreeMap;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use mako_protocol::v774::{self, ConnectOptions, PlayEvent};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(host) = args.first() else {
        eprintln!("usage: play <host> [port] [name] [seconds]");
        return ExitCode::from(2);
    };
    let port = args.get(1).and_then(|p| p.parse().ok()).unwrap_or(25565);
    let name = args.get(2).map_or("MakoTest", String::as_str);
    let seconds = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(40);
    let options = ConnectOptions::default();

    let session = match v774::connect(host, port, name, 0, None, &options) {
        Ok(session) => session,
        Err(e) => {
            eprintln!("configuration failed: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut play = match session.play() {
        Ok(play) => play,
        Err(e) => {
            eprintln!("cannot enter play: {e}");
            return ExitCode::FAILURE;
        }
    };
    let deadline = Instant::now() + Duration::from_secs(seconds);
    let mut other: BTreeMap<i32, usize> = BTreeMap::new();
    let mut chunks = 0;
    let code = loop {
        if Instant::now() > deadline {
            println!("stayed connected for {seconds} s");
            break ExitCode::SUCCESS;
        }
        match play.next_event(&options) {
            Ok(PlayEvent::Joined(login)) => println!(
                "joined: entity {}, {} worlds, view {}, game mode {}, dimension {}",
                login.entity_id,
                login.world_names.len(),
                login.view_distance,
                login.spawn.game_mode,
                login.spawn.dimension
            ),
            Ok(PlayEvent::Position(p)) => println!(
                "position {:?} yaw {} pitch {} (teleport {})",
                p.position, p.yaw, p.pitch, p.teleport_id
            ),
            Ok(PlayEvent::Chat { text, action_bar }) => {
                println!("{}: {text}", if action_bar { "action bar" } else { "chat" });
            }
            Ok(PlayEvent::ChunkBatch(size)) => chunks += size,
            Ok(PlayEvent::Reconfigured) => println!("reconfigured"),
            Ok(PlayEvent::Other(id)) => *other.entry(id).or_default() += 1,
            Err(e) => {
                println!("ended: {e}");
                break ExitCode::FAILURE;
            }
        }
    };
    println!("chunks received in batches: {chunks}");
    println!("other packets by id: {other:x?}");
    play.close();
    code
}
