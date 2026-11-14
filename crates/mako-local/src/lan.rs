use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use mako_protocol::codec::read_var_int;
use mako_protocol::frame::FrameCodec;
use mako_protocol::packet::{Handshake, LoginStart, NextState, Packet};

use crate::error::{Error, Result};

const MULTICAST: (Ipv4Addr, u16) = (Ipv4Addr::new(224, 0, 2, 60), 4445);
const ANNOUNCE_EVERY: Duration = Duration::from_millis(1500);
const ACCEPT_EVERY: Duration = Duration::from_millis(25);
const LOGIN_TIMEOUT: Duration = Duration::from_secs(3);
const MAX_CONNECTIONS: usize = 16;
const PUMP_POLL: Duration = Duration::from_millis(200);

pub(crate) struct Lan {
    port: u16,
    stop: Sender<()>,
    worker: Option<JoinHandle<()>>,
}

struct Peer {
    client: TcpStream,
    worker: JoinHandle<()>,
}

impl Lan {
    pub(crate) fn start(server_port: u16, name: &str, host: &str) -> Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0))?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
        socket.set_multicast_ttl_v4(1)?;
        let message = announcement(name, port);
        socket.send_to(message.as_bytes(), MULTICAST)?;
        let backend = SocketAddr::from((Ipv4Addr::LOCALHOST, server_port));
        let (stop, stopped) = mpsc::channel();
        let host = host.to_owned();
        let worker = thread::Builder::new()
            .name("mako-lan".into())
            .spawn(move || {
                let mut last_announcement = Instant::now();
                let mut peers: Vec<Peer> = Vec::new();
                let closing = Arc::new(AtomicBool::new(false));
                while let Err(mpsc::RecvTimeoutError::Timeout) = stopped.recv_timeout(ACCEPT_EVERY)
                {
                    peers.retain(|peer| !peer.worker.is_finished());
                    while let Ok((client, _)) = listener.accept() {
                        if peers.len() == MAX_CONNECTIONS {
                            break;
                        }
                        if client.set_nonblocking(false).is_err() {
                            continue;
                        }
                        let Ok(worker_socket) = client.try_clone() else {
                            continue;
                        };
                        let host = host.clone();
                        let closing = Arc::clone(&closing);
                        if let Ok(worker) = thread::Builder::new()
                            .name("mako-lan-peer".into())
                            .spawn(move || {
                                let _ = relay(worker_socket, backend, &host, &closing);
                            })
                        {
                            peers.push(Peer { client, worker });
                        }
                    }
                    if last_announcement.elapsed() >= ANNOUNCE_EVERY {
                        let _ = socket.send_to(message.as_bytes(), MULTICAST);
                        last_announcement = Instant::now();
                    }
                }
                closing.store(true, Ordering::Relaxed);
                for peer in &peers {
                    let _ = peer.client.shutdown(Shutdown::Both);
                }
                for peer in peers {
                    let _ = peer.worker.join();
                }
            })?;
        Ok(Self {
            port,
            stop,
            worker: Some(worker),
        })
    }

    pub(crate) fn port(&self) -> u16 {
        self.port
    }
}

impl Drop for Lan {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn announcement(name: &str, port: u16) -> String {
    let name = name.replace(['[', ']'], "");
    format!("[MOTD]{name}[/MOTD][AD]{port}[/AD]")
}

fn read_login_frame(client: &mut TcpStream, deadline: Instant) -> Option<Vec<u8>> {
    let mut reader = io::BufReader::with_capacity(1, client);
    let len = usize::try_from(read_var_int(&mut reader).ok()?).ok()?;
    if !(1..=1024).contains(&len) {
        return None;
    }
    let mut bytes = vec![0; len];
    let mut unread = bytes.as_mut_slice();
    while !unread.is_empty() {
        let remaining = deadline.checked_duration_since(Instant::now())?;
        reader.get_ref().set_read_timeout(Some(remaining)).ok()?;
        let count = reader.read(unread).ok()?;
        if count == 0 {
            return None;
        }
        unread = &mut unread[count..];
    }
    Some(bytes)
}

fn read_opening(client: &mut TcpStream, host: &str) -> Option<Vec<u8>> {
    let codec = FrameCodec::new();
    let deadline = Instant::now() + LOGIN_TIMEOUT;
    let handshake = read_login_frame(client, deadline)?;
    let next = Handshake::decode(&handshake).ok()?.next_state;
    let mut opening = Vec::new();
    codec.encode(&handshake, &mut opening).ok()?;
    if next == NextState::Login {
        let login = read_login_frame(client, deadline)?;
        let name = LoginStart::decode(&login).ok()?.name;
        if !crate::session::valid_player_name(&name) || name.eq_ignore_ascii_case(host) {
            return None;
        }
        codec.encode(&login, &mut opening).ok()?;
    }
    Some(opening)
}

fn relay(
    mut client: TcpStream,
    backend: SocketAddr,
    host: &str,
    closing: &AtomicBool,
) -> io::Result<()> {
    client.set_read_timeout(Some(LOGIN_TIMEOUT))?;
    let Some(opening) = read_opening(&mut client, host) else {
        return Ok(());
    };
    client.set_read_timeout(Some(PUMP_POLL))?;
    let mut server = TcpStream::connect_timeout(&backend, LOGIN_TIMEOUT)?;
    server.set_read_timeout(Some(PUMP_POLL))?;
    server.write_all(&opening)?;
    let mut to_client = client.try_clone()?;
    let mut from_server = server.try_clone()?;
    thread::scope(|scope| {
        scope.spawn(|| {
            pump(&mut from_server, &mut to_client, closing);
            let _ = to_client.shutdown(Shutdown::Both);
            let _ = from_server.shutdown(Shutdown::Both);
        });
        pump(&mut client, &mut server, closing);
        let _ = server.shutdown(Shutdown::Both);
        let _ = client.shutdown(Shutdown::Both);
    });
    Ok(())
}

fn pump(from: &mut TcpStream, to: &mut TcpStream, closing: &AtomicBool) {
    let mut buffer = [0u8; 8192];
    while !closing.load(Ordering::Relaxed) {
        match from.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => {
                if to.write_all(&buffer[..count]).is_err() {
                    break;
                }
            }
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) => {}
            Err(_) => break,
        }
    }
}

pub(crate) fn validate_host(host: &str) -> Result<()> {
    if crate::session::valid_player_name(host) {
        Ok(())
    } else {
        Err(Error::World(
            "The host needs a valid Minecraft name to publish a LAN world.".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mako_protocol::packet::PROTOCOL_VERSION;

    fn opening(client: &mut TcpStream, name: &str) -> Vec<u8> {
        let address = client.peer_addr().unwrap();
        let codec = FrameCodec::new();
        let handshake = Handshake {
            protocol_version: PROTOCOL_VERSION,
            server_address: address.ip().to_string(),
            server_port: address.port(),
            next_state: NextState::Login,
        };
        let mut bytes = Vec::new();
        codec
            .encode(&handshake.encode().unwrap(), &mut bytes)
            .unwrap();
        codec
            .encode(
                &LoginStart { name: name.into() }.encode().unwrap(),
                &mut bytes,
            )
            .unwrap();
        client.write_all(&bytes).unwrap();
        bytes
    }

    #[test]
    fn lan_login_forwards_guests_and_rejects_host_impersonation() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        for (name, admitted) in [("Visitor", true), ("hOsT", false), ("Guest Name", false)] {
            let mut client = TcpStream::connect(addr).unwrap();
            let bytes = opening(&mut client, name);
            let (mut peer, _) = listener.accept().unwrap();
            assert_eq!(read_opening(&mut peer, "Host"), admitted.then_some(bytes));
        }
    }

    #[test]
    fn lan_relay_keeps_the_guest_connection_until_unpublish() {
        let backend = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let backend_port = backend.local_addr().unwrap().port();
        let lan = Lan::start(backend_port, "Testing world", "Host").unwrap();
        let port = lan.port();
        let mut guest = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        guest.set_read_timeout(Some(LOGIN_TIMEOUT)).unwrap();
        let expected = opening(&mut guest, "Visitor");
        let (mut upstream, _) = backend.accept().unwrap();
        upstream.set_read_timeout(Some(LOGIN_TIMEOUT)).unwrap();
        let mut relayed = vec![0; expected.len()];
        upstream.read_exact(&mut relayed).unwrap();
        assert_eq!(relayed, expected);
        upstream.write_all(b"server reply").unwrap();
        let mut response = [0; 12];
        guest.read_exact(&mut response).unwrap();
        assert_eq!(&response, b"server reply");
        drop(lan);
        assert!(matches!(guest.read(&mut response), Ok(0) | Err(_)));
        assert!(TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_err());
    }

    #[test]
    fn announces_the_listener_port_in_vanilla_format() {
        assert_eq!(
            announcement("Testing world", 51234),
            "[MOTD]Testing world[/MOTD][AD]51234[/AD]"
        );
    }
}
