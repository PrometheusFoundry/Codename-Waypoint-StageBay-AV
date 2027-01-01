//! The network side of the media servers (ADR-0014, slice S): ask Resolume or
//! Smode what they hold, and send the orders `showctl::servers` builds.
//!
//! Every server is OFF at every start and nothing is sent to one that is off.
//! Only IPv4 literals on the local network are accepted, like the lighting and
//! OSC outputs (no host names, so no lookups). Resolume's webserver and the
//! Smode bridge have no password: show network only. UNVERIFIED on real
//! software; tested against a fake server on this machine.

use crate::dmxout::OscSender;
use cablepath_app_dto::{
    BrowseElementDto, DmxOrderDto, ItemOutcomeDto, ServerDto, ServerStatusDto,
};
use cablepath_showctl::command::{CommandState, Ledger};
use cablepath_showctl::servers::{
    self, Browse, HttpRequest, Item, Method, Order, Resolution, ServerKind, parse_elements,
};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::{Duration, Instant};

const CONNECT: Duration = Duration::from_millis(1000);
const IO: Duration = Duration::from_millis(2500);
/// A browse this young is used for the lookup before asking again.
const FRESH: Duration = Duration::from_secs(2);
const MAX_BODY: usize = 8 * 1024 * 1024;

#[derive(Default)]
pub struct ServerNet {
    on: HashSet<String>,
    cache: HashMap<String, (Instant, Browse)>,
    osc: Option<OscSender>,
    /// What the simulation server received, newest last.
    pub simulated: Vec<String>,
    /// Every command run through here and how far it got (ADR-0020).
    ledger: Ledger,
    /// The cue the next commands belong to; 0 when not set.
    cue_id: u32,
    /// Set by the last command: every order was an HTTP call whose status
    /// answered, so the server proved it acted. OSC and DMX have no reply.
    last_replied: bool,
    /// Moment given by the caller for ledger records, ms.
    now_ms: i64,
}

fn kind_of(s: &ServerDto) -> Result<ServerKind, String> {
    ServerKind::from_id(&s.kind)
        .ok_or_else(|| format!("type de serveur inconnu \u{ab}\u{a0}{}\u{a0}\u{bb}", s.kind))
}

/// The server's address: an IPv4 literal on the local network, never broadcast.
fn address(s: &ServerDto) -> Result<Ipv4Addr, String> {
    let host = s.host.trim();
    let host = if host.is_empty() || host.eq_ignore_ascii_case("localhost") {
        "127.0.0.1"
    } else {
        host
    };
    let ip: Ipv4Addr = host.parse().map_err(|_| {
        format!("Adresse \u{ab}\u{a0}{host}\u{a0}\u{bb} refus\u{e9}e : entrez une adresse IPv4 (pas de nom d\u{2019}h\u{f4}te).")
    })?;
    if !cablepath_showctl::dmx::is_local(ip) || ip.is_broadcast() {
        return Err(format!(
            "Adresse {ip} refus\u{e9}e : le contr\u{f4}le des serveurs reste sur le r\u{e9}seau local."
        ));
    }
    Ok(ip)
}

fn port(v: i64, default: u16) -> Result<u16, String> {
    if v == 0 {
        return Ok(default);
    }
    u16::try_from(v)
        .ok()
        .filter(|p| *p > 0)
        .ok_or_else(|| format!("port {v} invalide"))
}

fn chunked(body: &[u8]) -> Result<Vec<u8>, String> {
    let bad = || "r\u{e9}ponse HTTP en morceaux illisible".to_string();
    let mut out = Vec::new();
    let mut rest = body;
    loop {
        let nl = rest.windows(2).position(|w| w == b"\r\n").ok_or_else(bad)?;
        let size_text = std::str::from_utf8(&rest[..nl]).map_err(|_| bad())?;
        let size = usize::from_str_radix(size_text.split(';').next().unwrap_or("").trim(), 16)
            .map_err(|_| bad())?;
        rest = &rest[nl + 2..];
        if size == 0 {
            return Ok(out);
        }
        if rest.len() < size + 2 {
            return Err(bad());
        }
        out.extend_from_slice(&rest[..size]);
        rest = &rest[size + 2..];
    }
}

/// One HTTP/1.1 call, `Connection: close`. Returns the status and the body.
fn http(ip: Ipv4Addr, port: u16, req: &HttpRequest) -> Result<(u16, String), String> {
    let to = SocketAddr::from((ip, port));
    let mut s = TcpStream::connect_timeout(&to, CONNECT)
        .map_err(|e| format!("{to} ne r\u{e9}pond pas : {e}"))?;
    s.set_read_timeout(Some(IO)).ok();
    s.set_write_timeout(Some(IO)).ok();
    let body = req.body.as_deref().unwrap_or("");
    let mut head = format!(
        "{} {} HTTP/1.1\r\nHost: {ip}:{port}\r\nConnection: close\r\nAccept: application/json\r\n",
        req.method.as_str(),
        req.path
    );
    if req.body.is_some() {
        head.push_str(&format!(
            "Content-Type: application/json\r\nContent-Length: {}\r\n",
            body.len()
        ));
    } else if req.method != Method::Get {
        head.push_str("Content-Length: 0\r\n");
    }
    head.push_str("\r\n");
    s.write_all(head.as_bytes())
        .and_then(|_| s.write_all(body.as_bytes()))
        .map_err(|e| format!("envoi vers {to} impossible : {e}"))?;
    let mut raw = Vec::new();
    s.take(MAX_BODY as u64 + 65_536)
        .read_to_end(&mut raw)
        .map_err(|e| format!("lecture de {to} impossible : {e}"))?;
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| format!("{to} a r\u{e9}pondu autre chose que du HTTP"))?;
    let head = String::from_utf8_lossy(&raw[..split]).to_string();
    let status: u16 = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|c| c.parse().ok())
        .ok_or_else(|| format!("{to} a r\u{e9}pondu autre chose que du HTTP"))?;
    let mut body = raw[split + 4..].to_vec();
    if head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        body = chunked(&body)?;
    }
    if body.len() > MAX_BODY {
        return Err("r\u{e9}ponse trop grande".into());
    }
    Ok((status, String::from_utf8_lossy(&body).into_owned()))
}

fn manual(s: &ServerDto) -> Result<Browse, String> {
    Ok(Browse {
        elements: parse_elements(&s.elements)?,
    })
}

impl ServerNet {
    pub fn new() -> Self {
        Self::default()
    }

    /// Switch a server on or off. Off forgets what was read from it.
    pub fn set_on(&mut self, id: &str, on: bool) {
        if on {
            self.on.insert(id.to_string());
        } else {
            self.on.remove(id);
            self.cache.remove(id);
        }
    }

    pub fn is_on(&self, id: &str) -> bool {
        self.on.contains(id)
    }

    pub fn all_off(&mut self) {
        self.on.clear();
        self.cache.clear();
    }

    /// Green or red light. A server that is off is not contacted.
    pub fn status(&self, s: &ServerDto) -> ServerStatusDto {
        let mk = |online: Option<bool>, message: String| ServerStatusDto {
            id: s.id.clone(),
            online,
            message,
        };
        if !self.is_on(&s.id) {
            return mk(None, "\u{e9}teint".into());
        }
        let probe = || -> Result<Option<bool>, String> {
            let ip = address(s)?;
            match kind_of(s)? {
                ServerKind::Smode => {
                    let (code, _) = http(
                        ip,
                        port(s.port, ServerKind::Smode.default_port())?,
                        &servers::smode::version_request(),
                    )?;
                    Ok(Some((200..300).contains(&code)))
                }
                ServerKind::Resolume => {
                    let req = HttpRequest {
                        method: Method::Get,
                        path: format!("{}/product", servers::resolume::API),
                        body: None,
                    };
                    let (code, _) =
                        http(ip, port(s.port, ServerKind::Resolume.default_port())?, &req)?;
                    Ok(Some((200..300).contains(&code)))
                }
                ServerKind::Simulation => Ok(Some(true)),
                _ => Ok(None),
            }
        };
        match probe() {
            Ok(Some(true)) => mk(Some(true), "en ligne".into()),
            Ok(Some(false)) => mk(Some(false), "r\u{e9}pond mais refuse".into()),
            Ok(None) => mk(None, "envoi seulement, aucune r\u{e9}ponse possible".into()),
            Err(e) => mk(Some(false), e),
        }
    }

    fn fetch(&mut self, s: &ServerDto) -> Result<Browse, String> {
        let kind = kind_of(s)?;
        let mut b = match kind {
            ServerKind::Resolume => {
                let ip = address(s)?;
                let (code, body) = http(
                    ip,
                    port(s.port, kind.default_port())?,
                    &servers::resolume::browse_request(),
                )?;
                if !(200..300).contains(&code) {
                    return Err(format!("Resolume a r\u{e9}pondu {code}"));
                }
                servers::resolume::parse_composition(&body)?
            }
            ServerKind::Smode => {
                let ip = address(s)?;
                let (code, body) = http(
                    ip,
                    port(s.port, kind.default_port())?,
                    &servers::smode::browse_request(),
                )?;
                if !(200..300).contains(&code) {
                    return Err(format!("Smode a r\u{e9}pondu {code}"));
                }
                servers::smode::parse_contents(&body)?
            }
            _ => Browse::default(),
        };
        // What was typed in by hand sits beside what the server reports.
        b.elements.extend(manual(s)?.elements);
        self.cache.insert(s.id.clone(), (Instant::now(), b.clone()));
        Ok(b)
    }

    /// Read what the server holds. Refused while it is off.
    pub fn browse(&mut self, s: &ServerDto) -> Result<Vec<BrowseElementDto>, String> {
        if !self.is_on(&s.id) {
            return Err("le serveur est \u{e9}teint : allumez-le d\u{2019}abord".into());
        }
        let b = self.fetch(s).inspect_err(|_| {
            self.cache.remove(&s.id);
        })?;
        Ok(b.elements
            .iter()
            .map(|e| BrowseElementDto {
                element: e.to_ref(),
                duration_s: e.duration_s,
            })
            .collect())
    }

    fn send_osc(
        &mut self,
        s: &ServerDto,
        kind: ServerKind,
        address_: &str,
        args: &[String],
    ) -> Result<(), String> {
        let ip = address(s)?;
        let to = match kind {
            ServerKind::Resolume => port(s.osc_port, ServerKind::RESOLUME_OSC_PORT)?,
            _ => port(s.port, kind.default_port())?,
        };
        if self.osc.is_none() {
            self.osc = Some(OscSender::new()?);
        }
        self.osc
            .as_ref()
            .map(|o| o.send(&ip.to_string(), to, address_, args))
            .transpose()?;
        Ok(())
    }

    /// The commands run so far, for the cue list to show.
    pub fn ledger(&self) -> &Ledger {
        &self.ledger
    }

    /// The ledger as the screen shows it, newest first.
    pub fn ledger_rows(&self) -> Vec<cablepath_app_dto::showcontrol::CommandRecordDto> {
        let mut rows: Vec<_> = self
            .ledger
            .records()
            .iter()
            .map(|r| cablepath_app_dto::showcontrol::CommandRecordDto {
                id: r.id,
                cue_id: r.cue_id,
                adapter: r.adapter.clone(),
                state: match r.state {
                    CommandState::Planned => "planned",
                    CommandState::Ready => "ready",
                    CommandState::Triggered => "triggered",
                    CommandState::Sent => "sent",
                    CommandState::Acknowledged => "acknowledged",
                    CommandState::Failed => "failed",
                    CommandState::Unknown => "unknown",
                }
                .into(),
                confirmed: r.state.is_confirmed(),
                can_acknowledge: r.can_acknowledge,
                reason: r.reason.clone(),
                at_ms: r.at_ms,
            })
            .collect();
        rows.reverse();
        rows
    }

    /// Say which cue and moment the next commands belong to.
    pub fn set_context(&mut self, cue_id: u32, now_ms: i64) {
        self.cue_id = cue_id;
        self.now_ms = now_ms;
    }

    /// Run one item and record how far it got. "Sent" is never shown as done:
    /// only an HTTP answer in the 2xx range is Acknowledged.
    fn run_one(&mut self, servers_: &[ServerDto], index: usize, item: &Item) -> ItemOutcomeDto {
        self.last_replied = false;
        let o = self.run_one_inner(servers_, index, item);
        let replied = self.last_replied && o.status == "sent";
        let id = self
            .ledger
            .plan(self.cue_id, &item.server, replied, self.now_ms);
        let t = self.now_ms;
        let l = &mut self.ledger;
        let steps: &[CommandState] = match o.status.as_str() {
            "sent" if replied => &[
                CommandState::Ready,
                CommandState::Triggered,
                CommandState::Sent,
                CommandState::Acknowledged,
            ],
            "sent" | "simulated" => &[
                CommandState::Ready,
                CommandState::Triggered,
                CommandState::Sent,
            ],
            _ => &[],
        };
        for st in steps {
            let _ = l.advance(id, *st, None, t);
        }
        if steps.is_empty() {
            let why = if o.message.trim().is_empty() {
                "refus\u{e9}"
            } else {
                o.message.as_str()
            };
            let _ = l.advance(id, CommandState::Failed, Some(why), t);
        }
        o
    }

    fn run_one_inner(
        &mut self,
        servers_: &[ServerDto],
        index: usize,
        item: &Item,
    ) -> ItemOutcomeDto {
        let out = |status: &str, message: String| ItemOutcomeDto {
            index,
            status: status.into(),
            message,
            followed: None,
            dmx: Vec::new(),
        };
        let Some(s) = servers_.iter().find(|s| s.id == item.server) else {
            return out("error", "ce serveur n\u{2019}existe plus".into());
        };
        let kind = match kind_of(s) {
            Ok(k) => k,
            Err(e) => return out("error", e),
        };
        if !self.is_on(&s.id) {
            return out(
                "off",
                format!("{} est \u{e9}teint : rien n\u{2019}est envoy\u{e9}", s.name),
            );
        }
        // Look the element up, asking the server again once when the answer
        // that was kept says it is gone.
        let mut browse = match self.cache.get(&s.id) {
            Some((t, b)) if t.elapsed() < FRESH => b.clone(),
            _ => match self.fetch(s) {
                Ok(b) => b,
                Err(e) if kind.browsable() => return out("error", e),
                Err(_) => Browse::default(),
            },
        };
        let was_fresh = self
            .cache
            .get(&s.id)
            .is_some_and(|(t, _)| t.elapsed() < FRESH);
        let mut result = servers::orders(kind, item, &browse);
        if result.as_ref().is_err_and(|e| e.starts_with("INTROUVABLE"))
            && kind.browsable()
            && !was_fresh
        {
            match self.fetch(s) {
                Ok(b) => {
                    browse = b;
                    result = servers::orders(kind, item, &browse);
                }
                Err(e) => return out("error", e),
            }
        }
        let orders = match result {
            Ok(o) => o,
            Err(e) if e.starts_with("INTROUVABLE") => return out("not_found", e),
            Err(e) => return out("error", e),
        };
        let followed = match servers::resolve(&item.element, &browse) {
            Resolution::Found {
                element,
                renamed,
                moved,
            } if renamed || moved => Some(element.to_ref()),
            _ => None,
        };
        let mut o = out("sent", String::new());
        o.followed = followed;
        let mut sent = 0;
        let mut all_http = true;
        for order in orders {
            if !matches!(order, Order::Http(_)) {
                all_http = false;
            }
            match order {
                Order::Http(req) => {
                    let sent_ok = address(s).and_then(|ip| {
                        let p = port(s.port, kind.default_port())?;
                        http(ip, p, &req).and_then(|(code, _)| {
                            if (200..300).contains(&code) {
                                Ok(())
                            } else {
                                Err(format!(
                                    "{} a r\u{e9}pondu {code} \u{e0} {} {}",
                                    s.name,
                                    req.method.as_str(),
                                    req.path
                                ))
                            }
                        })
                    });
                    if let Err(e) = sent_ok {
                        self.cache.remove(&s.id);
                        o.status = "error".into();
                        o.message = e;
                        return o;
                    }
                    sent += 1;
                }
                Order::Osc { address: a, args } => {
                    if kind == ServerKind::Simulation {
                        self.simulated.push(format!("{a} {}", args.join(" ")));
                    } else if let Err(e) = self.send_osc(s, kind, &a, &args) {
                        o.status = "error".into();
                        o.message = e;
                        return o;
                    }
                    sent += 1;
                }
                Order::Dmx { channel, value } => {
                    o.dmx.push(DmxOrderDto {
                        server: s.id.clone(),
                        channel,
                        value,
                    });
                    sent += 1;
                }
            }
        }
        if kind == ServerKind::Simulation {
            o.status = "simulated".into();
        }
        self.last_replied = sent > 0 && all_http && kind != ServerKind::Simulation;
        o.message = if sent == 0 {
            "rien \u{e0} envoyer (OFF d\u{2019}un d\u{e9}clencheur)".into()
        } else {
            format!("{sent} ordre(s) envoy\u{e9}(s) \u{e0} {}", s.name)
        };
        o
    }

    /// Run the actions of one server cue, one outcome each, in order. A failure
    /// in one action does not stop the others.
    pub fn run(&mut self, servers_: &[ServerDto], items: &[Item]) -> Vec<ItemOutcomeDto> {
        items
            .iter()
            .enumerate()
            .map(|(i, it)| self.run_one(servers_, i, it))
            .collect()
    }
}
