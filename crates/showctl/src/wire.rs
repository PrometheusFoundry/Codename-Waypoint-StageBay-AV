//! The one place lighting leaves StageBay: one socket, one sACN source id and
//! one sequence per universe, for the Cues page and for MediaServer's light cues.
//!
//! Two parts that drive the same universe are merged here, the highest level
//! winning channel by channel. Sent apart under one source id, their frames
//! would take turns on the lamps.

use crate::Protocol;
use crate::dmx::{artnet_packet, sacn_packet};
use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Both parts repeat every universe once a second. One that has been silent
/// this long (E1.31's network data loss timeout) no longer counts.
const SILENT: Duration = Duration::from_millis(2500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Cues,
    MediaServer,
}

/// One frame, already checked: 1 to 512 levels for a universe in range.
#[derive(Clone, Copy, Debug)]
pub struct Send<'a> {
    pub protocol: Protocol,
    pub universe: u16,
    pub to: SocketAddr,
    /// sACN only; between two parts the higher one wins the whole universe.
    pub priority: u8,
    pub data: &'a [u8],
}

struct Held {
    at: Instant,
    priority: u8,
    data: Vec<u8>,
}

#[derive(Default)]
struct Universe {
    parts: [Option<Held>; 2],
    /// Frames end at the last lit channel. A frame shorter than the one before
    /// would leave a receiver holding the channels it no longer names.
    longest: usize,
}

pub struct Wire {
    socket: Option<UdpSocket>,
    cid: [u8; 16],
    seqs: HashMap<(Protocol, u16), u8>,
    universes: HashMap<(Protocol, u16, SocketAddr), Universe>,
    /// Where packets go instead of the real address (tests only).
    #[doc(hidden)]
    pub redirect: Option<SocketAddr>,
}

pub type Shared = Arc<Mutex<Wire>>;

impl Default for Wire {
    fn default() -> Self {
        use std::hash::{BuildHasher, Hasher};
        let mut cid = [0u8; 16];
        for chunk in cid.chunks_mut(8) {
            let h = std::collections::hash_map::RandomState::new().build_hasher();
            chunk.copy_from_slice(&h.finish().to_le_bytes());
        }
        Self {
            socket: None,
            cid,
            seqs: HashMap::new(),
            universes: HashMap::new(),
            redirect: None,
        }
    }
}

impl Wire {
    /// The packet for this frame, merged with what the other part holds.
    fn packet(&mut self, part: Part, f: &Send, now: Instant) -> Vec<u8> {
        let u = self
            .universes
            .entry((f.protocol, f.universe, f.to))
            .or_default();
        u.parts[part as usize] = Some(Held {
            at: now,
            priority: f.priority,
            data: f.data.to_vec(),
        });
        let live = || {
            let held = u.parts.iter().flatten();
            held.filter(|h| now.duration_since(h.at) < SILENT)
        };
        let priority = live().map(|h| h.priority).max().unwrap_or(f.priority);
        let on_top = || live().filter(|h| h.priority == priority);
        let len = on_top().map(|h| h.data.len()).max().unwrap_or(0);
        let mut data = vec![0; len.max(u.longest)];
        for h in on_top() {
            for (to, from) in data.iter_mut().zip(&h.data) {
                *to = (*to).max(*from);
            }
        }
        u.longest = data.len();
        // Art-Net reads 0 as "not numbered", so both count 1 to 255.
        let seq = self.seqs.entry((f.protocol, f.universe)).or_insert(0);
        *seq = *seq % 255 + 1;
        match f.protocol {
            Protocol::ArtNet => artnet_packet(f.universe, *seq, &data),
            Protocol::Sacn => sacn_packet(f.universe, *seq, self.cid, "StageBay", priority, &data),
        }
    }

    pub fn send(&mut self, part: Part, f: &Send) -> std::io::Result<()> {
        let bytes = self.packet(part, f, Instant::now());
        let socket = match self.socket.take() {
            Some(s) => s,
            None => {
                let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
                s.set_broadcast(true)?;
                s.set_multicast_ttl_v4(8)?;
                s
            }
        };
        // After an error the next frame starts with a new socket: the network
        // card may be back by then.
        socket.send_to(&bytes, self.redirect.unwrap_or(f.to))?;
        self.socket = Some(socket);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(data: &[u8], priority: u8) -> Send<'_> {
        Send {
            protocol: Protocol::Sacn,
            universe: 1,
            to: "239.255.0.1:5568".parse().unwrap(),
            priority,
            data,
        }
    }

    #[test]
    fn two_parts_on_one_universe_are_one_source() {
        let (mut w, t) = (Wire::default(), Instant::now());
        let a = w.packet(Part::Cues, &frame(&[10, 200], 100), t);
        let b = w.packet(Part::MediaServer, &frame(&[90, 20, 30], 100), t);
        assert_eq!(&b[126..], [90, 200, 30], "the highest level wins");
        assert_eq!(a[22..38], b[22..38], "one source id");
        assert_eq!((a[111], b[111]), (1, 2), "one count");
    }

    #[test]
    fn a_silent_part_lets_go() {
        let (mut w, t) = (Wire::default(), Instant::now());
        w.packet(Part::Cues, &frame(&[10, 200], 100), t);
        let later = t + Duration::from_secs(1);
        let b = w.packet(Part::MediaServer, &frame(&[5, 5], 100), later);
        assert_eq!(&b[126..], [10, 200]);
        let later = t + SILENT;
        let b = w.packet(Part::MediaServer, &frame(&[5, 5], 100), later);
        assert_eq!(&b[126..], [5, 5]);
    }

    #[test]
    fn the_higher_priority_owns_the_universe() {
        let (mut w, t) = (Wire::default(), Instant::now());
        w.packet(Part::MediaServer, &frame(&[1, 1], 150), t);
        let b = w.packet(Part::Cues, &frame(&[255, 255], 100), t);
        assert_eq!((b[108], &b[126..]), (150, &[1, 1][..]));
    }

    #[test]
    fn a_channel_that_goes_dark_is_still_sent() {
        let (mut w, t) = (Wire::default(), Instant::now());
        w.packet(Part::Cues, &frame(&[0, 0, 0, 255], 100), t);
        let b = w.packet(Part::Cues, &frame(&[0, 0], 100), t);
        assert_eq!(&b[126..], [0, 0, 0, 0]);
    }

    #[test]
    fn other_universes_and_receivers_are_left_alone() {
        let (mut w, t) = (Wire::default(), Instant::now());
        w.packet(Part::Cues, &frame(&[255, 255], 100), t);
        let mut f = frame(&[1, 2], 100);
        f.to = "10.0.0.9:5568".parse().unwrap();
        assert_eq!(&w.packet(Part::MediaServer, &f, t)[126..], [1, 2]);
        f.universe = 2;
        assert_eq!(&w.packet(Part::MediaServer, &f, t)[126..], [1, 2]);
    }
}
