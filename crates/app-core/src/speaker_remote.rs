//! The speaker remote's small web server (ADR-0018 phase 4), on the local
//! network only. It exists only while the operator has it switched on: nothing
//! here starts by itself and nothing is saved. Plain HTTP, so the code and the
//! notes are not encrypted on the wire; use it on a network you trust. The rules
//! of what it answers are `cablepath_liveops::remote`.

use cablepath_liveops::remote::{device_label, respond};
pub use cablepath_liveops::remote::{DeviceInfo, Press, SlideState};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Wrong codes one address may send before it is shut out.
const TRIES_PER_ADDRESS: u32 = 10;
/// Wrong codes from everyone before the remote refuses all new codes.
const TRIES_IN_ALL: u32 = 100;
const MAX_CONNECTIONS: usize = 16;
const MAX_REQUEST: usize = 4096;
/// Largest picture handed to the phone.
const MAX_PICTURE: u64 = 8 * 1024 * 1024;
/// A whole request must arrive within this.
const DEADLINE: Duration = Duration::from_secs(2);
/// Presses waiting to be taken; more than this are dropped.
const MAX_WAITING: usize = 4;

/// What the operator decided about one device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    /// Waiting for the operator: it sees and does nothing yet.
    Pending,
    Allowed,
    Refused,
}

impl Verdict {
    const fn code(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Allowed => "allowed",
            Self::Refused => "refused",
        }
    }
}

struct Device {
    first: Instant,
    last: Instant,
    label: String,
    verdict: Verdict,
}

/// Devices the remote will remember at once; more are refused unseen.
const MAX_DEVICES: usize = 16;

#[derive(Default)]
struct Shared {
    /// Devices that sent the right code, by address.
    devices: Mutex<HashMap<IpAddr, Device>>,
    /// Let new devices in without asking (the operator's switch; off at start).
    auto_allow: AtomicBool,
    state: Mutex<SlideState>,
    presses: Mutex<Vec<Press>>,
    wrong: Mutex<(HashMap<IpAddr, u32>, u32)>,
    open: AtomicUsize,
    stop: AtomicBool,
}

/// A running remote. Dropping it closes the door.
pub struct Remote {
    shared: Arc<Shared>,
    thread: Option<std::thread::JoinHandle<()>>,
    pub port: u16,
    pub code: String,
}

/// Eight characters with no look-alikes (no 0, O, 1, I, L), about 39 bits.
fn new_code() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
    let bytes = *uuid::Uuid::new_v4().as_bytes();
    // Bytes 6 and 8 of a v4 UUID carry fixed bits; skip them.
    bytes
        .iter()
        .enumerate()
        .filter(|(i, _)| !matches!(i, 6 | 8))
        .take(8)
        .map(|(_, b)| ALPHABET[usize::from(*b) % ALPHABET.len()] as char)
        .collect()
}

/// One address of one network adapter.
struct Card {
    name: String,
    ip: Ipv4Addr,
    tunnel: bool,
}

/// Words in an adapter name that mean VPN or virtual machine, not the venue LAN.
const NOT_THE_LAN: [&str; 18] = [
    "vpn",
    "tun",
    "tap",
    "wg",
    "wireguard",
    "ppp",
    "tailscale",
    "zerotier",
    "nordlynx",
    "forti",
    "anyconnect",
    "virtual",
    "vethernet",
    "vmware",
    "docker",
    "veth",
    "br-",
    "wsl",
];

/// Only a running adapter can be reached. On macOS and Linux the adapter list
/// reports `Unknown` for one that is not running.
fn is_usable(status: &if_addrs::IfOperStatus) -> bool {
    matches!(status, if_addrs::IfOperStatus::Up)
}

/// The address a phone on the venue network can most likely reach. VPN and
/// virtual adapters come last; then 192.168 before 172.16 before 10; then the
/// one the system routes through.
fn pick_lan(cards: &[Card], routed: Option<Ipv4Addr>) -> Option<Ipv4Addr> {
    cards
        .iter()
        .filter(|c| c.ip.is_private())
        .max_by_key(|c| {
            let name = c.name.to_lowercase();
            let real = !c.tunnel && !NOT_THE_LAN.iter().any(|w| name.contains(w));
            let range = match c.ip.octets()[0] {
                192 => 2,
                172 => 1,
                _ => 0,
            };
            (real, range, routed == Some(c.ip))
        })
        .map(|c| c.ip)
}

/// The address the system would use to reach others. No packet is sent.
fn routed_address() -> Option<Ipv4Addr> {
    let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    // A documentation address: only the route is looked up.
    s.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    match s.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if !ip.is_loopback() && !ip.is_unspecified() => Some(ip),
        _ => None,
    }
}

/// This computer's address on the local network, to show to the remote's user.
/// `None` without a network.
pub fn lan_address() -> Option<IpAddr> {
    let cards: Vec<Card> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter(|i| is_usable(&i.oper_status))
        .filter_map(|i| match i.addr {
            if_addrs::IfAddr::V4(ref a) => Some(Card {
                ip: a.ip,
                tunnel: i.is_p2p,
                name: i.name,
            }),
            _ => None,
        })
        .collect();
    let routed = routed_address();
    pick_lan(&cards, routed).or(routed).map(IpAddr::V4)
}

impl Remote {
    /// Open the door on `bind` (port 0 = any free port) with a new code.
    pub fn start(bind: IpAddr) -> Result<Remote, String> {
        let fail = |e: std::io::Error| {
            format!("la t\u{e9}l\u{e9}commande ne peut pas s\u{2019}ouvrir : {e}")
        };
        let door = TcpListener::bind(SocketAddr::new(bind, 0)).map_err(fail)?;
        door.set_nonblocking(true).map_err(fail)?;
        let port = door.local_addr().map_err(fail)?.port();
        let shared = Arc::new(Shared::default());
        let code = new_code();
        let (s, c) = (shared.clone(), code.clone());
        let thread = std::thread::spawn(move || accept(&door, &s, &c));
        Ok(Remote {
            shared,
            thread: Some(thread),
            port,
            code,
        })
    }

    /// The devices that reached the remote with the right code, oldest first.
    pub fn devices(&self) -> Vec<DeviceInfo> {
        let Ok(map) = self.shared.devices.lock() else {
            return Vec::new();
        };
        let now = Instant::now();
        let mut all: Vec<(&IpAddr, &Device)> = map.iter().collect();
        all.sort_by_key(|(_, d)| d.first);
        all.into_iter()
            .map(|(ip, d)| DeviceInfo {
                ip: ip.to_string(),
                label: d.label.clone(),
                verdict: d.verdict.code().into(),
                seen_ago: now.saturating_duration_since(d.last).as_secs(),
            })
            .collect()
    }

    /// The operator's answer for one device: allow it or refuse it.
    pub fn decide(&self, ip: &str, allow: bool) {
        let Ok(ip) = ip.parse::<IpAddr>() else { return };
        if let Ok(mut map) = self.shared.devices.lock()
            && let Some(d) = map.get_mut(&ip)
        {
            d.verdict = if allow { Verdict::Allowed } else { Verdict::Refused };
        }
    }

    /// Let new devices in without asking. Devices waiting now are not changed.
    pub fn set_auto_allow(&self, on: bool) {
        self.shared.auto_allow.store(on, Ordering::SeqCst);
    }

    /// Show this to the remote, and take the presses made since the last call.
    pub fn sync(&self, state: SlideState) -> Vec<Press> {
        if let Ok(mut s) = self.shared.state.lock() {
            *s = state;
        }
        self.shared
            .presses
            .lock()
            .map(|mut p| std::mem::take(&mut *p))
            .unwrap_or_default()
    }
}

impl Drop for Remote {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn accept(door: &TcpListener, shared: &Arc<Shared>, code: &str) {
    while !shared.stop.load(Ordering::SeqCst) {
        let Ok((stream, peer)) = door.accept() else {
            std::thread::sleep(Duration::from_millis(30));
            continue;
        };
        if shared.open.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
            shared.open.fetch_sub(1, Ordering::SeqCst);
            continue;
        }
        let (s, code) = (shared.clone(), code.to_string());
        std::thread::spawn(move || {
            serve(stream, peer.ip(), &s, &code);
            s.open.fetch_sub(1, Ordering::SeqCst);
        });
    }
}

/// The request head, or `None` if it is too long or too slow.
fn read_head(stream: &mut TcpStream) -> Option<String> {
    let started = Instant::now();
    let mut head = Vec::new();
    let mut buf = [0u8; 1024];
    while !head.windows(4).any(|w| w == b"\r\n\r\n") {
        if head.len() > MAX_REQUEST || started.elapsed() > DEADLINE {
            return None;
        }
        match stream.read(&mut buf) {
            Ok(0) | Err(_) => return None,
            Ok(n) => head.extend_from_slice(&buf[..n]),
        }
    }
    String::from_utf8(head).ok()
}

/// The next slide's picture for the phone: only a picture file type, only up
/// to `MAX_PICTURE`. The path comes from the host's own slide list, never from
/// the phone.
fn read_picture(file: &str) -> Option<(&'static str, Vec<u8>)> {
    let kind = cablepath_liveops::remote::picture_type(file)?;
    let meta = std::fs::metadata(file).ok()?;
    if !meta.is_file() || meta.len() > MAX_PICTURE {
        return None;
    }
    Some((kind, std::fs::read(file).ok()?))
}

/// Note a request from a device that sent the right code and say whether the
/// operator has let it in.
fn admit(shared: &Shared, peer: IpAddr, user_agent: &str) -> Verdict {
    let Ok(mut map) = shared.devices.lock() else {
        return Verdict::Refused;
    };
    let now = Instant::now();
    if !map.contains_key(&peer) && map.len() >= MAX_DEVICES {
        return Verdict::Refused;
    }
    let d = map.entry(peer).or_insert_with(|| Device {
        first: now,
        last: now,
        label: device_label(user_agent),
        verdict: if shared.auto_allow.load(Ordering::SeqCst) {
            Verdict::Allowed
        } else {
            Verdict::Pending
        },
    });
    d.last = now;
    d.verdict
}

fn serve(mut stream: TcpStream, peer: IpAddr, shared: &Shared, code: &str) {
    // An accepted socket inherits the listener's non-blocking mode on some systems.
    if stream.set_nonblocking(false).is_err()
        || stream.set_read_timeout(Some(DEADLINE)).is_err()
        || stream.set_write_timeout(Some(DEADLINE)).is_err()
    {
        return;
    }
    let Some(head) = read_head(&mut stream) else {
        return;
    };
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or("").split(' ');
    let (method, path) = (first.next().unwrap_or(""), first.next().unwrap_or(""));
    let headers: Vec<&str> = lines.collect();
    let header = |wanted: &str| {
        headers.iter().find_map(|l| {
            let (name, value) = l.split_once(':')?;
            name.eq_ignore_ascii_case(wanted).then(|| value.trim())
        })
    };
    let given = header("x-code");
    let shut_out = shared
        .wrong
        .lock()
        .map(|w| w.1 >= TRIES_IN_ALL || w.0.get(&peer).copied().unwrap_or(0) >= TRIES_PER_ADDRESS)
        .unwrap_or(true);
    let state = shared.state.lock().map(|s| s.clone()).unwrap_or_default();
    let mut answer = respond(method, path, given, code, &state);
    if shut_out && !(method == "GET" && path == "/") {
        answer.status = 429;
        answer.content_type = "text/plain; charset=utf-8";
        answer.body = "too many wrong codes".into();
        answer.press = None;
    } else if answer.refused_code
        && given.is_some()
        && let Ok(mut w) = shared.wrong.lock()
    {
        *w.0.entry(peer).or_insert(0) += 1;
        w.1 += 1;
    }
    // A device with the right code still waits for the operator's yes. Wrong
    // codes never reach here (403), so guessers do not appear in the list.
    if answer.status == 200 && !(method == "GET" && path == "/") {
        let verdict = admit(shared, peer, header("user-agent").unwrap_or(""));
        if verdict != Verdict::Allowed {
            answer.status = if verdict == Verdict::Pending { 202 } else { 423 };
            answer.content_type = "text/plain; charset=utf-8";
            answer.body = verdict.code().into();
            answer.press = None;
            answer.picture = false;
        }
    }
    if let Some(p) = answer.press
        && let Ok(mut q) = shared.presses.lock()
        && q.len() < MAX_WAITING
    {
        q.push(p);
    }
    let mut bytes = std::mem::take(&mut answer.body).into_bytes();
    if answer.picture {
        match read_picture(&state.next_file) {
            Some((kind, data)) => {
                answer.content_type = kind;
                bytes = data;
            }
            None => {
                answer.status = 404;
                answer.content_type = "text/plain; charset=utf-8";
                bytes = b"no picture".to_vec();
            }
        }
    }
    let reason = match answer.status {
        200 => "OK",
        403 => "Forbidden",
        202 => "Accepted",
        423 => "Locked",
        429 => "Too Many Requests",
        _ => "Not Found",
    };
    let head = format!(
        "HTTP/1.1 {} {reason}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n",
        answer.status,
        answer.content_type,
        bytes.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(&bytes);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_small_pictures_of_known_types_are_read() {
        let dir = std::env::temp_dir().join(format!("sb-remote-pic-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let png = dir.join("a.PNG");
        std::fs::write(&png, b"png-bytes").unwrap();
        let text = dir.join("notes.txt");
        std::fs::write(&text, b"secret").unwrap();
        let big = dir.join("big.jpg");
        std::fs::write(&big, vec![0u8; MAX_PICTURE as usize + 1]).unwrap();
        let (kind, data) = read_picture(png.to_str().unwrap()).unwrap();
        assert_eq!((kind, data.as_slice()), ("image/png", &b"png-bytes"[..]));
        assert!(read_picture(text.to_str().unwrap()).is_none(), "not a picture type");
        assert!(read_picture(big.to_str().unwrap()).is_none(), "too large");
        assert!(read_picture(dir.join("missing.png").to_str().unwrap()).is_none());
        assert!(read_picture(dir.to_str().unwrap()).is_none(), "a folder");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn card(name: &str, ip: [u8; 4], tunnel: bool) -> Card {
        Card {
            name: name.into(),
            ip: ip.into(),
            tunnel,
        }
    }

    #[test]
    fn the_wifi_address_wins_over_the_vpn_even_when_the_vpn_has_the_route() {
        let wifi = Ipv4Addr::new(192, 168, 1, 20);
        let vpn = Ipv4Addr::new(10, 8, 0, 2);
        for name in ["NordLynx", "Corp VPN", "Ethernet 3"] {
            let cards = [
                card(name, vpn.octets(), false),
                card("Wi-Fi", wifi.octets(), false),
            ];
            assert_eq!(pick_lan(&cards, Some(vpn)), Some(wifi), "{name}");
        }
        let cards = [
            card("tun0", [192, 168, 9, 9], true),
            card("vEthernet (WSL)", [172, 20, 0, 1], false),
            card("eth0", [10, 0, 0, 5], false),
        ];
        assert_eq!(pick_lan(&cards, None), Some(Ipv4Addr::new(10, 0, 0, 5)));
    }

    #[test]
    fn equal_adapters_follow_the_route_and_public_addresses_are_not_offered() {
        let a = Ipv4Addr::new(192, 168, 1, 2);
        let b = Ipv4Addr::new(192, 168, 2, 2);
        let cards = [
            card("Ethernet", a.octets(), false),
            card("Wi-Fi", b.octets(), false),
        ];
        assert_eq!(pick_lan(&cards, Some(a)), Some(a));
        assert_eq!(pick_lan(&cards, Some(b)), Some(b));
        assert_eq!(pick_lan(&[card("eth0", [8, 8, 8, 8], false)], None), None);
    }

    #[test]
    fn adapters_that_are_not_running_are_left_out() {
        use if_addrs::IfOperStatus::*;
        assert!(is_usable(&Up));
        for s in [Down, Testing, Unknown, Dormant, NotPresent, LowerLayerDown] {
            assert!(!is_usable(&s), "{s:?}");
        }
    }
}
