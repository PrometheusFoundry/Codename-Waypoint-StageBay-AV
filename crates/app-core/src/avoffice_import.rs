//! Staged import of an AV OFFICE project into the Gear model (ADR-0014, slice I).
//!
//! `preview` is pure and never changes anything; `apply` adds exactly what the preview
//! listed. Repeatable: items are keyed `avo-<node id>`, so a second import of the same file
//! adds nothing and reports the items as already present.
//!
//! AV OFFICE files carry no signal type or direction for a port (they live in the app's
//! built-in library). Direction is therefore taken only from how a cable is drawn
//! (source end = output, target end = input, the app's own out-to-in rule), signal and
//! connector stay empty, and the report says how many ports have no signal. Ports that no
//! cable or address touches are not invented.

use cablepath_avoffice::{Project, Warning};
use cablepath_gear::{Dir, End, Gear, Item, Module, Patch, Port};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    pub new_items: Vec<Item>,
    /// Ids already in the project, left untouched.
    pub already_present: Vec<String>,
    pub patches: Vec<Patch>,
    /// Cables that could not be staged, with the reason.
    pub rejected: Vec<(String, String)>,
    /// Ports staged with no signal type (library data not in the file).
    pub ports_without_signal: usize,
    pub reader_warnings: Vec<Warning>,
}

pub fn item_id(node_id: &str) -> String {
    format!("avo-{node_id}")
}

pub fn preview(p: &Project, existing: &Gear) -> Preview {
    // Port directions from cables, per node.
    let mut dir: BTreeMap<(&str, &str), Dir> = BTreeMap::new();
    for e in &p.edges {
        for (n, port, d) in [
            (&e.source, &e.source_port, Dir::Out),
            (&e.target, &e.target_port, Dir::In),
        ] {
            dir.entry((n.as_str(), port.as_str()))
                .and_modify(|x| {
                    if *x != d {
                        *x = Dir::Io;
                    }
                })
                .or_insert(d);
        }
    }
    let mut out = Preview {
        new_items: Vec::new(),
        already_present: Vec::new(),
        patches: Vec::new(),
        rejected: Vec::new(),
        ports_without_signal: 0,
        reader_warnings: p.warnings.clone(),
    };
    let mut staged = Gear {
        items: existing.items.clone(),
        patches: existing.patches.clone(),
    };
    for n in &p.nodes {
        let id = item_id(&n.id);
        if existing.item(&id).is_some() {
            out.already_present.push(id);
            continue;
        }
        let mut ports: Vec<Port> = Vec::new();
        let mut names: Vec<String> = n.ports.iter().map(|x| x.port.clone()).collect();
        for (&(node, port), _) in dir.range((n.id.as_str(), "")..) {
            if node != n.id {
                break;
            }
            if !names.iter().any(|x| x == port) {
                names.push(port.to_string());
            }
        }
        names.sort();
        for port in names {
            let d = dir.get(&(n.id.as_str(), port.as_str())).copied();
            let data = n.ports.iter().find(|x| x.port == port);
            // Keep only ports that something touches: a cable, an address, a name or a resolution.
            if d.is_none()
                && data.is_none_or(|x| x.ip.is_none() && x.name.is_none() && x.resolution.is_none())
            {
                continue;
            }
            out.ports_without_signal += 1;
            ports.push(Port {
                id: port.clone(),
                label: data
                    .and_then(|x| x.name.clone())
                    .unwrap_or_else(|| port.clone()),
                signal: String::new(),
                dir: d.unwrap_or(Dir::Io),
                connector: String::new(),
            });
        }
        let ip = n
            .ports
            .iter()
            .find_map(|x| x.ip.clone())
            .unwrap_or_default();
        let mut notes = format!("AV OFFICE library id: {}", n.library_id);
        for x in &n.ports {
            if let Some(a) = &x.ip {
                notes.push_str(&format!("; {} {}", x.port, a));
            }
        }
        let item = Item {
            id: id.clone(),
            name: if n.label.is_empty() {
                n.library_id.clone()
            } else {
                n.label.clone()
            },
            group: n.section.clone(),
            ip,
            notes,
            modules: if ports.is_empty() {
                Vec::new()
            } else {
                vec![Module {
                    id: "M1".into(),
                    name: "AV OFFICE".into(),
                    ports,
                }]
            },
            ..Item::default()
        };
        staged.items.push(item.clone());
        out.new_items.push(item);
    }
    for e in &p.edges {
        let from = End {
            item: item_id(&e.source),
            port: e.source_port.clone(),
        };
        let to = End {
            item: item_id(&e.target),
            port: e.target_port.clone(),
        };
        match staged.add_patch(from.clone(), to.clone(), "") {
            Ok(()) => out.patches.push(Patch {
                from,
                to,
                cable: String::new(),
                adapter: String::new(),
            }),
            Err(why) => out.rejected.push((e.id.clone(), why)),
        }
    }
    out
}

/// Add what the preview listed. Items already present were never in the preview.
pub fn apply(pv: &Preview, gear: &mut Gear) {
    for it in &pv.new_items {
        if gear.item(&it.id).is_none() {
            gear.items.push(it.clone());
        }
    }
    for p in &pv.patches {
        if gear
            .patches
            .iter()
            .all(|q| q.from != p.from || q.to != p.to)
        {
            gear.patches.push(p.clone());
        }
    }
}

// ---------------------------------------------------------------------------
// Racks, networks and LED screens (slice I, part 2)
// ---------------------------------------------------------------------------

use cablepath_ipplan::{IpPlan, Network as IpNetwork};
use cablepath_rack::{Rack as RackDoc, Racks};

/// Id given to a rack imported from AV OFFICE (stable, so a second import adds nothing).
pub fn rack_id(avo_id: &str) -> String {
    format!("avo-rack-{avo_id}")
}

/// Id given to an imported network.
pub fn network_id(avo_id: &str) -> String {
    format!("avo-net-{avo_id}")
}

/// A screen found in the file. It is reported, never written: the tile (pixels, size,
/// weight, power) lives in AV OFFICE's own library, and StageBay does not guess a panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenNote {
    pub name: String,
    pub tile_id: String,
    pub cols: i64,
    pub rows: i64,
    pub removed_tiles: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtraPreview {
    pub new_racks: Vec<RackDoc>,
    pub racks_present: Vec<String>,
    /// Racks left out, with the reason (id, why).
    pub racks_rejected: Vec<(String, String)>,
    /// Device slots of the new racks that were not placed (row meaning and device height
    /// are not in the file), so the user knows what is left to place by hand.
    pub slots_not_placed: usize,
    pub new_networks: Vec<IpNetwork>,
    pub networks_present: Vec<String>,
    /// Network ids whose range was read from a three-number prefix and taken as /24.
    pub networks_assumed_24: Vec<String>,
    pub networks_rejected: Vec<(String, String)>,
    pub screens: Vec<ScreenNote>,
}

/// The range of an AV OFFICE network: a full `a.b.c.d/len` as is, or a prefix `a.b.c`
/// (a trailing dot is tolerated) which is read as that /24. The second flag says the /24
/// was assumed.
fn network_range(prefix: &str) -> Option<(String, bool)> {
    let p = prefix.trim().trim_end_matches('.');
    if p.contains('/') {
        return cablepath_ipplan::parse_cidr(p).map(|_| (p.to_string(), false));
    }
    let parts: Vec<&str> = p.split('.').collect();
    if parts.len() == 3 && parts.iter().all(|x| x.parse::<u8>().is_ok()) {
        return Some((format!("{p}.0/24"), true));
    }
    None
}

pub fn preview_extra(p: &Project, racks: &Racks, plan: &IpPlan) -> ExtraPreview {
    let mut out = ExtraPreview {
        new_racks: Vec::new(),
        racks_present: Vec::new(),
        racks_rejected: Vec::new(),
        slots_not_placed: 0,
        new_networks: Vec::new(),
        networks_present: Vec::new(),
        networks_assumed_24: Vec::new(),
        networks_rejected: Vec::new(),
        screens: Vec::new(),
    };
    let mut staged = racks.clone();
    for r in &p.racks {
        let id = rack_id(&r.id);
        if staged.rack(&id).is_some() {
            out.racks_present.push(id);
            continue;
        }
        let units = u16::try_from(r.units).unwrap_or(0);
        match staged.add_rack(&id, &r.name, units) {
            Ok(()) => {
                let rack = staged.racks.iter_mut().find(|x| x.id == id).unwrap();
                if !r.slots.is_empty() {
                    let list: Vec<String> = r
                        .slots
                        .iter()
                        .map(|s| format!("{} (rang {})", item_id(&s.node_id), s.row))
                        .collect();
                    rack.notes = format!(
                        "Emplacements AV OFFICE non plac\u{e9}s (le fichier donne un rang, pas une hauteur ni une face) : {}",
                        list.join(", ")
                    );
                }
                out.slots_not_placed += r.slots.len();
                out.new_racks.push(rack.clone());
            }
            Err(why) => out.racks_rejected.push((r.id.clone(), why)),
        }
    }
    let mut staged_plan = plan.clone();
    for n in &p.networks {
        let id = network_id(&n.id);
        if staged_plan.network(&id).is_some() {
            out.networks_present.push(id);
            continue;
        }
        let Some((cidr, assumed)) = network_range(&n.prefix) else {
            out.networks_rejected.push((
                n.id.clone(),
                format!(
                    "le pr\u{e9}fixe \u{ab}\u{a0}{}\u{a0}\u{bb} n\u{2019}est pas une plage",
                    n.prefix
                ),
            ));
            continue;
        };
        match staged_plan.add_network(&id, &n.name, &cidr, None) {
            Ok(()) => {
                if assumed {
                    out.networks_assumed_24.push(id.clone());
                }
                out.new_networks
                    .push(staged_plan.network(&id).unwrap().clone());
            }
            Err(why) => out.networks_rejected.push((n.id.clone(), why)),
        }
    }
    out.screens = p
        .screens
        .iter()
        .map(|s| ScreenNote {
            name: s.name.clone(),
            tile_id: s.tile_id.clone(),
            cols: s.cols,
            rows: s.rows,
            removed_tiles: s.removed_tiles,
        })
        .collect();
    out
}

/// Add what the preview listed, except the ids in `skip`.
pub fn apply_extra(pv: &ExtraPreview, skip: &[String], racks: &mut Racks, plan: &mut IpPlan) {
    for r in &pv.new_racks {
        if !skip.contains(&r.id) && racks.rack(&r.id).is_none() {
            racks.racks.push(r.clone());
        }
    }
    for n in &pv.new_networks {
        if !skip.contains(&n.id) && plan.network(&n.id).is_none() {
            plan.networks.push(n.clone());
        }
    }
}
