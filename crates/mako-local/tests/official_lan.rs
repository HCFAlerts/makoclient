#![allow(clippy::unwrap_used)]

use std::net::{Ipv4Addr, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use mako_local::{LanMode, LocalServer, ServerConfig, StopOutcome, Timeouts, server::free_port};
use mako_protocol::client::{Connection, ServerEvent, connect_offline};
use mako_protocol::play::{ClientPacket, serverbound::ClientStatus};

fn wait_for(connection: &Connection, predicate: impl Fn(&ServerEvent) -> bool) -> ServerEvent {
    let end = Instant::now() + Duration::from_secs(15);
    loop {
        let event = connection
            .recv_timeout(end.saturating_duration_since(Instant::now()))
            .unwrap();
        if predicate(&event) {
            return event;
        }
    }
}

#[test]
#[ignore = "requires an official 1.8.9 server jar and an accepted EULA in a temporary server directory"]
fn publishes_the_running_java_server_and_reads_its_statistics() {
    let config = ServerConfig {
        java: std::env::var_os("MAKO_PAUSE_ORACLE_JAVA")
            .map_or_else(|| PathBuf::from("java"), PathBuf::from),
        jar: std::env::var_os("MAKO_PAUSE_ORACLE_JAR").unwrap().into(),
        log_config: std::env::var_os("MAKO_PAUSE_ORACLE_LOG").unwrap().into(),
        world_dir: std::env::var_os("MAKO_PAUSE_ORACLE_WORLD").unwrap().into(),
        memory_mb: 512,
    };
    let port = free_port().unwrap();
    std::fs::write(
        config.world_dir.join("server.properties"),
        format!("server-ip=127.0.0.1\nserver-port={port}\nonline-mode=false\nsnooper-enabled=false\nmax-tick-time=-1\nlevel-type=FLAT\nlevel-seed=47\nop-permission-level=2\n"),
    ).unwrap();

    let mut local =
        LocalServer::start(&config, port, Timeouts::default(), &AtomicBool::new(false)).unwrap();
    let host = connect_offline("127.0.0.1", port, "MakoHost").unwrap();
    wait_for(&host, |event| {
        matches!(event, ServerEvent::Joined { gamemode: 0, .. })
    });

    local
        .send("achievement give achievement.mineWood MakoHost")
        .unwrap();
    let unlock = wait_for(
        &host,
        |event| matches!(event, ServerEvent::Statistics(entries) if entries.iter().any(|(name, value)| name == "achievement.mineWood" && *value == 1)),
    );
    assert!(matches!(unlock, ServerEvent::Statistics(_)));
    host.send(ClientPacket::ClientStatus(ClientStatus {
        action: ClientStatus::REQUEST_STATS,
    }))
    .unwrap();
    let response = wait_for(&host, |event| matches!(event, ServerEvent::Statistics(_)));
    assert!(matches!(response, ServerEvent::Statistics(_)));

    local.set_paused(true).unwrap();
    let lan_port = local.publish("MakoHost", LanMode::Creative, true).unwrap();
    assert_ne!(lan_port, port);
    assert!(!local.is_paused());
    assert!(connect_offline("127.0.0.1", lan_port, "mAKOhOST").is_err());
    let guest = connect_offline("127.0.0.1", lan_port, "LanGuest").unwrap();
    wait_for(&guest, |event| matches!(event, ServerEvent::Joined { .. }));
    local
        .sync_lan_guests(["MakoHost", "LanGuest"].into_iter())
        .unwrap();
    wait_for(
        &guest,
        |event| matches!(event, ServerEvent::GameState { reason: 3, value } if *value == 1.0),
    );
    guest
        .send(ClientPacket::Chat(mako_protocol::play::serverbound::Chat {
            message: "/time set day".into(),
        }))
        .unwrap();
    wait_for(
        &guest,
        |event| matches!(event, ServerEvent::Chat(text, _) if text.contains("commands.time.set")),
    );

    assert_eq!(local.stop(), StopOutcome::Clean);
    assert!(TcpStream::connect((Ipv4Addr::LOCALHOST, lan_port)).is_err());
}
