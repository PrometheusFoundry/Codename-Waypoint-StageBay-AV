//! NDI source discovery on the local network (ADR-0019, slice 2). Off until
//! the operator switches it on. It sends the public `_ndi._tcp` mDNS question
//! and keeps what senders announce. It never opens a stream, so a source here
//! is "announced", not "connected". No NDI SDK. French error text.
//! UNVERIFIED against real NDI senders.

use cablepath_app_dto::{NdiSourceDto, NdiStatusDto};
use cablepath_signalnet::{NdiSource, ndi_query, parse_ndi_sources};
use socket2::{Domain, Protocol, Socket, Type};
use std::collections::BTreeMap;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const MDNS: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::new(224, 0, 0, 251), 5353);
const ASK_EVERY: Duration = Duration::from_secs(2);
/// A source silent for this long leaves the list.
const FORGET_AFTER: Duration = Duration::from_secs(20);
/// A hostile network must not grow the list without bound.
const MAX_SOURCES: usize = 256;

type Seen = Arc<Mutex<BTreeMap<(String, String), (NdiSource, Instant)>>>;

pub struct NdiWatch {
    card: String,
    seen: Seen,
    stop: Arc<AtomicBool>,
    threads: Vec<std::thread::JoinHandle<()>>,
}

pub(crate) fn parse_card(card: &str) -> Result<Ipv4Addr, String> {
    let card = card.trim();
    if card.is_empty() {
        return Ok(Ipv4Addr::UNSPECIFIED);
    }
    let ip: Ipv4Addr = card.parse().map_err(|_| {
        format!("Adresse \u{ab}\u{a0}{card}\u{a0}\u{bb} refus\u{e9}e : entrez l\u{2019}adresse IPv4 d\u{2019}une carte r\u{e9}seau.")
    })?;
    if ip.is_broadcast() || ip.is_multicast() || !cablepath_showctl::dmx::is_local(ip) {
        return Err(format!(
            "Adresse {ip} refus\u{e9}e : la carte doit \u{ea}tre sur le r\u{e9}seau local."
        ));
    }
    Ok(ip)
}

fn udp() -> std::io::Result<Socket> {
    Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))
}

/// Socket that asks and hears the direct answers.
fn asker(card: Ipv4Addr) -> std::io::Result<UdpSocket> {
    let s = udp()?;
    s.bind(&SocketAddr::from((card, 0)).into())?;
    if !card.is_unspecified() {
        s.set_multicast_if_v4(&card)?;
    }
    s.set_read_timeout(Some(Duration::from_millis(200)))?;
    Ok(s.into())
}

/// Socket that hears announcements sent to the whole group. Best effort.
fn group_listener(card: Ipv4Addr) -> std::io::Result<UdpSocket> {
    let s = udp()?;
    s.set_reuse_address(true)?;
    #[cfg(all(unix, not(target_os = "solaris")))]
    s.set_reuse_port(true)?;
    s.bind(&SocketAddr::from((Ipv4Addr::UNSPECIFIED, MDNS.port())).into())?;
    s.join_multicast_v4(MDNS.ip(), &card)?;
    s.set_read_timeout(Some(Duration::from_millis(200)))?;
    Ok(s.into())
}

fn record(seen: &Seen, packet: &[u8], now: Instant) {
    let Ok(mut map) = seen.lock() else { return };
    for s in parse_ndi_sources(packet) {
        let key = (s.name.clone(), s.host.clone());
        if map.len() >= MAX_SOURCES && !map.contains_key(&key) {
            continue;
        }
        map.insert(key, (s, now));
    }
}

fn read_loop(sock: UdpSocket, seen: Seen, stop: Arc<AtomicBool>, ask: Option<SocketAddrV4>) {
    let mut buf = [0u8; 9000];
    let mut next = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        if let Some(to) = ask
            && Instant::now() >= next
        {
            let _ = sock.send_to(&ndi_query(), to);
            next = Instant::now() + ASK_EVERY;
        }
        match sock.recv_from(&mut buf) {
            Ok((n, SocketAddr::V4(from))) if cablepath_showctl::dmx::is_local(*from.ip()) => {
                record(&seen, &buf[..n], Instant::now());
            }
            Ok(_) => {}
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            // Windows reports a refused earlier send here; do not spin on errors.
            Err(_) => std::thread::sleep(Duration::from_millis(200)),
        }
    }
}

impl NdiWatch {
    /// `card`: local IPv4 of the network card to use, empty for the default.
    pub fn start(card: &str) -> Result<Self, String> {
        Self::start_to(card, MDNS)
    }

    /// `to` is the mDNS group; tests point it at a fake sender.
    pub fn start_to(card: &str, to: SocketAddrV4) -> Result<Self, String> {
        let ip = parse_card(card)?;
        let sock = asker(ip).map_err(|e| format!("\u{c9}coute impossible : {e}"))?;
        let seen: Seen = Default::default();
        let stop = Arc::new(AtomicBool::new(false));
        let mut threads = Vec::new();
        if to == MDNS
            && let Ok(group) = group_listener(ip)
        {
            let (s, st) = (seen.clone(), stop.clone());
            threads.push(std::thread::spawn(move || read_loop(group, s, st, None)));
        }
        let (s, st) = (seen.clone(), stop.clone());
        threads.push(std::thread::spawn(move || read_loop(sock, s, st, Some(to))));
        Ok(Self {
            card: card.trim().to_owned(),
            seen,
            stop,
            threads,
        })
    }

    pub fn status(&self) -> NdiStatusDto {
        self.status_at(Instant::now())
    }

    fn status_at(&self, now: Instant) -> NdiStatusDto {
        let mut sources = Vec::new();
        if let Ok(mut map) = self.seen.lock() {
            map.retain(|_, (_, at)| now.saturating_duration_since(*at) < FORGET_AFTER);
            sources = map
                .values()
                .map(|(s, at)| NdiSourceDto {
                    name: s.name.clone(),
                    host: s.host.clone(),
                    port: s.port,
                    addresses: s.addresses.iter().map(Ipv4Addr::to_string).collect(),
                    seen_ago_s: now.saturating_duration_since(*at).as_secs(),
                })
                .collect();
        }
        NdiStatusDto {
            on: true,
            card: self.card.clone(),
            sources,
        }
    }
}

impl Drop for NdiWatch {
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

    fn name(s: &str) -> Vec<u8> {
        let mut v = Vec::new();
        for l in s.split('.') {
            v.push(l.len() as u8);
            v.extend_from_slice(l.as_bytes());
        }
        v.push(0);
        v
    }
    fn rr(n: &[u8], typ: u16, data: &[u8]) -> Vec<u8> {
        let mut v = n.to_vec();
        v.extend_from_slice(&typ.to_be_bytes());
        v.extend_from_slice(&[0, 1, 0, 0, 0, 120]);
        v.extend_from_slice(&(data.len() as u16).to_be_bytes());
        v.extend_from_slice(data);
        v
    }
    fn reply() -> Vec<u8> {
        let inst = "FAKE (Cam).".to_owned() + cablepath_signalnet::NDI_SERVICE;
        let mut srv = vec![0, 0, 0, 0, 0x17, 0x49];
        srv.extend(name("fake.local"));
        let mut p = vec![0, 0, 0x84, 0, 0, 0, 0, 3, 0, 0, 0, 0];
        p.extend(rr(
            &name(cablepath_signalnet::NDI_SERVICE),
            12,
            &name(&inst),
        ));
        p.extend(rr(&name(&inst), 33, &srv));
        p.extend(rr(&name("fake.local"), 1, &[127, 0, 0, 1]));
        p
    }

    /// A fake sender on loopback: the watch asks, it answers, the list fills,
    /// then empties after silence.
    #[test]
    fn finds_a_fake_sender_then_forgets_it() {
        let fake = UdpSocket::bind("127.0.0.1:0").unwrap();
        fake.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let SocketAddr::V4(at) = fake.local_addr().unwrap() else {
            panic!("ipv4")
        };
        let watch = NdiWatch::start_to("127.0.0.1", at).unwrap();
        let mut buf = [0u8; 512];
        let (n, from) = fake.recv_from(&mut buf).unwrap();
        assert_eq!(&buf[..n], ndi_query().as_slice());
        fake.send_to(&reply(), from).unwrap();
        let start = Instant::now();
        let status = loop {
            let s = watch.status();
            if !s.sources.is_empty() || start.elapsed() > Duration::from_secs(5) {
                break s;
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        assert!(status.on);
        assert_eq!(status.sources[0].name, "FAKE (Cam)");
        assert_eq!(status.sources[0].port, 5961);
        assert_eq!(status.sources[0].addresses, vec!["127.0.0.1"]);
        let later = watch.status_at(Instant::now() + FORGET_AFTER);
        assert!(later.sources.is_empty());
    }

    #[test]
    fn card_must_be_a_local_ipv4() {
        for bad in ["studio", "8.8.8.8", "224.0.0.1", "255.255.255.255"] {
            assert!(parse_card(bad).is_err(), "{bad}");
        }
        assert_eq!(parse_card("  ").unwrap(), Ipv4Addr::UNSPECIFIED);
        assert!(parse_card("192.168.1.5").is_ok());
    }

    /// The real group path starts and stops cleanly (sends may fail offline).
    #[test]
    fn starts_and_stops_on_the_default_card() {
        let w = NdiWatch::start("").unwrap();
        assert!(w.status().on);
        drop(w);
    }
}
