use std::process::ExitCode;

use mako_protocol::v774::{self, ConnectOptions};

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let Some(host) = args.next() else {
        eprintln!("usage: configure <host> [port] [name]");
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
    let name = args.next().unwrap_or_else(|| "MakoTest".into());

    match v774::connect(&host, port, &name, 0, None, &ConnectOptions::default()) {
        Ok(session) => {
            println!(
                "profile: {} ({:032x})",
                session.profile.name, session.profile.uuid
            );
            println!(
                "server brand: {}",
                session.server_brand.as_deref().unwrap_or("?")
            );
            println!("registries: {}", session.registries.len());
            for registry in &session.registries {
                println!("  {} ({} entries)", registry.id, registry.entries.len());
            }
            println!("tag registries: {}", session.tags.len());
            println!("feature flags: {}", session.feature_flags.join(", "));
            session.close();
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
