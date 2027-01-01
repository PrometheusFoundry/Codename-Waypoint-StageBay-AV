//! Network topology (slice 1 of the network plan): switches, the port each endpoint is
//! plugged into, and switch-to-switch uplinks, with speed, VLAN, PoE, addressing mode
//! and MAC as typed by the user. Nothing here is measured or guessed: a missing number
//! stays `None` and is never read as zero, and a missing item is reported, not repaired.
//!
//! The model lives inside [`crate::IpPlan`] (same stored document, every field has a
//! serde default, so older projects load unchanged). Findings use the same keys,
//! severities and written-reason acceptance as the IP findings.
//! Messages are French, like the other core crates.

use crate::{Finding, IpPlan, RowRef, Severity};
use cablepath_gear::Gear;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A managed switch (or router). `device` links it to an equipment item when there is one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Switch {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub device: String,
    /// Number of ports, when known. A port above it is reported.
    #[serde(default)]
    pub port_count: Option<u16>,
    /// Fastest speed a port supports, in Mbit/s, when known.
    #[serde(default)]
    pub max_speed_mbps: Option<u32>,
    /// PoE budget of the whole switch in watts, when known.
    #[serde(default)]
    pub poe_budget_w: Option<u32>,
    /// VLAN ids configured on the switch.
    #[serde(default)]
    pub vlans: Vec<u16>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Addressing {
    #[default]
    Unknown,
    Static,
    Dhcp,
}

/// An endpoint plugged into a switch port.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortLink {
    pub id: String,
    /// Equipment item id; empty for a device that is not in the equipment list.
    #[serde(default)]
    pub device: String,
    /// Device name or interface label when `device` is empty, or to tell NICs apart.
    #[serde(default)]
    pub label: String,
    pub switch: String,
    /// Port name as on the switch ("1", "Gi1/0/12").
    pub port: String,
    /// Access VLAN of the port.
    #[serde(default)]
    pub vlan: Option<u16>,
    /// Negotiated or cabled speed in Mbit/s.
    #[serde(default)]
    pub speed_mbps: Option<u32>,
    /// PoE draw in watts, when the endpoint is powered by the port.
    #[serde(default)]
    pub poe_w: Option<u32>,
    #[serde(default)]
    pub addressing: Addressing,
    /// MAC address as typed (compared without case or separators).
    #[serde(default)]
    pub mac: String,
    #[serde(default)]
    pub note: String,
}

/// A cable between two switches. `vlans` lists what the trunk carries; empty = access
/// (carries no tagged VLAN).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Uplink {
    pub id: String,
    pub a_switch: String,
    pub a_port: String,
    pub b_switch: String,
    pub b_port: String,
    #[serde(default)]
    pub speed_mbps: Option<u32>,
    #[serde(default)]
    pub vlans: Vec<u16>,
}

fn mac_key(mac: &str) -> Option<String> {
    let k: String = mac
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    (k.len() == 12).then_some(k)
}

fn finding(key: String, severity: Severity, message: String, device: &str) -> Finding {
    Finding {
        key,
        severity,
        message,
        rows: if device.is_empty() {
            Vec::new()
        } else {
            vec![RowRef::Item(device.into())]
        },
        accepted: None,
    }
}

impl IpPlan {
    pub fn switch(&self, id: &str) -> Option<&Switch> {
        self.switches.iter().find(|s| s.id == id)
    }

    /// True when the user started a topology; the "no port" reminder is silent until then.
    pub fn has_topology(&self) -> bool {
        !self.switches.is_empty()
    }

    pub fn add_switch(&mut self, s: Switch) -> Result<(), String> {
        if s.id.trim().is_empty() || s.name.trim().is_empty() {
            return Err(
                "Un commutateur a besoin d\u{2019}un identifiant et d\u{2019}un nom.".into(),
            );
        }
        if self.switch(&s.id).is_some() {
            return Err("Ce commutateur existe d\u{e9}j\u{e0}.".into());
        }
        self.switches.push(s);
        Ok(())
    }

    /// Remove a switch and everything plugged into it.
    pub fn remove_switch(&mut self, id: &str) {
        self.switches.retain(|s| s.id != id);
        self.links.retain(|l| l.switch != id);
        self.uplinks
            .retain(|u| u.a_switch != id && u.b_switch != id);
    }

    pub fn add_link(&mut self, l: PortLink) -> Result<(), String> {
        if l.id.trim().is_empty() || l.port.trim().is_empty() {
            return Err("Un lien a besoin d\u{2019}un identifiant et d\u{2019}un port.".into());
        }
        if self.switch(&l.switch).is_none() {
            return Err("Commutateur introuvable.".into());
        }
        if self.links.iter().any(|x| x.id == l.id) {
            return Err("Ce lien existe d\u{e9}j\u{e0}.".into());
        }
        self.links.push(l);
        Ok(())
    }

    pub fn remove_link(&mut self, id: &str) {
        self.links.retain(|l| l.id != id);
    }

    pub fn add_uplink(&mut self, u: Uplink) -> Result<(), String> {
        if u.id.trim().is_empty() {
            return Err("Une liaison a besoin d\u{2019}un identifiant.".into());
        }
        if self.switch(&u.a_switch).is_none() || self.switch(&u.b_switch).is_none() {
            return Err("Commutateur introuvable.".into());
        }
        if u.a_switch == u.b_switch {
            return Err("Une liaison relie deux commutateurs diff\u{e9}rents.".into());
        }
        if self.uplinks.iter().any(|x| x.id == u.id) {
            return Err("Cette liaison existe d\u{e9}j\u{e0}.".into());
        }
        self.uplinks.push(u);
        Ok(())
    }

    pub fn remove_uplink(&mut self, id: &str) {
        self.uplinks.retain(|u| u.id != id);
    }

    /// Topology findings (no acceptance applied; [`IpPlan::check`] does that).
    pub(crate) fn check_topology(&self, gear: &Gear) -> Vec<Finding> {
        let mut out = Vec::new();
        if !self.has_topology() && self.links.is_empty() && self.uplinks.is_empty() {
            return out;
        }
        let rows = self.list(gear);
        let name_of = |device: &str, label: &str| -> String {
            gear.item(device)
                .map(|i| i.name.clone())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| {
                    if label.is_empty() {
                        device.to_string()
                    } else {
                        label.to_string()
                    }
                })
        };

        // Port used twice (by two endpoints, or an endpoint on an uplink port).
        let mut used: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
        for l in &self.links {
            used.entry((l.switch.clone(), l.port.trim().to_lowercase()))
                .or_default()
                .push(name_of(&l.device, &l.label));
        }
        for u in &self.uplinks {
            for (sw, p) in [(&u.a_switch, &u.a_port), (&u.b_switch, &u.b_port)] {
                if !p.trim().is_empty() {
                    used.entry((sw.clone(), p.trim().to_lowercase()))
                        .or_default()
                        .push(format!("liaison {}", u.id));
                }
            }
        }
        for ((sw, port), who) in &used {
            if who.len() > 1 {
                let swn = self.switch(sw).map_or(sw.as_str(), |s| s.name.as_str());
                out.push(finding(
                    format!("net-port:{sw}:{port}"),
                    Severity::Error,
                    format!(
                        "Le port {port} de {swn} est utilis\u{e9} plusieurs fois : {}.",
                        who.join(", ")
                    ),
                    "",
                ));
            }
        }

        for l in &self.links {
            let who = name_of(&l.device, &l.label);
            let Some(sw) = self.switch(&l.switch) else {
                out.push(finding(
                    format!("net-switch:{}", l.id),
                    Severity::Error,
                    format!("{who} est branch\u{e9} sur un commutateur qui n\u{2019}existe plus."),
                    &l.device,
                ));
                continue;
            };
            if let (Some(n), Ok(p)) = (sw.port_count, l.port.trim().parse::<u16>())
                && p > n
            {
                out.push(finding(
                    format!("net-portno:{}", l.id),
                    Severity::Warning,
                    format!(
                        "{who} : le port {p} d\u{e9}passe les {n} ports de {}.",
                        sw.name
                    ),
                    &l.device,
                ));
            }
            if let (Some(s), Some(m)) = (l.speed_mbps, sw.max_speed_mbps)
                && s > m
            {
                out.push(finding(
                    format!("net-speed:{}", l.id),
                    Severity::Error,
                    format!(
                        "{who} : {s} Mbit/s sur un port de {} limit\u{e9} \u{e0} {m} Mbit/s.",
                        sw.name
                    ),
                    &l.device,
                ));
            }
            if let Some(v) = l.vlan
                && !sw.vlans.contains(&v)
            {
                out.push(finding(
                    format!("net-vlan:{}", l.id),
                    Severity::Warning,
                    format!(
                        "{who} : le VLAN {v} n\u{2019}est pas d\u{e9}clar\u{e9} sur {}.",
                        sw.name
                    ),
                    &l.device,
                ));
            }
            // VLAN of the port against the VLAN of the network the device's address is in.
            if let Some(v) = l.vlan {
                for r in rows
                    .iter()
                    .filter(|r| !l.device.is_empty() && r.device == l.device)
                {
                    if let Some(nv) = self.network(&r.network).and_then(|n| n.vlan)
                        && nv != v
                    {
                        out.push(finding(
                            format!("net-vlanmix:{}:{}", l.id, crate::ref_key(&r.at)),
                            Severity::Warning,
                            format!(
                                "{who} : le port est en VLAN {v}, mais l\u{2019}adresse {} est sur un r\u{e9}seau en VLAN {nv}.",
                                r.ip
                            ),
                            &l.device,
                        ));
                    }
                }
            }
        }

        // PoE budget per switch: only known draws are summed; the unknown are not invented.
        for sw in &self.switches {
            if let Some(budget) = sw.poe_budget_w {
                let total: u32 = self
                    .links
                    .iter()
                    .filter(|l| l.switch == sw.id)
                    .filter_map(|l| l.poe_w)
                    .fold(0u32, |a, w| a.saturating_add(w));
                if total > budget {
                    out.push(finding(
                        format!("net-poe:{}", sw.id),
                        Severity::Error,
                        format!(
                            "PoE de {} : {total} W demand\u{e9}s pour un budget de {budget} W.",
                            sw.name
                        ),
                        &sw.device,
                    ));
                }
            }
        }

        // Duplicate MAC.
        let mut macs: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for l in &self.links {
            if let Some(k) = mac_key(&l.mac) {
                macs.entry(k)
                    .or_default()
                    .push(name_of(&l.device, &l.label));
            }
        }
        for (k, who) in &macs {
            if who.len() > 1 {
                out.push(finding(
                    format!("net-mac:{k}"),
                    Severity::Error,
                    format!("Adresse MAC {k} en double : {}.", who.join(", ")),
                    "",
                ));
            }
        }

        // Uplinks: speed against both switches.
        for u in &self.uplinks {
            for sw in [self.switch(&u.a_switch), self.switch(&u.b_switch)]
                .into_iter()
                .flatten()
            {
                if let (Some(s), Some(m)) = (u.speed_mbps, sw.max_speed_mbps)
                    && s > m
                {
                    out.push(finding(
                        format!("net-uplink-speed:{}:{}", u.id, sw.id),
                        Severity::Error,
                        format!(
                            "Liaison {} : {s} Mbit/s, mais {} est limit\u{e9} \u{e0} {m} Mbit/s.",
                            u.id, sw.name
                        ),
                        &sw.device,
                    ));
                }
            }
        }

        // A VLAN used on two switches must be carried on a trunk path between them.
        let mut vlan_switches: BTreeMap<u16, BTreeSet<&str>> = BTreeMap::new();
        for l in &self.links {
            if let Some(v) = l.vlan {
                vlan_switches
                    .entry(v)
                    .or_default()
                    .insert(l.switch.as_str());
            }
        }
        for (v, set) in &vlan_switches {
            let list: Vec<&str> = set.iter().copied().collect();
            let mut reach: BTreeSet<&str> = BTreeSet::new();
            let mut todo = vec![list[0]];
            while let Some(s) = todo.pop() {
                if !reach.insert(s) {
                    continue;
                }
                for u in self.uplinks.iter().filter(|u| u.vlans.contains(v)) {
                    if u.a_switch == s {
                        todo.push(u.b_switch.as_str());
                    } else if u.b_switch == s {
                        todo.push(u.a_switch.as_str());
                    }
                }
            }
            for s in &list[1..] {
                if !reach.contains(s) {
                    let n = |id: &str| self.switch(id).map_or(id.to_string(), |x| x.name.clone());
                    out.push(finding(
                        format!("net-trunk:{v}:{s}"),
                        Severity::Warning,
                        format!("Le VLAN {v} est utilis\u{e9} sur {} et {}, mais aucune liaison ne le transporte entre les deux.", n(list[0]), n(s)),
                        "",
                    ));
                }
            }
        }

        // Equipment with an address but no switch port (only once a topology exists).
        let plugged: BTreeSet<&str> = self
            .links
            .iter()
            .filter(|l| !l.device.is_empty())
            .map(|l| l.device.as_str())
            .collect();
        let switch_devices: BTreeSet<&str> = self
            .switches
            .iter()
            .filter(|s| !s.device.is_empty())
            .map(|s| s.device.as_str())
            .collect();
        let mut seen = BTreeSet::new();
        for r in &rows {
            if !r.device.is_empty()
                && !plugged.contains(r.device.as_str())
                && !switch_devices.contains(r.device.as_str())
                && seen.insert(r.device.clone())
            {
                out.push(finding(
                    format!("net-noport:{}", r.device),
                    Severity::Warning,
                    format!(
                        "{} a une adresse ({}) mais aucun port de commutateur.",
                        r.name, r.ip
                    ),
                    &r.device,
                ));
            }
        }
        out
    }
}
