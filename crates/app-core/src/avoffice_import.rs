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
