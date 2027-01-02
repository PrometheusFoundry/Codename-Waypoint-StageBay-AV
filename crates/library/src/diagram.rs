//! Sub-diagrams (VIDEO, NETWORK, SYNCHRO...) derived from the master wiring.

use crate::{Diagram, Family};
use std::collections::{BTreeMap, BTreeSet};

/// One wire of the master diagram between two device ports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wire {
    pub id: String,
    pub from_device: String,
    pub from_port: String,
    pub to_device: String,
    pub to_port: String,
    pub family: Family,
}

/// Wires between the same two devices of the same family, drawn as one link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkGroup {
    pub from_device: String,
    pub to_device: String,
    pub family: Family,
    pub wires: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubDiagram {
    pub diagram: Diagram,
    /// Devices that carry at least one wire of this diagram, sorted.
    pub devices: Vec<String>,
    pub groups: Vec<LinkGroup>,
}

/// The sub-diagram of `diagram`: only its wires, grouped per device pair.
pub fn sub_diagram(diagram: Diagram, wires: &[Wire]) -> SubDiagram {
    let mut devices = BTreeSet::new();
    let mut groups: BTreeMap<(String, String, Family), Vec<String>> = BTreeMap::new();
    for w in wires
        .iter()
        .filter(|w| diagram == Diagram::Master || w.family.diagram() == diagram)
    {
        devices.insert(w.from_device.clone());
        devices.insert(w.to_device.clone());
        groups
            .entry((w.from_device.clone(), w.to_device.clone(), w.family))
            .or_default()
            .push(w.id.clone());
    }
    SubDiagram {
        diagram,
        devices: devices.into_iter().collect(),
        groups: groups
            .into_iter()
            .map(|((from_device, to_device, family), wires)| LinkGroup {
                from_device,
                to_device,
                family,
                wires,
            })
            .collect(),
    }
}

/// Every non-empty sub-diagram, in the fixed order of [`Diagram::ALL`].
pub fn all_sub_diagrams(wires: &[Wire]) -> Vec<SubDiagram> {
    Diagram::ALL
        .iter()
        .map(|d| sub_diagram(*d, wires))
        .filter(|s| !s.groups.is_empty())
        .collect()
}

/// The sub-diagrams preceded by the MASTER drawing of every wire. MASTER is only added when
/// there are at least two sub-diagrams (with one, it would repeat it).
pub fn with_master(wires: &[Wire]) -> Vec<SubDiagram> {
    let mut subs = all_sub_diagrams(wires);
    if subs.len() >= 2 {
        subs.insert(0, sub_diagram(Diagram::Master, wires));
    }
    subs
}

/// Hand-placed devices of one diagram: device id to top-left corner, per diagram label.
pub type Pins = BTreeMap<String, BTreeMap<String, (i32, i32)>>;

/// `subs` with the devices the user dropped on each diagram added to it, even when they carry
/// no wire yet (a palette drop). When there is no sub-diagram at all, an empty MASTER one is
/// returned so there is always a canvas to drop on.
pub fn with_pinned(subs: Vec<SubDiagram>, pins: &Pins) -> Vec<SubDiagram> {
    with_pinned_wires(subs, pins, &[])
}

/// Like [`with_pinned`], and a diagram that only has hand-placed devices (no wire in it yet,
/// for example MASTER once a single wired diagram exists) is kept, drawn with its own wires,
/// so a device dropped on it never disappears.
pub fn with_pinned_wires(
    mut subs: Vec<SubDiagram>,
    pins: &Pins,
    wires: &[Wire],
) -> Vec<SubDiagram> {
    let order: Vec<Diagram> = std::iter::once(Diagram::Master)
        .chain(Diagram::ALL)
        .collect();
    for d in &order {
        let pinned = pins.get(d.label()).is_some_and(|p| !p.is_empty());
        if pinned && !subs.iter().any(|s| s.diagram == *d) {
            subs.push(sub_diagram(*d, wires));
        }
    }
    subs.sort_by_key(|s| order.iter().position(|d| *d == s.diagram));
    if subs.is_empty() {
        subs.push(SubDiagram {
            diagram: Diagram::Master,
            devices: Vec::new(),
            groups: Vec::new(),
        });
    }
    for s in &mut subs {
        if let Some(p) = pins.get(s.diagram.label()) {
            let mut all: BTreeSet<String> = s.devices.iter().cloned().collect();
            all.extend(p.keys().cloned());
            s.devices = all.into_iter().collect();
        }
    }
    subs
}
