//! Dependency graph of a production (ADR-0021 step 5).
//!
//! Nodes are devices, patches, cables and racks. An edge means "depends on": a patch
//! depends on both of its devices, a cable on its patch, a rack on the devices placed in
//! it. When a device changes, everything downstream is **marked for review**. This crate
//! only reports: it never edits a patch, a cable or a placement, so a decision a person
//! made is never overwritten. Pure and deterministic.

use cablepath_gear::{Gear, Item};
use cablepath_rack::{Content, Racks};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Node {
    Device(String),
    /// Index into `Gear::patches`.
    Patch(usize),
    Cable(String),
    Rack(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Impact {
    pub node: Node,
    /// The changed device that put this node under review.
    pub because: String,
}

/// Dependents of each node (edges point from a thing to what depends on it).
pub fn dependents(g: &Gear, racks: &Racks) -> BTreeMap<Node, BTreeSet<Node>> {
    let mut m: BTreeMap<Node, BTreeSet<Node>> = BTreeMap::new();
    for (i, p) in g.patches.iter().enumerate() {
        for d in [&p.from.item, &p.to.item] {
            m.entry(Node::Device(d.clone()))
                .or_default()
                .insert(Node::Patch(i));
        }
        if !p.cable.trim().is_empty() {
            m.entry(Node::Patch(i))
                .or_default()
                .insert(Node::Cable(p.cable.trim().into()));
        }
    }
    for r in &racks.racks {
        for pl in &r.placements {
            if let Content::Device(d) = &pl.content {
                m.entry(Node::Device(d.clone()))
                    .or_default()
                    .insert(Node::Rack(r.id.clone()));
            }
        }
    }
    m
}

/// Ids of devices added, removed or changed between two models, sorted. A change is any
/// difference in the stored record; diagram positions are not part of an item.
pub fn changed_devices(before: &Gear, after: &Gear) -> Vec<String> {
    let index = |g: &Gear| -> BTreeMap<String, Item> {
        g.items.iter().map(|i| (i.id.clone(), i.clone())).collect()
    };
    let (a, b) = (index(before), index(after));
    let mut out: BTreeSet<String> = BTreeSet::new();
    for (id, it) in &a {
        if b.get(id) != Some(it) {
            out.insert(id.clone());
        }
    }
    for id in b.keys() {
        if !a.contains_key(id) {
            out.insert(id.clone());
        }
    }
    out.into_iter().collect()
}

/// Everything downstream of the changed devices, each with the device that caused it.
/// The changed devices themselves are not listed. A node reached from several devices is
/// listed once, for the first in sorted order.
pub fn impact(g: &Gear, racks: &Racks, changed: &[String]) -> Vec<Impact> {
    let deps = dependents(g, racks);
    let mut seen: BTreeSet<Node> = BTreeSet::new();
    let mut out = Vec::new();
    let mut sorted: Vec<&String> = changed.iter().collect();
    sorted.sort();
    for c in sorted {
        let mut stack = vec![Node::Device(c.clone())];
        while let Some(n) = stack.pop() {
            for d in deps.get(&n).into_iter().flatten() {
                if seen.insert(d.clone()) {
                    out.push(Impact {
                        node: d.clone(),
                        because: c.clone(),
                    });
                    stack.push(d.clone());
                }
            }
        }
    }
    out.sort_by(|a, b| a.node.cmp(&b.node));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use cablepath_gear::{End, Patch};
    use cablepath_rack::{Face, Placement};

    fn item(id: &str) -> Item {
        Item {
            id: id.into(),
            name: id.into(),
            ..Default::default()
        }
    }
    fn patch(a: &str, b: &str, cable: &str) -> Patch {
        let e = |i: &str| End {
            item: i.into(),
            port: "p".into(),
        };
        Patch {
            from: e(a),
            to: e(b),
            cable: cable.into(),
            adapter: String::new(),
        }
    }
    fn model() -> (Gear, Racks) {
        let g = Gear {
            items: vec![item("cam"), item("sw"), item("mon"), item("lone")],
            patches: vec![
                patch("cam", "sw", "C1"),
                patch("sw", "mon", ""),
                patch("lone", "lone", "C9"),
            ],
            ..Default::default()
        };
        let mut racks = Racks::default();
        racks.add_rack("R1", "R1", 10).unwrap();
        racks.racks[0].placements.push(Placement {
            id: "a".into(),
            content: Content::Device("sw".into()),
            face: Face::Front,
            ru: 1,
            height: 1,
            parts: 1,
            slot: 0,
        });
        (g, racks)
    }

    #[test]
    fn changing_a_switch_marks_its_patches_cable_and_rack() {
        let (g, r) = model();
        let i = impact(&g, &r, &["sw".into()]);
        let nodes: Vec<_> = i.iter().map(|x| x.node.clone()).collect();
        assert_eq!(
            nodes,
            vec![
                Node::Patch(0),
                Node::Patch(1),
                Node::Cable("C1".into()),
                Node::Rack("R1".into())
            ]
        );
        assert!(i.iter().all(|x| x.because == "sw"));
        assert!(
            !nodes.contains(&Node::Patch(2)),
            "unrelated patch untouched"
        );
    }

    #[test]
    fn an_unconnected_device_impacts_nothing() {
        let (g, r) = model();
        assert!(
            impact(&g, &r, &["mon".into()])
                .iter()
                .all(|x| x.node == Node::Patch(1))
        );
        assert!(impact(&g, &r, &["ghost".into()]).is_empty());
    }

    #[test]
    fn changed_devices_finds_added_removed_and_edited() {
        let (a, _) = model();
        let mut b = a.clone();
        b.items[0].notes = "new lens".into();
        b.items.remove(1);
        b.items.push(item("new"));
        assert_eq!(changed_devices(&a, &b), vec!["cam", "new", "sw"]);
        assert!(changed_devices(&a, &a).is_empty());
    }

    #[test]
    fn impact_never_edits_the_model() {
        let (g, r) = model();
        let before = g.clone();
        let _ = impact(&g, &r, &["sw".into()]);
        assert_eq!(g, before);
    }
}
