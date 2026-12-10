use std::net::SocketAddr;
use std::sync::Arc;

use anyhow::{Context, Result};
use mako_assets::MinecraftDir;
use mako_integrated_server::v774::{
    FlatBlocks, HostConfig, LocalServer, SavesV774, ServerConfig, TcpHost, item_blocks,
};
use mako_world_v774::{BlockRegistry, ItemRegistry};

const VERSION_ID: &str = "1.21.11";

pub struct Hosted {
    host: TcpHost,
}

impl Hosted {
    pub fn address(&self) -> SocketAddr {
        self.host.local_addr()
    }
}

fn read_registries() -> Option<(BlockRegistry, Option<ItemRegistry>)> {
    let dir = MinecraftDir::locate().ok()?;
    let report = dir.blocks_report_path(VERSION_ID)?;
    let blocks = BlockRegistry::from_file(&report).ok()?;
    let items = ItemRegistry::from_file(&report.with_file_name("items.json")).ok();
    Some((blocks, items))
}

/// The 1.21.11 singleplayer worlds, next to the 1.8.9 `saves` folder.
pub fn saves() -> SavesV774 {
    SavesV774::new(
        MinecraftDir::locate()
            .ok()
            .map(|dir| dir.root().join("saves-1.21.11")),
    )
}

/// Opens a saved world and serves it on `config`. Dropping the result saves it.
pub fn open_world(folder: &str, config: HostConfig) -> Result<Hosted> {
    let (blocks, items) =
        read_registries().context("the 1.21.11 block and item lists are missing")?;
    let blocks = Arc::new(blocks);
    let items = Arc::new(items.unwrap_or_else(ItemRegistry::empty));
    let target = saves()
        .open_locked(folder, blocks.clone(), items)
        .with_context(|| format!("cannot open the world {folder}"))?;
    let flat = FlatBlocks::from_registry(&blocks);
    let server = LocalServer::spawn_saved(ServerConfig::default(), flat, target)
        .context("cannot start the server")?;
    let host = TcpHost::start(server, config)
        .with_context(|| format!("cannot listen on {}", config.bind))?;
    log::info!("1.21.11 world {folder} is open on {}", host.local_addr());
    Ok(Hosted { host })
}

pub fn start(config: HostConfig) -> Result<Hosted> {
    let (flat, server_config) = match read_registries() {
        Some((blocks, items)) => (
            FlatBlocks::from_registry(&blocks),
            ServerConfig {
                item_blocks: items
                    .map(|items| item_blocks(&items, &blocks))
                    .unwrap_or_default(),
                ..ServerConfig::default()
            },
        ),
        None => {
            log::warn!("no 1.21.11 reports found; the world uses default block ids");
            (FlatBlocks::default(), ServerConfig::default())
        }
    };
    let server = LocalServer::spawn(server_config, flat).context("cannot start the server")?;
    let host = TcpHost::start(server, config)
        .with_context(|| format!("cannot listen on {}", config.bind))?;
    log::info!("1.21.11 world is open on {}", host.local_addr());
    Ok(Hosted { host })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn the_hosted_world_answers_a_server_list_ping() {
        let hosted = start(HostConfig::localhost(0)).unwrap();
        assert!(hosted.address().ip().is_loopback());
        let status = mako_protocol::status::ping_version(
            "127.0.0.1",
            hosted.address().port(),
            Duration::from_secs(10),
            mako_protocol::ProtocolVersion::V1_21_11,
        )
        .unwrap();
        assert_eq!(status.version.protocol, 774);
    }
}
