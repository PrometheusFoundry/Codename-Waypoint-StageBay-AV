//! Network cues and lighting frames, ported from Flashback `lib/netsend.js`
//! and `lib/dmx.js` (own code). A show file can name any destination, so this
//! is the one place that checks them: this computer and the local network,
//! unless the operator allowed other hosts.

use crate::osc;
use cablepath_showctl::dmx;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::Write;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, ToSocketAddrs, UdpSocket};
use std::time::{Duration, Instant};

const MAX_BYTES: usize = 8192;

pub fn is_lan(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(a) => a.is_loopback() || a.is_private() || a.is_link_local(),
        IpAddr::V6(a) => a.is_loopback() || a.is_unique_local() || a.is_unicast_link_local(),
    }
}

/// OSC arguments typed as text: 12, 0.5, true, "quoted words" or a bare word.
pub fn parse_args(text: &str) -> Vec<Value> {
    let mut out = Vec::new();
    let mut it = text.chars().peekable();
    while let Some(c) = it.peek().copied() {
        if c.is_whitespace() {
            it.next();
        } else if c == '"' {
            it.next();
            let mut s = String::new();
            while let Some(c) = it.next() {
                match c {
                    '"' => break,
                    '\\' => s.extend(it.next()),
                    c => s.push(c),
                }
            }
            out.push(json!(s));
        } else {
            let mut s = String::new();
            while let Some(c) = it.next_if(|c| !c.is_whitespace()) {
                s.push(c);
            }
            let digits = s.strip_prefix('-').unwrap_or(&s);
            let numeric = digits.chars().all(|c| c.is_ascii_digit() || c == '.');
            out.push(match s.as_str() {
                "true" => json!(true),
                "false" => json!(false),
                _ if numeric && digits.chars().any(|c| c.is_ascii_digit()) => {
                    s.parse::<f64>().map_or_else(|_| json!(s), |v| json!(v))
                }
                _ => json!(s),
            });
        }
    }
    out
}

fn text<'a>(spec: &'a Value, key: &str) -> &'a str {
    spec[key].as_str().unwrap_or("")
}

fn hex_bytes(t: &str) -> Option<Vec<u8>> {
    let t: String = t
        .to_ascii_lowercase()
        .replace("0x", "")
        .chars()
        .filter(|c| !c.is_whitespace() && *c != ',')
        .collect();
    if t.is_empty() || !t.len().is_multiple_of(2) || !t.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    (0..t.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&t[i..i + 2], 16).ok())
        .collect()
}

fn payload(spec: &Value) -> Result<Vec<u8>, String> {
    let b = match text(spec, "kind") {
        "osc" => {
            let a = text(spec, "address");
            if !a.starts_with('/') || a.chars().any(char::is_whitespace) {
                return Err("An OSC address starts with / and has no spaces".into());
            }
            osc::encode(a, &parse_args(text(spec, "args")))
        }
        "text" => {
            let eol = match text(spec, "eol") {
                "cr" => "\r",
                "lf" => "\n",
                "crlf" => "\r\n",
                _ => "",
            };
            format!("{}{eol}", spec["text"].as_str().ok_or("No text")?).into_bytes()
        }
        "hex" => hex_bytes(text(spec, "hex")).ok_or("Hex bytes must be pairs of hex digits")?,
        _ => return Err("Unknown message kind".into()),
    };
    if b.len() > MAX_BYTES {
        return Err(format!("Message is longer than {MAX_BYTES} bytes"));
    }
    Ok(b)
}

fn resolve(host: &str, port: u16, v4_only: bool) -> Result<SocketAddr, String> {
    if host.is_empty() || host.len() > 253 {
        return Err("No host".into());
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        return Ok(SocketAddr::new(ip, port));
    }
    (host, port)
        .to_socket_addrs()
        .ok()
        .and_then(|mut l| l.find(|a| !v4_only || a.is_ipv4()))
        .ok_or_else(|| format!("Cannot find host {host}"))
}

/// One Network cue.
pub fn send(spec: &Value, allow_public: bool) -> Result<(), String> {
    let port = spec["port"]
        .as_f64()
        .filter(|p| p.fract() == 0.0 && (1.0..=65535.0).contains(p))
        .ok_or("Bad port")? as u16;
    let host = text(spec, "host");
    let data = payload(spec)?;
    let to = resolve(host, port, false)?;
    if !allow_public && !is_lan(to.ip()) {
        return Err(format!(
            "{host} is not on this PC or the local network (Settings > OSC allows other hosts)"
        ));
    }
    match text(spec, "protocol") {
        "udp" => {
            let any: SocketAddr = if to.is_ipv6() {
                ([0u16; 8], 0).into()
            } else {
                (Ipv4Addr::UNSPECIFIED, 0).into()
            };
            UdpSocket::bind(any)
                .and_then(|s| s.send_to(&data, to))
                .map_err(|e| e.to_string())?;
        }
        "tcp" => {
            let wait = Duration::from_secs(2);
            let mut s = TcpStream::connect_timeout(&to, wait)
                .map_err(|e| format!("TCP connect to {host}:{port}: {e}"))?;
            let _ = s.set_write_timeout(Some(wait));
            s.write_all(&data).map_err(|e| e.to_string())?;
        }
        _ => return Err("Protocol must be UDP or TCP".into()),
    }
    Ok(())
}

/// Sends lighting frames: one socket, one sequence number per universe.
pub struct Dmx {
    socket: Option<UdpSocket>,
    seqs: HashMap<(bool, u16), u8>,
    cid: [u8; 16],
}

impl Dmx {
    pub fn new(cid: [u8; 16]) -> Self {
        Self {
            socket: None,
            seqs: HashMap::new(),
            cid,
        }
    }

    /// Where a frame goes and its bytes; nothing is sent.
    fn packet(
        &mut self,
        spec: &Value,
        allow_public: bool,
    ) -> Result<(SocketAddr, Vec<u8>), String> {
        let artnet = match text(spec, "protocol") {
            "artnet" => true,
            "sacn" => false,
            _ => return Err("Protocol must be Art-Net or sACN".into()),
        };
        let range = if artnet { 0..=32767 } else { 1..=63999 };
        let universe = spec["universe"]
            .as_u64()
            .filter(|u| range.contains(u))
            .ok_or(if artnet {
                "Art-Net universe is 0 to 32767"
            } else {
                "sACN universe is 1 to 63999"
            })? as u16;
        let bad = "DMX data must be 1 to 512 whole numbers from 0 to 255";
        let data: Vec<u8> = spec["data"]
            .as_array()
            .ok_or(bad)?
            .iter()
            .map(|v| v.as_u64().and_then(|v| u8::try_from(v).ok()).ok_or(bad))
            .collect::<Result<_, _>>()?;
        if data.is_empty() || data.len() > 512 {
            return Err(bad.into());
        }
        let port = if artnet {
            dmx::ARTNET_PORT
        } else {
            dmx::SACN_PORT
        };
        let host = text(spec, "host").trim();
        let to = match (host, artnet) {
            ("", true) => SocketAddr::from((Ipv4Addr::BROADCAST, port)),
            ("", false) => resolve(&dmx::sacn_multicast(universe), port, true)?,
            (h, _) => resolve(h, port, true)?,
        };
        let known = matches!(to.ip(), IpAddr::V4(a) if dmx::is_local(a)) || is_lan(to.ip());
        if !known && !allow_public {
            return Err(format!(
                "{} is not on this computer or the local network (Settings > OSC > Allow other hosts)",
                to.ip()
            ));
        }
        let seq = self.seqs.entry((artnet, universe)).or_insert(0);
        *seq = *seq % 255 + 1;
        let bytes = if artnet {
            dmx::artnet_packet(universe, *seq, &data)
        } else {
            let name = spec["name"]
                .as_str()
                .filter(|n| !n.is_empty())
                .unwrap_or("StageBay");
            let priority = spec["priority"].as_u64().unwrap_or(100).min(200) as u8;
            dmx::sacn_packet(universe, *seq, self.cid, name, priority, &data)
        };
        Ok((to, bytes))
    }

    pub fn send(&mut self, spec: &Value, allow_public: bool) -> Result<(), String> {
        let (to, bytes) = self.packet(spec, allow_public)?;
        if self.socket.is_none() {
            let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).map_err(|e| e.to_string())?;
            let _ = s.set_broadcast(true);
            let _ = s.set_multicast_ttl_v4(8);
            self.socket = Some(s);
        }
        let r = self.socket.as_ref().map(|s| s.send_to(&bytes, to));
        if let Some(Err(e)) = r {
            self.socket = None;
            return Err(e.to_string());
        }
        Ok(())
    }
}

/// So a looping show cannot flood the network.
pub struct Limiter {
    max: u32,
    since: Instant,
    n: u32,
}

impl Limiter {
    pub fn new(max: u32) -> Self {
        Self {
            max,
            since: Instant::now(),
            n: 0,
        }
    }
    pub fn allow(&mut self) -> bool {
        if self.since.elapsed() >= Duration::from_secs(1) {
            self.since = Instant::now();
            self.n = 0;
        }
        self.n += 1;
        self.n <= self.max
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_arguments() {
        assert_eq!(
            parse_args(r#"12 -0.5 true "two \"words\"" go 1.2.3"#),
            vec![
                json!(12.0),
                json!(-0.5),
                json!(true),
                json!("two \"words\""),
                json!("go"),
                json!("1.2.3")
            ]
        );
        assert!(parse_args("  ").is_empty());
    }

    #[test]
    fn only_the_local_network_unless_allowed() {
        let spec = |host: &str| json!({ "protocol": "udp", "host": host, "port": 9, "kind": "text", "text": "x" });
        assert!(
            send(&spec("8.8.8.8"), false)
                .unwrap_err()
                .contains("local network")
        );
        assert!(send(&spec("127.0.0.1"), false).is_ok());
        assert!(send(&json!({ "protocol": "udp", "host": "127.0.0.1", "port": 0, "kind": "text", "text": "x" }), false).is_err());
    }

    #[test]
    fn udp_and_tcp_payloads_arrive() {
        let u = UdpSocket::bind("127.0.0.1:0").unwrap();
        u.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let port = u.local_addr().unwrap().port();
        send(&json!({ "protocol": "udp", "host": "127.0.0.1", "port": port, "kind": "osc", "address": "/a", "args": "1 b" }), false).unwrap();
        let mut b = [0; 64];
        let n = u.recv(&mut b).unwrap();
        assert_eq!(
            osc::parse(&b[..n]).unwrap()[0].args,
            vec![json!(1), json!("b")]
        );
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        send(&json!({ "protocol": "tcp", "host": "127.0.0.1", "port": port, "kind": "hex", "hex": "0x01, ff" }), false).unwrap();
        let mut got = Vec::new();
        std::io::Read::read_to_end(&mut l.accept().unwrap().0, &mut got).unwrap();
        assert_eq!(got, [1, 255]);
    }

    #[test]
    fn lighting_frames_are_checked_and_numbered() {
        let mut d = Dmx::new([1; 16]);
        let f = json!({ "protocol": "artnet", "universe": 0, "host": "", "data": [1, 2] });
        let (to, a) = d.packet(&f, false).unwrap();
        assert_eq!(to.to_string(), "255.255.255.255:6454");
        assert_eq!((a[12], d.packet(&f, false).unwrap().1[12]), (1, 2));
        let bad = |p: &str, u: i64, h: &str, v: Value| json!({ "protocol": p, "universe": u, "host": h, "data": v });
        assert!(d.packet(&bad("sacn", 0, "", json!([1])), false).is_err());
        assert!(
            d.packet(&bad("sacn", 1, "8.8.8.8", json!([1])), false)
                .is_err()
        );
        assert!(d.packet(&bad("sacn", 1, "", json!([256])), false).is_err());
        assert!(d.packet(&bad("sacn", 1, "", json!([])), false).is_err());
    }
}
