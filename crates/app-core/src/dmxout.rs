//! Sending DMX frames (Art-Net / sACN) over UDP on the local network.
//! Off unless the operator turns it on in the screen; the address guard lives
//! in `cablepath_showctl::dmx::encode`. Packet layouts UNVERIFIED on real gear.

use cablepath_app_dto::FrameDto;
use cablepath_showctl::dmx::{Datagram, encode};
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
