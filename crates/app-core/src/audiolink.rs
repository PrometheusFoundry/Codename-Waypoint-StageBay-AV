//! Console link: one UDP session with an X32/M32-family console on the local
//! network (Audio workspace). A reader thread keeps the strips in step with
//! the console; the screen polls [`Link::snapshot`] and sends changes through
//! the setters. Off until the user connects; IPv4 literals on the local
//! network only, no DNS. French error text. UNVERIFIED against real hardware.

use cablepath_app_dto::{AudioLinkDto, AudioStripDto};
use cablepath_audio::{Bank, Kind, Message};
use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The console's OSC port (X32/M32 family).
pub const X32_PORT: u16 = 10023;

pub struct Link {
    sock: UdpSocket,
    to: SocketAddrV4,
    bank: Arc<Mutex<Bank>>,
    heard: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

fn parse_host(host: &str) -> Result<Ipv4Addr, String> {
    let ip: Ipv4Addr = host.trim().parse().map_err(|_| {
        format!(
            "Adresse \u{ab}\u{a0}{}\u{a0}\u{bb} refus\u{e9}e : entrez une adresse IPv4 (pas de nom d\u{2019}h\u{f4}te).",
            host.trim()
        )
    })?;
    if ip.is_unspecified() || ip.is_broadcast() || !cablepath_showctl::dmx::is_local(ip) {
        return Err(format!(
            "Adresse {ip} refus\u{e9}e : la console doit \u{ea}tre sur le r\u{e9}seau local."
        ));
    }
    Ok(ip)
}

fn kind_of(code: &str) -> Option<Kind> {
    Kind::ALL.into_iter().find(|k| k.code() == code)
}

impl Link {
    pub fn connect(host: &str, port: u16) -> Result<Self, String> {
        let ip = parse_host(host)?;
        if port == 0 {
            return Err("Port invalide.".into());
        }
        let to = SocketAddrV4::new(ip, port);
        let sock = UdpSocket::bind("0.0.0.0:0").map_err(|e| format!("Liaison impossible : {e}"))?;
        sock.set_read_timeout(Some(Duration::from_millis(100)))
            .map_err(|e| format!("Liaison impossible : {e}"))?;
        let bank = Arc::new(Mutex::new(Bank::x32()));
        let heard = Arc::new(AtomicU64::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let reader = sock
            .try_clone()
            .map_err(|e| format!("Liaison impossible : {e}"))?;
        let (b, h, s) = (bank.clone(), heard.clone(), stop.clone());
        let thread =
            std::thread::spawn(move || {
                let mut buf = [0u8; 2048];
                let mut next_keepalive = Instant::now();
                let mut asked = false;
                // The opening reads (a few thousand) go out a few at a time, with the replies
                // read in between, so the socket never holds a whole burst of answers.
                let mut pending: std::collections::VecDeque<Message> = Default::default();
                while !s.load(Ordering::Relaxed) {
                    if Instant::now() >= next_keepalive {
                        let _ = reader.send_to(&Bank::keepalive().encode(), to);
                        next_keepalive = Instant::now() + Duration::from_secs(8);
                        if !asked {
                            asked = true;
                            if let Ok(b) = b.lock() {
                                pending.extend(b.read_all());
                                pending.extend(b.read_processing());
                            }
                        }
                    }
                    for q in pending.drain(..pending.len().min(4)) {
                        let _ = reader.send_to(&q.encode(), to);
                    }
                    let _ = reader.set_read_timeout(Some(Duration::from_millis(
                        if pending.is_empty() { 100 } else { 3 },
                    )));
                    match reader.recv_from(&mut buf) {
                        Ok((n, from)) if from.ip() == std::net::IpAddr::V4(*to.ip()) => {
                            if let Ok(m) = Message::decode(&buf[..n]) {
                                h.fetch_add(1, Ordering::Relaxed);
                                if let Ok(mut bank) = b.lock() {
                                    bank.apply(&m);
                                }
                            }
                        }
                        _ => {}
                    }
                }
            });
        Ok(Self {
            sock,
            to,
            bank,
            heard,
            stop,
            thread: Some(thread),
        })
    }

    pub fn snapshot(&self) -> AudioLinkDto {
        let strips = self
            .bank
            .lock()
            .map(|b| {
                b.strips
                    .iter()
                    .map(|s| AudioStripDto {
                        kind: s.kind.code().into(),
                        n: s.n,
                        name: s.name.clone(),
                        fader: s.fader,
                        on: s.on,
                        pan: s.pan,
                        params: s
                            .proc
                            .params()
                            .into_iter()
                            .filter(|(k, _)| s.kind.supports(k))
                            .collect(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        AudioLinkDto {
            connected: true,
            console: self.to.to_string(),
            heard: self.heard.load(Ordering::Relaxed),
            strips,
        }
    }

    /// `what`: `fader` (0..1), `on` (1 = open, 0 = muted), `pan` (0..1), or a processing
    /// key such as `gain`, `eq.2.f` or `send.3` in natural units (`cablepath_audio::Proc`).
    pub fn set(&self, kind: &str, n: usize, what: &str, value: f32) -> Result<(), String> {
        let kind = kind_of(kind).ok_or("Famille de tranches inconnue.")?;
        let msg = {
            let mut b = self.bank.lock().map_err(|_| "Liaison verrouill\u{e9}e.")?;
            match what {
                "fader" => b.set_fader(kind, n, value),
                "on" => b.set_muted(kind, n, value < 0.5),
                "pan" => b.set_pan(kind, n, value),
                _ => match b.set_param(kind, n, what, value) {
                    Ok(Some(m)) => Some(m),
                    // Local only (phantom, solo): nothing to send.
                    Ok(None) => return Ok(()),
                    Err("no such strip") => return Err("Tranche introuvable.".into()),
                    Err(_) => return Err("R\u{e9}glage inconnu.".into()),
                },
            }
        }
        .ok_or("Tranche introuvable.")?;
        self.sock
            .send_to(&msg.encode(), self.to)
            .map_err(|e| format!("Envoi impossible : {e}"))?;
        Ok(())
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cablepath_audio::Arg;

    #[test]
    fn only_local_ipv4_literals_are_accepted() {
        assert!(parse_host("192.168.1.100").is_ok());
        assert!(parse_host(" 10.0.0.5 ").is_ok());
        assert!(parse_host("127.0.0.1").is_ok());
        for bad in [
            "8.8.8.8",
            "x32.local",
            "0.0.0.0",
            "255.255.255.255",
            "",
            "::1",
        ] {
            assert!(parse_host(bad).is_err(), "{bad}");
        }
    }

    /// A fake console on loopback: answers reads, remembers writes. It drains its socket
    /// continuously, like a real console, so the burst of reads is never dropped.
    #[test]
    fn link_reads_the_console_and_sends_changes() {
        let console = UdpSocket::bind("127.0.0.1:0").unwrap();
        console
            .set_read_timeout(Some(Duration::from_millis(50)))
            .unwrap();
        let port = console.local_addr().unwrap().port();
        let got: Arc<Mutex<Vec<Message>>> = Arc::default();
        let done = Arc::new(AtomicBool::new(false));
        let (g, d) = (got.clone(), done.clone());
        let fake = std::thread::spawn(move || {
            let mut buf = [0u8; 2048];
            let mut answered = false;
            while !d.load(Ordering::Relaxed) {
                let Ok((n, peer)) = console.recv_from(&mut buf) else {
                    continue;
                };
                let m = Message::decode(&buf[..n]).unwrap();
                if !answered && m.address == "/xremote" {
                    answered = true;
                    for reply in [
                        Message::new("/ch/03/mix/fader", vec![Arg::Float(0.6)]),
                        Message::new("/ch/03/config/name", vec![Arg::Str("Kick".into())]),
                    ] {
                        console.send_to(&reply.encode(), peer).unwrap();
                    }
                }
                g.lock().unwrap().push(m);
            }
        });
        let link = Link::connect("127.0.0.1", port).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let s = link.snapshot();
            let c3 = s
                .strips
                .iter()
                .find(|x| x.kind == "ch" && x.n == 3)
                .unwrap();
            if c3.fader == 0.6 && c3.name == "Kick" {
                assert!(s.heard >= 2 && s.connected);
                break;
            }
            assert!(Instant::now() < deadline, "console reply never applied");
            std::thread::sleep(Duration::from_millis(20));
        }
        link.set("ch", 5, "fader", 0.75).unwrap();
        link.set("ch", 5, "on", 0.0).unwrap();
        assert!(link.set("nope", 1, "fader", 0.1).is_err());
        assert!(link.set("ch", 99, "fader", 0.1).is_err());
        assert!(link.set("ch", 1, "bogus", 0.1).is_err());
        assert!(link.set("bus", 1, "gain", 0.1).is_err());
        link.set("ch", 6, "gain", 6.0).unwrap();
        // Phantom has no OSC address: accepted, nothing sent.
        link.set("ch", 6, "phantom", 1.0).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let all = got.lock().unwrap().clone();
            let fader = all
                .iter()
                .find(|m| m.address == "/ch/05/mix/fader" && !m.args.is_empty());
            let mute = all
                .iter()
                .find(|m| m.address == "/ch/05/mix/on" && !m.args.is_empty());
            let burst_done = all.iter().any(|m| m.address == "/ch/32/gate/thr")
                && all.iter().any(|m| m.address == "/dca/8/fader");
            if let (Some(f), Some(m), true) = (fader, mute, burst_done) {
                assert_eq!(f.args, vec![Arg::Float(0.75)]);
                assert_eq!(m.args, vec![Arg::Int(0)]);
                // The opening burst asked for the strips and kept the console streaming.
                assert_eq!(all[0].address, "/xremote");
                assert!(
                    all.iter()
                        .any(|m| m.address == "/dca/8/fader" && m.args.is_empty())
                );
                assert!(
                    all.iter()
                        .any(|m| m.address == "/ch/32/gate/thr" && m.args.is_empty())
                );
                let g = all
                    .iter()
                    .find(|m| m.address == "/ch/06/preamp/trim" && !m.args.is_empty())
                    .expect("trim write");
                assert_eq!(g.args, vec![Arg::Float(2.0 / 3.0)]);
                assert!(!all.iter().any(|m| m.address.contains("phantom")));
                break;
            }
            assert!(
                Instant::now() < deadline,
                "the writes never reached the console"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
        done.store(true, Ordering::Relaxed);
        fake.join().unwrap();
    }

    #[test]
    fn datagrams_from_other_hosts_are_ignored_and_junk_is_dropped() {
        let console = UdpSocket::bind("127.0.0.1:0").unwrap();
        console
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let port = console.local_addr().unwrap().port();
        let link = Link::connect("127.0.0.1", port).unwrap();
        let mut buf = [0u8; 2048];
        let (_, peer) = console.recv_from(&mut buf).unwrap();
        console.send_to(b"garbage", peer).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(link.snapshot().heard, 0);
    }
}
