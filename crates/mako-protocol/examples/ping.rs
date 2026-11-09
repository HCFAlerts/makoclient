use std::process::ExitCode;
use std::time::Duration;

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let Some(host) = args.next() else {
        eprintln!("usage: ping <host> [port]");
        return ExitCode::from(2);
    };
    let port = match args.next() {
        Some(p) => match p.parse::<u16>() {
            Ok(p) => p,
            Err(_) => {
                eprintln!("invalid port: {p}");
                return ExitCode::from(2);
            }
        },
        None => 25565,
    };

    match mako_protocol::status::ping(&host, port, Duration::from_secs(5)) {
        Ok(status) => {
            println!(
                "version: {} (protocol {})",
                status.version.name, status.version.protocol
            );
            println!("players: {}/{}", status.players.online, status.players.max);
            println!("motd: {}", status.motd());
            println!("latency: {} ms", status.latency.as_millis());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("ping failed: {e}");
            ExitCode::FAILURE
        }
    }
}
