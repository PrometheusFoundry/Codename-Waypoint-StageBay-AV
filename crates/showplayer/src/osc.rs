//! OSC 1.0 in and out over UDP and TCP, implemented for the StageBay media engine
//! (own code): messages and bundles, the same limits, both TCP framings.

use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

const MAX_DEPTH: usize = 8;
const MAX_MSGS: usize = 512;
const MAX_PACKET: usize = 64 * 1024;
const MAX_CONNS: usize = 16;

#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub address: String,
    pub args: Vec<Value>,
}

pub fn parse(buf: &[u8]) -> Result<Vec<Message>, String> {
    let mut out = Vec::new();
    parse_into(buf, 0, &mut out)?;
    Ok(out)
}

struct Cursor<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.at.checked_add(n).filter(|e| *e <= self.b.len());
        let end = end.ok_or("OSC: read past end of packet")?;
        let s = &self.b[self.at..end];
        self.at = end;
        Ok(s)
    }
    fn array<const N: usize>(&mut self) -> Result<[u8; N], String> {
        self.take(N)?
            .try_into()
            .map_err(|_| "OSC: short read".into())
    }
    fn string(&mut self) -> Result<String, String> {
        let rest = self.b.get(self.at..).unwrap_or(&[]);
        let n = rest
            .iter()
            .position(|c| *c == 0)
            .ok_or("OSC: unterminated string")?;
        let s = String::from_utf8_lossy(&rest[..n]).into_owned();
        self.at += (n + 4) & !3;
        Ok(s)
    }
}

fn parse_into(buf: &[u8], depth: usize, out: &mut Vec<Message>) -> Result<(), String> {
    let mut c = Cursor { b: buf, at: 0 };
    let address = c.string()?;
    if address == "#bundle" {
        if depth >= MAX_DEPTH {
            return Err("OSC: bundle nested too deep".into());
        }
        c.at += 8; // time tag: everything runs at once
        while c.at + 4 <= buf.len() {
            let size = i32::from_be_bytes(c.array()?);
            if size <= 0 || size % 4 != 0 || c.at + size as usize > buf.len() {
                return Err(format!("OSC: bad bundle element size {size}"));
            }
            parse_into(c.take(size as usize)?, depth + 1, out)?;
        }
        return Ok(());
    }
    if out.len() >= MAX_MSGS {
        return Err("OSC: too many messages in packet".into());
    }
    let mut args = Vec::new();
    if buf.get(c.at) == Some(&b',') {
        for t in c.string()?.chars().skip(1) {
            match t {
                'i' => args.push(json!(i32::from_be_bytes(c.array()?))),
                'f' => args.push(json!(f32::from_be_bytes(c.array()?) as f64)),
                'd' => args.push(json!(f64::from_be_bytes(c.array()?))),
                'h' => args.push(json!(i64::from_be_bytes(c.array()?))),
                's' | 'S' => args.push(json!(c.string()?)),
                'b' => {
                    let n = i32::from_be_bytes(c.array()?);
                    let n = usize::try_from(n).map_err(|_| "OSC: bad blob length")?;
                    args.push(json!(c.take(n)?));
                    c.at = (c.at + 3) & !3;
                }
                'T' => args.push(json!(true)),
                'F' => args.push(json!(false)),
                'N' => args.push(Value::Null),
                _ => {}
            }
        }
    }
    out.push(Message { address, args });
    Ok(())
}

fn pad(s: &str) -> Vec<u8> {
    let mut b = s.as_bytes().to_vec();
    b.push(0);
    b.resize((b.len() + 3) & !3, 0);
    b
}

/// Whole numbers go as `i`, others as `f`, as in the original.
pub fn encode(address: &str, args: &[Value]) -> Vec<u8> {
    let mut tags = String::from(",");
    let mut data = Vec::new();
    for a in args {
        match a {
            Value::Bool(v) => tags.push(if *v { 'T' } else { 'F' }),
            Value::Number(n) => {
                let v = n.as_f64().unwrap_or(0.0);
                if v.fract() == 0.0 && v.abs() <= i32::MAX as f64 {
                    tags.push('i');
                    data.extend((v as i32).to_be_bytes());
                } else {
                    tags.push('f');
                    data.extend((v as f32).to_be_bytes());
                }
            }
            Value::String(s) => {
                tags.push('s');
                data.extend(pad(s));
            }
            other => {
                tags.push('s');
                data.extend(pad(&other.to_string()));
            }
        }
    }
    let mut out = pad(address);
    out.extend(pad(&tags));
    out.extend(data);
    out
}

/// Empty list = everyone; this computer is always accepted.
pub fn allowed(ip: IpAddr, list: &[String]) -> bool {
    let list: Vec<&str> = list
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    let ip = ip.to_canonical();
    list.is_empty() || ip.is_loopback() || list.iter().any(|a| a.parse::<IpAddr>() == Ok(ip))
}

const END: u8 = 0xC0;
const ESC: u8 = 0xDB;
const ESC_END: u8 = 0xDC;
const ESC_ESC: u8 = 0xDD;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Framing {
    Length,
    Slip,
}

fn frame(p: &[u8], f: Framing) -> Vec<u8> {
    match f {
        Framing::Length => [&(p.len() as u32).to_be_bytes()[..], p].concat(),
        Framing::Slip => {
            let mut out = vec![END];
            for b in p {
                match *b {
                    END => out.extend([ESC, ESC_END]),
                    ESC => out.extend([ESC, ESC_ESC]),
                    b => out.push(b),
                }
            }
            out.push(END);
            out
        }
    }
}

/// OSC 1.0 length prefixes or OSC 1.1 SLIP, told apart by the first byte.
#[derive(Default)]
struct FrameReader {
    mode: Option<Framing>,
    buf: Vec<u8>,
    esc: bool,
}

impl FrameReader {
    fn push(&mut self, chunk: &[u8]) -> Result<Vec<Vec<u8>>, String> {
        let Some(first) = chunk.first() else {
            return Ok(vec![]);
        };
        let mode = *self.mode.get_or_insert(if *first == END {
            Framing::Slip
        } else {
            Framing::Length
        });
        let mut out = Vec::new();
        if mode == Framing::Slip {
            for b in chunk {
                if self.esc {
                    self.esc = false;
                    self.buf.push(match *b {
                        ESC_END => END,
                        ESC_ESC => ESC,
                        b => b,
                    });
                } else if *b == ESC {
                    self.esc = true;
                } else if *b == END {
                    if !self.buf.is_empty() {
                        out.push(std::mem::take(&mut self.buf));
                    }
                } else {
                    self.buf.push(*b);
                }
                if self.buf.len() > MAX_PACKET {
                    return Err("OSC TCP: packet too large".into());
                }
            }
            return Ok(out);
        }
        self.buf.extend(chunk);
        while self.buf.len() >= 4 {
            let n =
                u32::from_be_bytes([self.buf[0], self.buf[1], self.buf[2], self.buf[3]]) as usize;
            if n > MAX_PACKET {
                return Err("OSC TCP: packet too large".into());
            }
            if self.buf.len() < 4 + n {
                break;
            }
            let rest = self.buf.split_off(4 + n);
            let mut p = std::mem::replace(&mut self.buf, rest);
            p.drain(..4);
            if !p.is_empty() {
                out.push(p);
            }
        }
        Ok(out)
    }
}

/// Where a message came from: `ip:port` for UDP, `tcp:<n>` for a connection.
#[derive(Clone, Debug)]
pub struct From {
    pub addr: SocketAddr,
    pub tcp: Option<u64>,
}

type Conns = Arc<Mutex<HashMap<u64, (TcpStream, Framing)>>>;

/// The running listeners. Dropping it closes both ports.
pub struct Server {
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
    conns: Conns,
    /// Why TCP is not listening, when only UDP could start.
    pub tcp_error: Option<String>,
    #[cfg(test)]
    pub port: u16,
}

impl Server {
    pub fn start(
        bind: Ipv4Addr,
        port: u16,
        on_message: impl Fn(Message, From) + Send + Sync + 'static,
        warn: impl Fn(String) + Send + Sync + 'static,
        accept: impl Fn(IpAddr) -> bool + Send + Sync + 'static,
    ) -> Result<Self, String> {
        let udp = UdpSocket::bind((bind, port)).map_err(|e| e.to_string())?;
        let port = udp.local_addr().map_err(|e| e.to_string())?.port();
        udp.set_read_timeout(Some(Duration::from_millis(100)))
            .map_err(|e| e.to_string())?;
        let stop = Arc::new(AtomicBool::new(false));
        let on_message = Arc::new(on_message);
        let warn = Arc::new(warn);
        let conns: Conns = Arc::default();
        let mut threads = Vec::new();
        {
            let (stop, on_message, warn) = (stop.clone(), on_message.clone(), warn.clone());
            threads.push(std::thread::spawn(move || {
                let mut buf = vec![0u8; MAX_PACKET];
                let mut last_warn: Option<std::time::Instant> = None;
                while !stop.load(Ordering::Relaxed) {
                    let Ok((n, addr)) = udp.recv_from(&mut buf) else {
                        continue;
                    };
                    match parse(&buf[..n]) {
                        Ok(list) => list
                            .into_iter()
                            .for_each(|m| on_message(m, From { addr, tcp: None })),
                        Err(e) => {
                            if last_warn.is_none_or(|t| t.elapsed() > Duration::from_secs(60)) {
                                last_warn = Some(std::time::Instant::now());
                                warn(format!(
                                    "OSC: malformed packet from {} dropped: {e}",
                                    addr.ip()
                                ));
                            }
                        }
                    }
                }
            }));
        }
        let mut tcp_error = None;
        match TcpListener::bind((bind, port)).and_then(|l| l.set_nonblocking(true).map(|()| l)) {
            Err(e) => tcp_error = Some(e.to_string()),
            Ok(listener) => {
                let (stop, conns) = (stop.clone(), conns.clone());
                threads.push(std::thread::spawn(move || {
                    let next = AtomicU64::new(1);
                    while !stop.load(Ordering::Relaxed) {
                        let Ok((sock, addr)) = listener.accept() else {
                            std::thread::sleep(Duration::from_millis(50));
                            continue;
                        };
                        let full =
                            conns.lock().unwrap_or_else(|e| e.into_inner()).len() >= MAX_CONNS;
                        if full || !accept(addr.ip()) || sock.set_nonblocking(false).is_err() {
                            continue;
                        }
                        let _ = sock.set_nodelay(true);
                        let _ = sock.set_read_timeout(Some(Duration::from_millis(200)));
                        let id = next.fetch_add(1, Ordering::Relaxed);
                        let (stop, conns, on_message, warn) = (
                            stop.clone(),
                            conns.clone(),
                            on_message.clone(),
                            warn.clone(),
                        );
                        std::thread::spawn(move || {
                            if let Err(e) =
                                serve_tcp(sock, addr, id, &stop, &conns, on_message.as_ref())
                            {
                                warn(format!(
                                    "OSC TCP connection from {} dropped: {e}",
                                    addr.ip()
                                ));
                            }
                            conns.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
                        });
                    }
                }));
            }
        }
        Ok(Self {
            stop,
            threads,
            conns,
            tcp_error,
            #[cfg(test)]
            port,
        })
    }

    pub fn reply_tcp(&self, id: u64, address: &str, args: &[Value]) {
        let mut c = self.conns.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((s, f)) = c.get_mut(&id) {
            let _ = s.write_all(&frame(&encode(address, args), *f));
        }
    }
}

fn serve_tcp(
    mut sock: TcpStream,
    addr: SocketAddr,
    id: u64,
    stop: &AtomicBool,
    conns: &Conns,
    on_message: &(dyn Fn(Message, From) + Send + Sync),
) -> Result<(), String> {
    let mut reader = FrameReader::default();
    let mut buf = [0u8; 8192];
    while !stop.load(Ordering::Relaxed) {
        let n = match sock.read(&mut buf) {
            Ok(0) => return Ok(()),
            Ok(n) => n,
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                continue;
            }
            Err(_) => return Ok(()),
        };
        let packets = reader.push(&buf[..n])?;
        if let (Some(f), Ok(copy)) = (reader.mode, sock.try_clone()) {
            conns
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .entry(id)
                .or_insert((copy, f));
        }
        for p in packets {
            for m in parse(&p)? {
                on_message(
                    m,
                    From {
                        addr,
                        tcp: Some(id),
                    },
                );
            }
        }
    }
    Ok(())
}

impl Drop for Server {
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
    use std::sync::mpsc;

    #[test]
    fn round_trip_and_types() {
        let args = vec![
            json!(3),
            json!(0.5),
            json!("é ok"),
            json!(true),
            json!(false),
        ];
        let p = encode("/cue/1/start", &args);
        assert_eq!(p.len() % 4, 0);
        assert_eq!(
            parse(&p).unwrap(),
            vec![Message {
                address: "/cue/1/start".into(),
                args
            }]
        );
    }

    #[test]
    fn bundles_and_bad_packets() {
        let m = encode("/go", &[]);
        let mut b = pad("#bundle");
        b.extend([0; 8]);
        for _ in 0..2 {
            b.extend((m.len() as i32).to_be_bytes());
            b.extend(&m);
        }
        assert_eq!(parse(&b).unwrap().len(), 2);
        assert!(parse(b"/go").is_err());
        assert!(parse(&[b.clone(), vec![0, 0, 0, 3]].concat()).is_err());
        let mut short = pad("/x");
        short.extend(pad(",i"));
        assert!(parse(&short).is_err());
        let mut blob = pad("/x");
        blob.extend(pad(",b"));
        blob.extend((-1i32).to_be_bytes());
        assert!(parse(&blob).is_err());
    }

    #[test]
    fn allow_list() {
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        let l = vec!["192.168.1.20".to_string()];
        assert!(allowed(ip("10.0.0.1"), &[]));
        assert!(allowed(ip("127.0.0.1"), &l));
        assert!(allowed(ip("::ffff:192.168.1.20"), &l));
        assert!(!allowed(ip("192.168.1.21"), &l));
    }

    #[test]
    fn frames_split_anywhere() {
        let p = vec![1, END, ESC, 4];
        for f in [Framing::Length, Framing::Slip] {
            let bytes = [frame(&p, f), frame(&p, f)].concat();
            let mut r = FrameReader::default();
            let mut got = Vec::new();
            for b in &bytes {
                got.extend(r.push(&[*b]).unwrap());
            }
            assert_eq!(got, vec![p.clone(), p.clone()], "{f:?}");
        }
        assert!(FrameReader::default().push(&[1, 0, 0, 0]).is_err());
    }

    #[test]
    fn udp_and_tcp_reach_the_handler_and_tcp_gets_a_reply() {
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let s = Server::start(
            Ipv4Addr::LOCALHOST,
            0,
            move |m, f| tx.lock().unwrap().send((m, f)).unwrap(),
            |_| {},
            |_| true,
        )
        .unwrap();
        let to = (Ipv4Addr::LOCALHOST, s.port);
        UdpSocket::bind("127.0.0.1:0")
            .unwrap()
            .send_to(&encode("/go", &[]), to)
            .unwrap();
        let (m, f) = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!((m.address.as_str(), f.tcp), ("/go", None));
        assert_eq!(s.tcp_error, None);
        let mut c = TcpStream::connect(to).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        c.write_all(&frame(&encode("/q", &[]), Framing::Slip))
            .unwrap();
        let (_, f) = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        s.reply_tcp(f.tcp.unwrap(), "/a", &[json!(1)]);
        let want = frame(&encode("/a", &[json!(1)]), Framing::Slip);
        let mut got = vec![0; want.len()];
        c.read_exact(&mut got).unwrap();
        assert_eq!(got, want);
    }
}
