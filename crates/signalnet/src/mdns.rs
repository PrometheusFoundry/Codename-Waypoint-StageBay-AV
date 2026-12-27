//! Minimal DNS-SD (mDNS) reader for `_ndi._tcp.local`. NDI senders announce
//! themselves with this public service type; reading the announcement needs no
//! NDI SDK. Malformed or hostile packets yield fewer sources, never a panic.

use std::collections::BTreeMap;
use std::net::Ipv4Addr;

pub const NDI_SERVICE: &str = "_ndi._tcp.local";

const TYPE_A: u16 = 1;
const TYPE_PTR: u16 = 12;
const TYPE_TXT: u16 = 16;
const TYPE_SRV: u16 = 33;

/// One announced NDI sender. `name` is the instance label, for example
/// `STUDIO-PC (Camera 1)`. Nothing here claims the stream is up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NdiSource {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub addresses: Vec<Ipv4Addr>,
    /// Raw TXT key/values as announced (kept, never interpreted).
    pub txt: BTreeMap<String, String>,
}

/// A one-shot mDNS question for NDI senders (unicast-response bit off).
pub fn ndi_query() -> Vec<u8> {
    let mut p = vec![0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for label in NDI_SERVICE.split('.') {
        p.push(label.len() as u8);
        p.extend_from_slice(label.as_bytes());
    }
    p.push(0);
    p.extend_from_slice(&TYPE_PTR.to_be_bytes());
    p.extend_from_slice(&1u16.to_be_bytes());
    p
}

fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?]))
}

/// Reads a (possibly compressed) name. Returns the dotted name and the offset
/// after it in the original position. Pointer loops are cut at 16 jumps.
fn name_at(b: &[u8], mut i: usize) -> Option<(String, usize)> {
    let mut out: Vec<String> = Vec::new();
    let mut end: Option<usize> = None;
    let mut jumps = 0;
    loop {
        let len = *b.get(i)? as usize;
        if len == 0 {
            i += 1;
            break;
        }
        if len & 0xC0 == 0xC0 {
            let off = ((len & 0x3F) << 8) | *b.get(i + 1)? as usize;
            if end.is_none() {
                end = Some(i + 2);
            }
            jumps += 1;
            if jumps > 16 {
                return None;
            }
            i = off;
            continue;
        }
        if len & 0xC0 != 0 {
            return None;
        }
        let s = b.get(i + 1..i + 1 + len)?;
        out.push(String::from_utf8_lossy(s).into_owned());
        i += 1 + len;
    }
    Some((out.join("."), end.unwrap_or(i)))
}

struct Rec {
    name: String,
    typ: u16,
    data: usize,
    len: usize,
}

fn records(b: &[u8]) -> Option<Vec<Rec>> {
    let qd = u16_at(b, 4)? as usize;
    let rr = u16_at(b, 6)? as usize + u16_at(b, 8)? as usize + u16_at(b, 10)? as usize;
    let mut i = 12;
    for _ in 0..qd {
        i = name_at(b, i)?.1 + 4;
    }
    let mut out = Vec::new();
    for _ in 0..rr.min(512) {
        let (name, n) = name_at(b, i)?;
        let typ = u16_at(b, n)?;
        let len = u16_at(b, n + 8)? as usize;
        let data = n + 10;
        b.get(data..data + len)?;
        out.push(Rec {
            name,
            typ,
            data,
            len,
        });
        i = data + len;
    }
    Some(out)
}

/// Sources announced in one mDNS reply, sorted by name. A reply without an
/// `_ndi._tcp` pointer gives an empty list. Senders whose SRV record is not in
/// the same packet are skipped (they will show up in a later reply).
pub fn parse_ndi_sources(packet: &[u8]) -> Vec<NdiSource> {
    let Some(recs) = records(packet) else {
        return Vec::new();
    };
    let suffix = format!(".{NDI_SERVICE}");
    let mut found: BTreeMap<String, NdiSource> = BTreeMap::new();
    for r in recs
        .iter()
        .filter(|r| r.typ == TYPE_PTR && r.name.eq_ignore_ascii_case(NDI_SERVICE))
    {
        if let Some((inst, _)) = name_at(packet, r.data) {
            let label = inst
                .strip_suffix(&suffix)
                .map(str::to_owned)
                .unwrap_or_else(|| inst.clone());
            found.entry(inst).or_insert(NdiSource {
                name: label,
                host: String::new(),
                port: 0,
                addresses: Vec::new(),
                txt: BTreeMap::new(),
            });
        }
    }
    for r in &recs {
        if r.typ == TYPE_SRV && r.len >= 7 {
            if let (Some(src), Some(port), Some((host, _))) = (
                found.get_mut(&r.name),
                u16_at(packet, r.data + 4),
                name_at(packet, r.data + 6),
            ) {
                src.port = port;
                src.host = host;
            }
        } else if r.typ == TYPE_TXT
            && let Some(src) = found.get_mut(&r.name)
        {
            {
                let end = r.data + r.len;
                let mut i = r.data;
                while i < end {
                    let l = packet[i] as usize;
                    let Some(s) = packet.get(i + 1..(i + 1 + l).min(end)) else {
                        break;
                    };
                    let s = String::from_utf8_lossy(s);
                    match s.split_once('=') {
                        Some((k, v)) => src.txt.insert(k.to_owned(), v.to_owned()),
                        None => src.txt.insert(s.into_owned(), String::new()),
                    };
                    i += 1 + l;
                }
            }
        }
    }
    for r in recs.iter().filter(|r| r.typ == TYPE_A && r.len == 4) {
        let ip = Ipv4Addr::new(
            packet[r.data],
            packet[r.data + 1],
            packet[r.data + 2],
            packet[r.data + 3],
        );
        for s in found
            .values_mut()
            .filter(|s| s.host.eq_ignore_ascii_case(&r.name))
        {
            if !s.addresses.contains(&ip) {
                s.addresses.push(ip);
            }
        }
    }
    let mut v: Vec<NdiSource> = found.into_values().filter(|s| s.port != 0).collect();
    v.sort_by(|a, b| a.name.cmp(&b.name));
    v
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
        v.extend_from_slice(&[0x80, 1, 0, 0, 0, 120]);
        v.extend_from_slice(&(data.len() as u16).to_be_bytes());
        v.extend_from_slice(data);
        v
    }
    /// Synthetic reply: one sender with PTR, SRV, TXT and A records.
    fn reply(instance: &str, host: &str, port: u16, ip: [u8; 4]) -> Vec<u8> {
        let inst = format!("{instance}.{NDI_SERVICE}");
        let mut srv = vec![0, 0, 0, 0];
        srv.extend_from_slice(&port.to_be_bytes());
        srv.extend(name(host));
        let txt = [b"\x07ver=5.0".as_slice(), b"\x05flag!"].concat();
        let mut p = vec![0, 0, 0x84, 0, 0, 0, 0, 4, 0, 0, 0, 0];
        p.extend(rr(&name(NDI_SERVICE), TYPE_PTR, &name(&inst)));
        p.extend(rr(&name(&inst), TYPE_SRV, &srv));
        p.extend(rr(&name(&inst), TYPE_TXT, &txt));
        p.extend(rr(&name(host), TYPE_A, &ip));
        p
    }

    #[test]
    fn query_asks_for_ndi_ptr() {
        let q = ndi_query();
        assert_eq!(u16_at(&q, 4), Some(1));
        let (n, end) = name_at(&q, 12).unwrap();
        assert_eq!(n, NDI_SERVICE);
        assert_eq!(u16_at(&q, end), Some(TYPE_PTR));
    }

    #[test]
    fn reads_one_sender() {
        let s = parse_ndi_sources(&reply(
            "STUDIO (Cam 1)",
            "studio.local",
            5961,
            [10, 0, 0, 7],
        ));
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].name, "STUDIO (Cam 1)");
        assert_eq!(s[0].host, "studio.local");
        assert_eq!(s[0].port, 5961);
        assert_eq!(s[0].addresses, vec![Ipv4Addr::new(10, 0, 0, 7)]);
        assert_eq!(s[0].txt["ver"], "5.0");
        assert_eq!(s[0].txt["flag!"], "");
    }

    #[test]
    fn garbage_and_truncation_never_panic() {
        let good = reply("A", "a.local", 5960, [1, 2, 3, 4]);
        for n in 0..good.len() {
            let _ = parse_ndi_sources(&good[..n]);
        }
        assert!(parse_ndi_sources(&[0xFF; 64]).is_empty());
        assert!(parse_ndi_sources(&[]).is_empty());
    }

    #[test]
    fn compression_loop_is_cut() {
        let mut p = vec![0, 0, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 0];
        p.extend_from_slice(&[0xC0, 12]); // points at itself
        p.extend_from_slice(&[0, 12, 0, 1, 0, 0, 0, 0, 0, 0]);
        assert!(parse_ndi_sources(&p).is_empty());
    }

    #[test]
    fn sender_without_srv_in_packet_is_skipped() {
        let inst = format!("B.{NDI_SERVICE}");
        let mut p = vec![0, 0, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 0];
        p.extend(rr(&name(NDI_SERVICE), TYPE_PTR, &name(&inst)));
        assert!(parse_ndi_sources(&p).is_empty());
    }
}
