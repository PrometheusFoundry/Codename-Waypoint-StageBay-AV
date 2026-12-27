//! Lighting monitor (ADR-0019): hears Art-Net and sACN on the local network.
//! Off until switched on. It sends only ArtPoll (node discovery), never
//! levels. French error text. UNVERIFIED against real equipment.

use cablepath_app_dto::{DmxNodeDto, DmxStatusDto, DmxUniverseDto};
use cablepath_showctl::dmx::{ARTNET_PORT, SACN_PORT, is_local, sacn_multicast};
use cablepath_showctl::dmxin::{artpoll_packet, parse_artnet_dmx, parse_artpoll_reply, parse_sacn};
use socket2::{Domain, Protocol, Socket, Type};
use std::collections::BTreeMap;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const POLL_EVERY: Duration = Duration::from_secs(3);
const FORGET_AFTER: Duration = Duration::from_secs(10);
/// Universes joined for sACN multicast at most (the OS limits memberships).
pub const MAX_JOINED: u16 = 16;
/// Bounds against a hostile network.
const MAX_ENTRIES: usize = 256;

struct Universe {
    priority: Option<u8>,
    source: String,
    data: Vec<u8>,
    at: Instant,
}

#[derive(Default)]
struct State {
    /// (protocol, universe, sender address)
    universes: BTreeMap<(&'static str, u16, Ipv4Addr), Universe>,
    nodes: BTreeMap<Ipv4Addr, (String, String, Instant)>,
}

impl State {
    fn hear(&mut self, packet: &[u8], from: Ipv4Addr, now: Instant) {
        let (protocol, h) = if let Some(h) = parse_artnet_dmx(packet) {
            ("Art-Net", h)
        } else if let Some(h) = parse_sacn(packet) {
            ("sACN", h)
        } else {
            if let Some((short, long)) = parse_artpoll_reply(packet)
                && (self.nodes.len() < MAX_ENTRIES || self.nodes.contains_key(&from))
            {
                self.nodes.insert(from, (short, long, now));
            }
            return;
        };
        let key = (protocol, h.universe, from);
        if self.universes.len() < MAX_ENTRIES || self.universes.contains_key(&key) {
            self.universes.insert(
                key,
                Universe {
                    priority: h.priority,
                    source: h.source,
                    data: h.data.to_vec(),
                    at: now,
                },
            );
        }
    }

    fn status(&mut self, now: Instant) -> DmxStatusDto {
        self.universes
            .retain(|_, u| now.saturating_duration_since(u.at) < FORGET_AFTER);
        self.nodes
            .retain(|_, n| now.saturating_duration_since(n.2) < FORGET_AFTER);
        DmxStatusDto {
            on: true,
            universes: self
                .universes
                .iter()
                .map(|((protocol, universe, from), u)| DmxUniverseDto {
                    protocol: (*protocol).to_owned(),
                    universe: *universe,
                    from: from.to_string(),
                    source: u.source.clone(),
                    priority: u.priority,
                    levels: u.data.clone(),
                })
                .collect(),
            nodes: self
                .nodes
                .iter()
                .map(|(ip, (short, long, _))| DmxNodeDto {
                    address: ip.to_string(),
                    short_name: short.clone(),
                    long_name: long.clone(),
                })
                .collect(),
            ..Default::default()
        }
    }
}

pub struct DmxWatch {
    state: Arc<Mutex<State>>,
    stop: Arc<AtomicBool>,
    threads: Vec<std::thread::JoinHandle<()>>,
    /// What could not be opened, shown to the operator.
    notes: Vec<String>,
}

fn open(port: u16) -> std::io::Result<Socket> {
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    // Another lighting program on this computer may hold the port already.
    s.set_reuse_address(true)?;
    #[cfg(all(unix, not(target_os = "solaris")))]
    s.set_reuse_port(true)?;
    s.bind(&SocketAddr::from((Ipv4Addr::UNSPECIFIED, port)).into())?;
    s.set_read_timeout(Some(Duration::from_millis(200)))?;
    Ok(s)
}

fn poll_socket(card: Ipv4Addr) -> std::io::Result<UdpSocket> {
    let s = UdpSocket::bind((card, 0))?;
    s.set_broadcast(true)?;
    s.set_read_timeout(Some(Duration::from_millis(200)))?;
    Ok(s)
}

fn read_loop(
    sock: UdpSocket,
    state: Arc<Mutex<State>>,
    stop: Arc<AtomicBool>,
    poll: Option<SocketAddrV4>,
) {
    let mut buf = [0u8; 2048];
    let mut next = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        if let Some(to) = poll
            && Instant::now() >= next
        {
            let _ = sock.send_to(&artpoll_packet(), to);
            next = Instant::now() + POLL_EVERY;
        }
        match sock.recv_from(&mut buf) {
            Ok((n, SocketAddr::V4(from))) if is_local(*from.ip()) => {
                if let Ok(mut s) = state.lock() {
                    s.hear(&buf[..n], *from.ip(), Instant::now());
                }
            }
            Ok(_) => {}
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(_) => std::thread::sleep(Duration::from_millis(200)),
        }
    }
}

impl DmxWatch {
    /// `card`: local IPv4 of the lighting network card, empty for the default.
    /// `first`: first sACN universe to join; `MAX_JOINED` are joined from there.
    pub fn start(card: &str, first: u16) -> Result<Self, String> {
        let card = crate::ndiwatch::parse_card(card)?;
        if !(1..=63999).contains(&first) {
            return Err("Univers sACN invalide : de 1 \u{e0} 63999.".into());
        }
        let state: Arc<Mutex<State>> = Default::default();
        let stop = Arc::new(AtomicBool::new(false));
        let mut threads = Vec::new();
        let mut notes = Vec::new();

        match open(ARTNET_PORT) {
            Ok(s) => {
                // Nodes answer on 6454, so this socket hears the replies.
                let (st, sp) = (state.clone(), stop.clone());
                threads.push(std::thread::spawn(move || {
                    read_loop(s.into(), st, sp, None)
                }));
                // The question leaves from the chosen card, so it takes that card's network.
                match poll_socket(card) {
                    Ok(s) => {
                        let to = SocketAddrV4::new(Ipv4Addr::BROADCAST, ARTNET_PORT);
                        let (st, sp) = (state.clone(), stop.clone());
                        threads.push(std::thread::spawn(move || read_loop(s, st, sp, Some(to))));
                    }
                    Err(e) => notes.push(format!("Art-Net indisponible : {e}")),
                }
            }
            Err(e) => notes.push(format!("Art-Net indisponible : {e}")),
        }
        match open(SACN_PORT) {
            Ok(s) => {
                let mut joined = 0;
                for u in first..first.saturating_add(MAX_JOINED).min(64000) {
                    let group: Ipv4Addr =
                        sacn_multicast(u).parse().unwrap_or(Ipv4Addr::UNSPECIFIED);
                    if s.join_multicast_v4(&group, &card).is_ok() {
                        joined += 1;
                    }
                }
                if joined == 0 {
                    notes.push("sACN multidiffusion indisponible sur cette carte.".into());
                }
                let (st, sp) = (state.clone(), stop.clone());
                threads.push(std::thread::spawn(move || {
                    read_loop(s.into(), st, sp, None)
                }));
            }
            Err(e) => notes.push(format!("sACN indisponible : {e}")),
        }
        if threads.is_empty() {
            return Err(notes.join(" "));
        }
        Ok(Self {
            state,
            stop,
            threads,
            notes,
        })
    }

    pub fn status(&self) -> DmxStatusDto {
        let mut st = self
            .state
            .lock()
            .map(|mut s| s.status(Instant::now()))
            .unwrap_or_default();
        st.on = true;
        st.notes = self.notes.clone();
        st
    }
}

impl Drop for DmxWatch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cablepath_showctl::dmx::{artnet_packet, sacn_packet};

    #[test]
    fn keeps_each_sender_and_forgets_silent_ones() {
        let mut s = State::default();
        let t = Instant::now();
        let a = Ipv4Addr::new(10, 0, 0, 1);
        let b = Ipv4Addr::new(10, 0, 0, 2);
        s.hear(&artnet_packet(0, 1, &[1, 2]), a, t);
        s.hear(&sacn_packet(1, 1, [0; 16], "Desk", 100, &[9]), b, t);
        s.hear(b"noise", b, t);
        let st = s.status(t);
        assert_eq!(st.universes.len(), 2);
        assert_eq!(st.universes[0].protocol, "Art-Net");
        assert_eq!(st.universes[1].source, "Desk");
        assert!(s.status(t + FORGET_AFTER).universes.is_empty());
    }

    /// Real sockets on loopback: unicast Art-Net and sACN reach the watch.
    #[test]
    fn hears_packets_sent_to_this_computer() {
        let w = DmxWatch::start("127.0.0.1", 1).unwrap();
        let tx = UdpSocket::bind("127.0.0.1:0").unwrap();
        let start = Instant::now();
        loop {
            tx.send_to(
                &artnet_packet(3, 1, &[255, 128]),
                ("127.0.0.1", ARTNET_PORT),
            )
            .unwrap();
            tx.send_to(
                &sacn_packet(5, 1, [0; 16], "T", 100, &[7]),
                ("127.0.0.1", SACN_PORT),
            )
            .unwrap();
            std::thread::sleep(Duration::from_millis(50));
            if w.status().universes.len() >= 2 || start.elapsed() > Duration::from_secs(5) {
                break;
            }
        }
        let st = w.status();
        assert_eq!(st.universes[0].levels, vec![255, 128]);
        assert_eq!(st.universes[1].universe, 5);
    }
}
