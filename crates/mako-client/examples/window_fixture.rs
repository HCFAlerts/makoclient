//! Minimal offline server for checking inventory and container windows by hand.
//!
//! `cargo run -p mako-client --example window_fixture -- 25580`, then
//! `cargo run -p mako-client -- --connect localhost:25580`. It sends a player kit, opens a
//! chest window six seconds after joining and answers every window click with an accepted
//! transaction, printing the clicks it receives.

use std::io::Write;
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use mako_protocol::packet::{LoginSuccess, packet_id};
use mako_protocol::play::clientbound::{
    ConfirmTransaction, JoinGame, KeepAlive, PlayerPositionAndLook, SetSlot, WindowItems,
};
use mako_protocol::play::window::{ClickWindow, OpenWindow};
use mako_protocol::{FrameCodec, Packet};
use mako_world::{Enchantment, ItemStack};

const OPEN_AFTER: Duration = Duration::from_secs(6);
const KEEP_ALIVE_EVERY: Duration = Duration::from_secs(10);

fn stack(item: u16, count: u8, damage: i16, ench: &[(i16, i16)]) -> Option<ItemStack> {
    Some(ItemStack {
        item,
        count,
        damage,
        enchantments: ench
            .iter()
            .map(|&(id, level)| Enchantment { id, level })
            .collect(),
        tag_hash: if ench.is_empty() { 0 } else { 1 },
        raw_tag: None,
        dye: None,
        skull_owner: None,
    })
}

fn send<P: Packet>(stream: &mut TcpStream, codec: &FrameCodec, packet: &P) -> Result<()> {
    let mut out = Vec::new();
    codec.encode(&packet.encode()?, &mut out)?;
    stream.write_all(&out)?;
    Ok(())
}

fn kit() -> Vec<Option<ItemStack>> {
    let mut items = vec![None; 45];
    items[36] = stack(276, 1, 120, &[(16, 5), (20, 2)]);
    items[37] = stack(261, 1, 40, &[(48, 3)]);
    items[38] = stack(322, 3, 1, &[]);
    items[39] = stack(1, 64, 0, &[]);
    items[40] = stack(5, 32, 0, &[]);
    items[41] = stack(35, 16, 14, &[]);
    items[42] = stack(262, 64, 0, &[]);
    items[43] = stack(373, 1, 8226, &[]);
    items[44] = stack(364, 12, 0, &[]);
    items[5] = stack(310, 1, 20, &[(0, 4)]);
    items[6] = stack(311, 1, 0, &[]);
    items[9] = stack(2, 64, 0, &[]);
    items[10] = stack(17, 64, 1, &[]);
    items[11] = stack(54, 8, 0, &[]);
    items[12] = stack(61, 4, 0, &[]);
    items[13] = stack(263, 16, 0, &[]);
    items[14] = stack(351, 5, 4, &[]);
    items[15] = stack(264, 7, 0, &[]);
    items
}

fn chest() -> Vec<Option<ItemStack>> {
    let mut items = vec![None; 63];
    items[0] = stack(1, 64, 0, &[]);
    items[1] = stack(4, 32, 0, &[]);
    items[2] = stack(267, 1, 0, &[]);
    items[3] = stack(260, 16, 0, &[]);
    items[9] = stack(368, 16, 0, &[]);
    items[10] = stack(332, 16, 0, &[]);
    items[11] = stack(276, 1, 0, &[(16, 2)]);
    items[12] = stack(35, 64, 3, &[]);
    items[13] = stack(95, 12, 5, &[]);
    items[14] = stack(44, 8, 3, &[]);
    items[26] = stack(138, 1, 0, &[]);
    let player = kit();
    items[27..54].clone_from_slice(&player[9..36]);
    items[54..63].clone_from_slice(&player[36..45]);
    items
}

fn serve(stream: &mut TcpStream) -> Result<()> {
    let codec = FrameCodec::new();
    codec.read_frame(stream)?;
    codec.read_frame(stream)?;
    send(
        stream,
        &codec,
        &LoginSuccess {
            uuid: "00000000-0000-3000-8000-000000000001".into(),
            name: "Fixture".into(),
        },
    )?;
    send(
        stream,
        &codec,
        &JoinGame {
            entity_id: 1,
            gamemode: 0,
            dimension: 0,
            difficulty: 0,
            max_players: 1,
            level_type: "flat".into(),
            reduced_debug_info: false,
        },
    )?;
    send(
        stream,
        &codec,
        &PlayerPositionAndLook {
            x: 0.5,
            y: 70.0,
            z: 0.5,
            yaw: 0.0,
            pitch: 0.0,
            flags: 0,
        },
    )?;
    send(
        stream,
        &codec,
        &WindowItems {
            window_id: 0,
            items: kit(),
        },
    )?;
    stream.set_read_timeout(Some(Duration::from_millis(200)))?;
    let started = Instant::now();
    let mut opened = false;
    let mut last_alive = Instant::now();
    loop {
        if !opened && started.elapsed() >= OPEN_AFTER {
            opened = true;
            send(
                stream,
                &codec,
                &OpenWindow {
                    window_id: 1,
                    window_type: "minecraft:container".into(),
                    title: "{\"text\":\"Kit menu\"}".into(),
                    slot_count: 27,
                    horse_entity_id: None,
                },
            )?;
            send(
                stream,
                &codec,
                &WindowItems {
                    window_id: 1,
                    items: chest(),
                },
            )?;
            send(
                stream,
                &codec,
                &SetSlot {
                    window_id: 1,
                    slot: 5,
                    item: stack(322, 1, 1, &[]),
                },
            )?;
        }
        if last_alive.elapsed() >= KEEP_ALIVE_EVERY {
            last_alive = Instant::now();
            send(stream, &codec, &KeepAlive { id: 1 })?;
        }
        match codec.read_frame(stream) {
            Ok(payload) => {
                if packet_id(&payload)? == ClickWindow::ID {
                    let click = ClickWindow::decode(&payload)?;
                    println!(
                        "click window {} slot {} button {} mode {} action {}",
                        click.window_id, click.slot, click.button, click.mode, click.action
                    );
                    send(
                        stream,
                        &codec,
                        &ConfirmTransaction {
                            window_id: click.window_id as i8,
                            action: click.action,
                            accepted: true,
                        },
                    )?;
                }
            }
            Err(mako_protocol::Error::Io(e))
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(error) => return Err(error).context("client left"),
        }
    }
}

fn main() -> Result<()> {
    let port: u16 = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(25580);
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    println!("window fixture listening on 127.0.0.1:{port}");
    let (mut stream, _) = listener.accept()?;
    serve(&mut stream)
}
