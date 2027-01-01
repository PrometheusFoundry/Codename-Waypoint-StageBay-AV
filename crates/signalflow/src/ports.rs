//! Port-level audit of a gear model's patches (ADR-0021 step 2).
//!
//! `Gear::check_patch` refuses bad patches when they are made. This audit re-checks
//! what is stored, so a patch that came from an import or an older file is judged by
//! the same rules. Pure: no I/O, no lengths, no limits. Findings are reports; nothing
//! is changed or removed. Text that is not recognised is never guessed into a family.

use cablepath_gear::{ConnectorKind, Dir, End, Gear, Port, SignalKind};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PortFinding {
    /// A patch end names an item or port that does not exist.
    UnknownEnd { patch: usize, end: End },
    /// The source port is an input, or the destination port is an output.
    WrongDirection { patch: usize },
    /// Both signal families are recognised and differ.
    SignalMismatch {
        patch: usize,
        from: SignalKind,
        to: SignalKind,
    },
    /// A signal could not be compared: missing or unrecognised text that is not equal on both ends.
    SignalUnchecked { patch: usize },
    /// Both connector families are recognised, differ, and the patch lists no adapter.
    AdapterNeeded {
        patch: usize,
        from: ConnectorKind,
        to: ConnectorKind,
    },
    /// An input (or bidirectional port) is the destination of, or otherwise used by, more than one patch.
    PortReused { end: End, patches: Vec<usize> },
}

fn port<'a>(g: &'a Gear, e: &End) -> Option<&'a Port> {
    g.item(&e.item)?.port(&e.port).map(|(_, p)| p)
}

pub fn audit(g: &Gear) -> Vec<PortFinding> {
    let mut out = Vec::new();
    // Uses that must be exclusive: every destination, and any bidirectional port at either end.
    let mut uses: BTreeMap<End, Vec<usize>> = BTreeMap::new();
    for (i, p) in g.patches.iter().enumerate() {
        let (a, b) = (port(g, &p.from), port(g, &p.to));
        for (e, found) in [(&p.from, a.is_some()), (&p.to, b.is_some())] {
            if !found {
                out.push(PortFinding::UnknownEnd {
                    patch: i,
                    end: e.clone(),
                });
            }
        }
        let (Some(a), Some(b)) = (a, b) else { continue };
        if a.dir == Dir::In || b.dir == Dir::Out {
            out.push(PortFinding::WrongDirection { patch: i });
        }
        match (a.signal_kind(), b.signal_kind()) {
            (Some(x), Some(y)) if x != SignalKind::Other && y != SignalKind::Other => {
                if x != y {
                    out.push(PortFinding::SignalMismatch {
                        patch: i,
                        from: x,
                        to: y,
                    });
                }
            }
            _ => {
                if !a.signal.trim().eq_ignore_ascii_case(b.signal.trim())
                    || a.signal.trim().is_empty()
                {
                    out.push(PortFinding::SignalUnchecked { patch: i });
                }
            }
        }
        if let (Some(x), Some(y)) = (a.connector_kind(), b.connector_kind())
            && x != ConnectorKind::Other
            && y != ConnectorKind::Other
            && x != y
            && p.adapter.trim().is_empty()
        {
            out.push(PortFinding::AdapterNeeded {
                patch: i,
                from: x,
                to: y,
            });
        }
        uses.entry(p.to.clone()).or_default().push(i);
        if a.dir == Dir::Io {
            uses.entry(p.from.clone()).or_default().push(i);
        }
    }
    for (end, patches) in uses {
        if patches.len() > 1 {
            out.push(PortFinding::PortReused { end, patches });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use cablepath_gear::{Item, Module, Patch};

    fn item(id: &str, ports: &[(&str, &str, &str, Dir)]) -> Item {
        Item {
            id: id.into(),
            name: id.into(),
            modules: vec![Module {
                id: "m".into(),
                name: "m".into(),
                ports: ports
                    .iter()
                    .map(|(pid, sig, con, dir)| Port {
                        id: (*pid).into(),
                        label: (*pid).into(),
                        signal: (*sig).into(),
                        dir: *dir,
                        connector: (*con).into(),
                    })
                    .collect(),
            }],
            ..Default::default()
        }
    }
    fn end(i: &str, p: &str) -> End {
        End {
            item: i.into(),
            port: p.into(),
        }
    }
    fn patch(a: (&str, &str), b: (&str, &str)) -> Patch {
        Patch {
            from: end(a.0, a.1),
            to: end(b.0, b.1),
            cable: String::new(),
            adapter: String::new(),
        }
    }
    fn gear(patches: Vec<Patch>) -> Gear {
        Gear {
            items: vec![
                item(
                    "cam",
                    &[
                        ("o", "SDI", "BNC", Dir::Out),
                        ("o2", "HDMI", "HDMI", Dir::Out),
                    ],
                ),
                item(
                    "mon",
                    &[
                        ("i", "sdi", "BNC", Dir::In),
                        ("h", "HDMI", "BNC", Dir::In),
                        ("x", "Mystery", "", Dir::In),
                    ],
                ),
            ],
            patches,
            ..Default::default()
        }
    }

    #[test]
    fn clean_patch_has_no_findings() {
        assert!(audit(&gear(vec![patch(("cam", "o"), ("mon", "i"))])).is_empty());
    }

    #[test]
    fn unknown_end_and_wrong_direction() {
        let f = audit(&gear(vec![
            patch(("cam", "zz"), ("mon", "i")),
            patch(("mon", "i"), ("cam", "o")),
        ]));
        assert!(f.contains(&PortFinding::UnknownEnd {
            patch: 0,
            end: end("cam", "zz")
        }));
        assert!(f.contains(&PortFinding::WrongDirection { patch: 1 }));
    }

    #[test]
    fn signal_mismatch_only_when_both_families_recognised() {
        let f = audit(&gear(vec![patch(("cam", "o"), ("mon", "h"))]));
        assert!(f.contains(&PortFinding::SignalMismatch {
            patch: 0,
            from: SignalKind::Sdi,
            to: SignalKind::Hdmi
        }));
        let g = audit(&gear(vec![patch(("cam", "o"), ("mon", "x"))]));
        assert_eq!(g, vec![PortFinding::SignalUnchecked { patch: 0 }]);
    }

    #[test]
    fn connector_difference_needs_an_adapter_unless_listed() {
        let mut p = patch(("cam", "o2"), ("mon", "h"));
        let f = audit(&gear(vec![p.clone()]));
        assert!(f.contains(&PortFinding::AdapterNeeded {
            patch: 0,
            from: ConnectorKind::Hdmi,
            to: ConnectorKind::Bnc
        }));
        p.adapter = "HDMI to BNC".into();
        assert!(audit(&gear(vec![p])).is_empty());
    }

    #[test]
    fn input_used_twice_is_reported_but_output_fanout_is_not() {
        let fan = audit(&gear(vec![
            patch(("cam", "o"), ("mon", "i")),
            patch(("cam", "o"), ("mon", "x")),
        ]));
        assert!(
            !fan.iter()
                .any(|f| matches!(f, PortFinding::PortReused { .. }))
        );
        let twice = audit(&gear(vec![
            patch(("cam", "o"), ("mon", "i")),
            patch(("cam", "o2"), ("mon", "i")),
        ]));
        assert!(twice.contains(&PortFinding::PortReused {
            end: end("mon", "i"),
            patches: vec![0, 1]
        }));
    }
}
