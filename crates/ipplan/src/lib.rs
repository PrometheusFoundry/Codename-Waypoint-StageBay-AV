//! IP list (AV OFFICE parity A38, slice D of ADR-0014).
//!
//! One source of truth: a device's main address is `cablepath_gear::Item::ip`. This
//! crate stores only what the equipment model cannot hold: the networks, extra
//! per-port addresses, and justifications for accepted findings. The list is derived,
//! so editing it writes back to the item (two-way) and nothing is stored twice.
//!
//! IPv4 only for now (UNVERIFIED against IPv6 needs). Text that does not parse stays
//! in the list exactly as typed and is reported as a finding, never repaired.
//! Findings are never dismissed automatically; acceptance needs a written reason.
//! Messages are French, like the other core crates.

pub mod topology;

use cablepath_gear::Gear;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::net::Ipv4Addr;

/// One declared network, for example "Contr\u{f4}le" `10.0.1.0/24`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Network {
    pub id: String,
    pub name: String,
    /// `a.b.c.d/len`, as typed. Parsed on demand.
    pub cidr: String,
    #[serde(default)]
    pub vlan: Option<u16>,
}

/// An address beyond the item's main one (a second NIC, a port, a virtual IP).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    /// Equipment item id; empty for a device that is not in the equipment list.
    #[serde(default)]
    pub device: String,
    /// Free label (port, interface, or the device name when `device` is empty).
    #[serde(default)]
    pub label: String,
    pub ip: String,
    /// Network id; empty = deduced from the address.
    #[serde(default)]
    pub network: String,
    #[serde(default)]
    pub note: String,
}

/// A finding the user accepted, with the reason.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Acceptance {
    pub key: String,
    pub justification: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IpPlan {
    #[serde(default)]
    pub networks: Vec<Network>,
    #[serde(default)]
    pub entries: Vec<Entry>,
    #[serde(default)]
    pub accepted: Vec<Acceptance>,
    /// Switches, port links and uplinks (see [`topology`]).
    #[serde(default)]
    pub switches: Vec<topology::Switch>,
    #[serde(default)]
    pub links: Vec<topology::PortLink>,
    #[serde(default)]
    pub uplinks: Vec<topology::Uplink>,
}

/// Where a row of the list is stored, so an edit goes to the right place.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RowRef {
    /// `Item::ip` of this equipment item.
    Item(String),
    /// An [`Entry`] of the plan, by id.
    Entry(String),
    /// `PortInfo::ip` of a port of an equipment item (item id, port id), typed on the Gear page.
    Port(String, String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub at: RowRef,
    /// Equipment item id, or empty.
    pub device: String,
    /// Item name, or the entry label when the device is unknown.
    pub name: String,
    /// Interface label; empty for the item's main address.
    pub label: String,
    /// The text exactly as stored.
    pub ip: String,
    /// Network id (explicit or deduced), empty when none matches.
    pub network: String,
    pub note: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    /// Stable key, also what an [`Acceptance`] refers to.
    pub key: String,
    pub severity: Severity,
    pub message: String,
    /// Rows concerned.
    pub rows: Vec<RowRef>,
    /// The written reason when the user accepted it; `None` = open.
    pub accepted: Option<String>,
}

pub fn parse_ip(text: &str) -> Option<Ipv4Addr> {
    text.trim().parse().ok()
}

/// `(network address, prefix length)` of `a.b.c.d/len`, host bits ignored.
pub fn parse_cidr(text: &str) -> Option<(u32, u8)> {
    let (a, l) = text.trim().split_once('/')?;
    let ip = parse_ip(a)?;
    let len: u8 = l.trim().parse().ok()?;
    if len > 32 {
        return None;
    }
    let mask = if len == 0 { 0 } else { u32::MAX << (32 - len) };
    Some((u32::from(ip) & mask, len))
}

fn contains(cidr: &str, ip: Ipv4Addr) -> Option<bool> {
    let (net, len) = parse_cidr(cidr)?;
    let mask = if len == 0 { 0 } else { u32::MAX << (32 - len) };
    Some(u32::from(ip) & mask == net)
}

impl IpPlan {
    pub fn network(&self, id: &str) -> Option<&Network> {
        self.networks.iter().find(|n| n.id == id)
    }

    pub fn add_network(
        &mut self,
        id: &str,
        name: &str,
        cidr: &str,
        vlan: Option<u16>,
    ) -> Result<(), String> {
        let id = id.trim();
        if id.is_empty() {
            return Err("Identifiant de r\u{e9}seau requis.".into());
        }
        if self.network(id).is_some() {
            return Err(format!(
                "Le r\u{e9}seau \u{ab}\u{a0}{id}\u{a0}\u{bb} existe d\u{e9}j\u{e0}."
            ));
        }
        if parse_cidr(cidr).is_none() {
            return Err("Plage invalide : \u{e9}crivez par exemple 10.0.1.0/24 (IPv4).".into());
        }
        self.networks.push(Network {
            id: id.into(),
            name: if name.trim().is_empty() {
                id.into()
            } else {
                name.trim().into()
            },
            cidr: cidr.trim().into(),
            vlan,
        });
        Ok(())
    }

    /// Remove a network. Rows that named it fall back to deduction by address.
    pub fn remove_network(&mut self, id: &str) {
        self.networks.retain(|n| n.id != id);
        for e in &mut self.entries {
            if e.network == id {
                e.network.clear();
            }
        }
    }

    pub fn add_entry(&mut self, e: Entry) -> Result<(), String> {
        let id = e.id.trim();
        if id.is_empty() {
            return Err("Identifiant d\u{2019}adresse requis.".into());
        }
        if self.entries.iter().any(|x| x.id == id) {
            return Err(format!(
                "L\u{2019}adresse \u{ab}\u{a0}{id}\u{a0}\u{bb} existe d\u{e9}j\u{e0}."
            ));
        }
        self.entries.push(Entry { id: id.into(), ..e });
        Ok(())
    }

    pub fn remove_entry(&mut self, id: &str) {
        self.entries.retain(|e| e.id != id);
    }

    /// Network id for an address: first declared network that contains it.
    fn deduce(&self, ip: &str) -> String {
        let Some(addr) = parse_ip(ip) else {
            return String::new();
        };
        self.networks
            .iter()
            .find(|n| contains(&n.cidr, addr) == Some(true))
            .map(|n| n.id.clone())
            .unwrap_or_default()
    }

    /// Every address of the project, equipment first (in list order), then extra
    /// entries. Items with an empty `ip` are not listed (use [`missing`]).
    pub fn list(&self, gear: &Gear) -> Vec<Row> {
        let mut rows = Vec::new();
        for it in gear.items.iter().filter(|i| !i.ip.trim().is_empty()) {
            rows.push(Row {
                at: RowRef::Item(it.id.clone()),
                device: it.id.clone(),
                name: it.name.clone(),
                label: String::new(),
                ip: it.ip.clone(),
                network: self.deduce(&it.ip),
                note: String::new(),
            });
        }
        for it in &gear.items {
            for (port, info) in it.port_info.iter().filter(|(_, i)| !i.ip.trim().is_empty()) {
                let label = it.port(port).map(|(_, p)| p.label.clone()).unwrap_or_else(|| port.clone());
                let note = [info.resolution.as_str(), info.rate.as_str(), info.note.as_str()]
                    .iter()
                    .filter(|t| !t.is_empty())
                    .copied()
                    .collect::<Vec<_>>()
                    .join(" \u{b7} ");
                rows.push(Row {
                    at: RowRef::Port(it.id.clone(), port.clone()),
                    device: it.id.clone(),
                    name: it.name.clone(),
                    label,
                    ip: info.ip.clone(),
                    network: self.deduce(&info.ip),
                    note,
                });
            }
        }
        for e in &self.entries {
            let name = gear
                .item(&e.device)
                .map(|i| i.name.clone())
                .unwrap_or_else(|| e.label.clone());
            rows.push(Row {
                at: RowRef::Entry(e.id.clone()),
                device: e.device.clone(),
                name,
                label: e.label.clone(),
                ip: e.ip.clone(),
                network: if e.network.is_empty() {
                    self.deduce(&e.ip)
                } else {
                    e.network.clone()
                },
                note: e.note.clone(),
            });
        }
        rows
    }

    /// Equipment items that have no address yet.
    pub fn missing<'a>(&self, gear: &'a Gear) -> Vec<&'a str> {
        gear.items
            .iter()
            .filter(|i| i.ip.trim().is_empty())
            .map(|i| i.id.as_str())
            .collect()
    }

    /// Two-way edit: write an address back to where the row lives.
    pub fn set_ip(&mut self, gear: &mut Gear, at: &RowRef, ip: &str) -> Result<(), String> {
        match at {
            RowRef::Item(id) => {
                let it = gear
                    .items
                    .iter_mut()
                    .find(|i| &i.id == id)
                    .ok_or("Appareil introuvable.")?;
                it.ip = ip.trim().into();
            }
            RowRef::Port(item, port) => {
                let mut info = gear
                    .item(item)
                    .and_then(|i| i.port_info.get(port).cloned())
                    .unwrap_or_default();
                info.ip = ip.trim().into();
                gear.set_port_info(item, port, info)?;
            }
            RowRef::Entry(id) => {
                let e = self
                    .entries
                    .iter_mut()
                    .find(|e| &e.id == id)
                    .ok_or("Adresse introuvable.")?;
                e.ip = ip.trim().into();
            }
        }
        Ok(())
    }

    /// Accept a finding with a written reason. A blank reason is refused.
    pub fn accept(&mut self, key: &str, justification: &str) -> Result<(), String> {
        let j = justification.trim();
        if j.is_empty() {
            return Err("Une justification \u{e9}crite est requise pour accepter.".into());
        }
        self.accepted.retain(|a| a.key != key);
        self.accepted.push(Acceptance {
            key: key.into(),
            justification: j.into(),
        });
        Ok(())
    }

    /// Withdraw an acceptance, so the finding is open again.
    pub fn withdraw(&mut self, key: &str) {
        self.accepted.retain(|a| a.key != key);
    }

    /// All findings, errors first. Duplicates are the same parsed address on the same
    /// network (or when either row has no network); the same address on two declared
    /// networks (two VLANs) is not a duplicate.
    pub fn check(&self, gear: &Gear) -> Vec<Finding> {
        let rows = self.list(gear);
        let mut out = Vec::new();
        let mut by_ip: BTreeMap<u32, Vec<&Row>> = BTreeMap::new();
        for r in &rows {
            match parse_ip(&r.ip) {
                None => out.push(Finding {
                    key: format!("invalid:{}", ref_key(&r.at)),
                    severity: Severity::Error,
                    message: format!(
                        "\u{ab}\u{a0}{}\u{a0}\u{bb} n\u{2019}est pas une adresse IPv4 valide ({}).",
                        r.ip, r.name
                    ),
                    rows: vec![r.at.clone()],
                    accepted: None,
                }),
                Some(a) => {
                    by_ip.entry(u32::from(a)).or_default().push(r);
                    if let Some(n) = self.network(&r.network)
                        && contains(&n.cidr, a) == Some(false)
                    {
                        out.push(Finding {
                            key: format!("range:{}", ref_key(&r.at)),
                            severity: Severity::Warning,
                            message: format!(
                                "{} ({}) est hors du r\u{e9}seau {} ({}).",
                                r.ip, r.name, n.name, n.cidr
                            ),
                            rows: vec![r.at.clone()],
                            accepted: None,
                        });
                    }
                }
            }
            if let RowRef::Entry(_) = r.at
                && !r.device.is_empty()
                && gear.item(&r.device).is_none()
            {
                out.push(Finding {
                    key: format!("device:{}", ref_key(&r.at)),
                    severity: Severity::Warning,
                    message: format!(
                        "L\u{2019}appareil \u{ab}\u{a0}{}\u{a0}\u{bb} de l\u{2019}adresse {} n\u{2019}est plus dans l\u{2019}\u{e9}quipement.",
                        r.device, r.ip
                    ),
                    rows: vec![r.at.clone()],
                    accepted: None,
                });
            }
        }
        for (n, group) in &by_ip {
            // Split into clusters that really collide.
            let mut hit: Vec<&Row> = Vec::new();
            for (i, a) in group.iter().enumerate() {
                let clash = group.iter().enumerate().any(|(j, b)| {
                    i != j
                        && (a.network == b.network || a.network.is_empty() || b.network.is_empty())
                });
                if clash {
                    hit.push(a);
                }
            }
            if hit.len() > 1 {
                let ip = Ipv4Addr::from(*n);
                out.push(Finding {
                    key: format!("dup:{ip}"),
                    severity: Severity::Error,
                    message: format!(
                        "Adresse {ip} en double : {}.",
                        hit.iter()
                            .map(|r| r.name.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    rows: hit.iter().map(|r| r.at.clone()).collect(),
                    accepted: None,
                });
            }
        }
        if self.has_topology() || !self.links.is_empty() || !self.uplinks.is_empty() {
            out.extend(self.check_topology(gear));
        }
        for f in &mut out {
            f.accepted = self
                .accepted
                .iter()
                .find(|a| a.key == f.key)
                .map(|a| a.justification.clone());
        }
        out.sort_by(|a, b| (a.severity, &a.key).cmp(&(b.severity, &b.key)));
        out
    }
}

pub(crate) fn ref_key(r: &RowRef) -> String {
    match r {
        RowRef::Item(i) => format!("item:{i}"),
        RowRef::Entry(e) => format!("entry:{e}"),
        RowRef::Port(i, p) => format!("port:{i}:{p}"),
    }
}

/// Sort key: numeric by address, text that is not an address last, as typed.
pub fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by(|a, b| {
        let ka = parse_ip(&a.ip).map(u32::from);
        let kb = parse_ip(&b.ip).map(u32::from);
        match (ka, kb) {
            (Some(x), Some(y)) => x.cmp(&y).then_with(|| a.name.cmp(&b.name)),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => a.ip.cmp(&b.ip),
        }
    });
    rows
}

fn csv_cell(s: &str) -> String {
    // Cells starting with a formula character are prefixed so a spreadsheet shows text.
    let s = if s.starts_with(['=', '+', '-', '@']) {
        format!("'{s}")
    } else {
        s.to_string()
    };
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

pub fn ip_list_csv(plan: &IpPlan, rows: &[Row]) -> String {
    let mut out = String::from("Adresse,Appareil,Interface,R\u{e9}seau,VLAN,Note\n");
    for r in rows {
        let (net, vlan) = plan
            .network(&r.network)
            .map(|n| {
                (
                    n.name.as_str(),
                    n.vlan.map(|v| v.to_string()).unwrap_or_default(),
                )
            })
            .unwrap_or(("", String::new()));
        let line = [
            r.ip.as_str(),
            r.name.as_str(),
            r.label.as_str(),
            net,
            vlan.as_str(),
            r.note.as_str(),
        ]
        .map(csv_cell)
        .join(",");
        out.push_str(&line);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests;
