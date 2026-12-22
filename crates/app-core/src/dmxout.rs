//! Sending DMX frames (Art-Net / sACN) over UDP on the local network.
//! Off unless the operator turns it on in the screen; the address guard lives
//! in `cablepath_showctl::dmx::encode`. Packet layouts UNVERIFIED on real gear.

use cablepath_app_dto::FrameDto;
use cablepath_showctl::dmx::{Datagram, encode};
pub use cablepath_showctl::osc::FLASHBACK_PORT;
use std::collections::HashMap;
use std::net::{SocketAddrV4, UdpSocket};

pub struct DmxSender {
    socket: UdpSocket,
    cid: [u8; 16],
    seq: HashMap<(bool, u16), u8>,
    /// Where datagrams go instead of the real address (tests only).
    redirect: Option<SocketAddrV4>,
}

/// A source id that stays the same for the life of the process.
fn random_cid() -> [u8; 16] {
    use std::hash::{BuildHasher, Hasher};
    let mut cid = [0u8; 16];
    for chunk in cid.chunks_mut(8) {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u8(1);
        chunk.copy_from_slice(&h.finish().to_le_bytes());
    }
    cid
}

impl DmxSender {
    pub fn new() -> Result<Self, String> {
        let socket = UdpSocket::bind("0.0.0.0:0")
            .map_err(|e| format!("Sortie réseau indisponible : {e}"))?;
        socket
            .set_broadcast(true)
            .map_err(|e| format!("Sortie réseau indisponible : {e}"))?;
        Ok(Self {
            socket,
            cid: random_cid(),
            seq: HashMap::new(),
            redirect: None,
        })
    }

    #[doc(hidden)]
    pub fn redirect_to(&mut self, addr: SocketAddrV4) {
        self.redirect = Some(addr);
    }

    /// Send every frame. Returns how many were sent; the first refusal or
    /// network error stops the batch and is returned as French text.
    pub fn send(&mut self, frames: &[FrameDto]) -> Result<usize, String> {
        let mut sent = 0;
        for f in frames {
            let spec = cablepath_app_dto::showcontrol::spec(&f.protocol, f.universe, &f.host)
                .ok_or_else(|| "Univers ou protocole illisible.".to_string())?;
            let key = (
                matches!(spec.protocol, cablepath_showctl::Protocol::ArtNet),
                spec.universe,
            );
            let n = self.seq.entry(key).or_insert(0);
            // sACN sequence 0 is valid; Art-Net 0 means "no sequencing", so skip it.
            *n = n.wrapping_add(1);
            if *n == 0 {
                *n = 1;
            }
            let Datagram { addr, bytes } = encode(&spec, *n, self.cid, &f.data)?;
            let to = self.redirect.unwrap_or(addr);
            self.socket
                .send_to(&bytes, to)
                .map_err(|e| format!("Envoi vers {addr} impossible : {e}"))?;
            sent += 1;
        }
        Ok(sent)
    }
}

/// Sends OSC messages to Flashback on this machine (or another host on the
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

/// Flashback's default OSC feedback port.
pub const FEEDBACK_PORT: u16 = 53101;

/// Listens for Flashback's `/showplayer/...` feedback. Non-blocking: call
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
