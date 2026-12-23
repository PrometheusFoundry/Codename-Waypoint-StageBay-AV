//! Sending DMX frames (Art-Net / sACN) over UDP on the local network.
//! Off unless the operator turns it on in the screen; the address guard lives
//! in `cablepath_showctl::dmx::destination`. Packet layouts UNVERIFIED on real gear.

use cablepath_app_dto::FrameDto;
pub use cablepath_showctl::osc::MEDIA_SERVER_OSC_PORT;
pub use cablepath_showctl::wire::Shared;
use cablepath_showctl::wire::{self, Part};
use std::net::{SocketAddrV4, UdpSocket};

/// The Cues page's way to the lighting output it shares with StageBay Media Server.
#[derive(Default)]
pub struct DmxSender(Shared);

impl DmxSender {
    pub fn new(wire: Shared) -> Self {
        Self(wire)
    }

    #[doc(hidden)]
    pub fn redirect_to(&mut self, addr: SocketAddrV4) {
        self.0.lock().unwrap().redirect = Some(addr.into());
    }

    /// Send every frame. Returns how many were sent; the first refusal or
    /// network error stops the batch and is returned as French text.
    pub fn send(&self, frames: &[FrameDto]) -> Result<usize, String> {
        for f in frames {
            let spec = cablepath_app_dto::showcontrol::spec(&f.protocol, f.universe, &f.host)
                .filter(|s| s.valid() && (1..=512).contains(&f.data.len()))
                .ok_or_else(|| "Univers ou protocole illisible.".to_string())?;
            let to = cablepath_showctl::dmx::destination(&spec)?;
            let frame = wire::Send {
                protocol: spec.protocol,
                universe: spec.universe,
                to: to.into(),
                priority: 100,
                data: &f.data,
            };
            self.0
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .send(Part::Cues, &frame)
                .map_err(|e| format!("Envoi vers {to} impossible : {e}"))?;
        }
        Ok(frames.len())
    }
}

/// Sends OSC messages to StageBay Media Server on this machine (or another host on the
/// local network). Off unless the operator turns it on in the screen.
pub struct OscSender {
    socket: UdpSocket,
}

impl OscSender {
    pub fn new() -> Result<Self, String> {
        let socket =
            UdpSocket::bind("0.0.0.0:0").map_err(|e| format!("Sortie OSC indisponible : {e}"))?;
        Ok(Self { socket })
    }

    /// Send one message to `host:port` (an IPv4 literal on the local network;
    /// empty host means this machine). Returns where it went.
    pub fn send(
        &self,
        host: &str,
        port: u16,
        address: &str,
        args: &[String],
    ) -> Result<SocketAddrV4, String> {
        let bytes = cablepath_showctl::osc::encode(address, args)?;
        let host = if host.trim().is_empty() {
            "127.0.0.1"
        } else {
            host.trim()
        };
        let ip: std::net::Ipv4Addr = host.parse().map_err(|_| {
            format!("Adresse « {host} » refusée : entrez une adresse IPv4 (pas de nom d'hôte).")
        })?;
        if !cablepath_showctl::dmx::is_local(ip) || ip.is_broadcast() {
            return Err(format!(
                "Adresse {ip} refusée : OSC reste sur le réseau local."
            ));
        }
        let to = SocketAddrV4::new(ip, port);
        self.socket
            .send_to(&bytes, to)
            .map_err(|e| format!("Envoi OSC vers {to} impossible : {e}"))?;
        Ok(to)
    }
}

/// StageBay Media Server's default OSC feedback port.
pub const FEEDBACK_PORT: u16 = 53101;

/// Listens for StageBay Media Server's `/showplayer/...` feedback. Non-blocking: call
/// `poll` on a timer. Binds to this machine only unless given a local address.
pub struct OscListener {
    socket: UdpSocket,
    status: cablepath_showctl::oscin::PlayerStatus,
    /// Malformed packets dropped so far.
    pub dropped: u32,
}

impl OscListener {
    pub fn bind(host: &str, port: u16) -> Result<Self, String> {
        let host = if host.trim().is_empty() {
            "127.0.0.1"
        } else {
            host.trim()
        };
        let ip: std::net::Ipv4Addr = host.parse().map_err(|_| {
            format!("Adresse « {host} » refusée : entrez une adresse IPv4 (pas de nom d'hôte).")
        })?;
        if !(ip.is_loopback() || ip.is_unspecified() || cablepath_showctl::dmx::is_local(ip)) {
            return Err(format!(
                "Adresse {ip} refusée : OSC reste sur le réseau local."
            ));
        }
        let socket = UdpSocket::bind(SocketAddrV4::new(ip, port))
            .map_err(|e| format!("Écoute OSC sur {ip}:{port} impossible : {e}"))?;
        socket
            .set_nonblocking(true)
            .map_err(|e| format!("Écoute OSC impossible : {e}"))?;
        Ok(Self {
            socket,
            status: Default::default(),
            dropped: 0,
        })
    }

    pub fn local_port(&self) -> u16 {
        self.socket.local_addr().map(|a| a.port()).unwrap_or(0)
    }

    /// Read everything waiting. Returns the status when something changed.
    pub fn poll(&mut self) -> Option<&cablepath_showctl::oscin::PlayerStatus> {
        let mut changed = false;
        let mut buf = [0u8; 65536];
        while let Ok(n) = self.socket.recv(&mut buf) {
            match cablepath_showctl::oscin::decode(&buf[..n]) {
                Ok(msgs) => {
                    for m in &msgs {
                        let before = self.status.clone();
                        if self.status.apply(m) && self.status != before {
                            changed = true;
                        }
                    }
                }
                Err(_) => self.dropped += 1,
            }
        }
        changed.then_some(&self.status)
    }

    pub fn status(&self) -> &cablepath_showctl::oscin::PlayerStatus {
        &self.status
    }
}
