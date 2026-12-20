//! Signal-flow checks at their edges (SYNTHETIC). Limits are data supplied
//! by the caller; nothing here knows a real limit.

use cablepath_signalflow::*;
use std::collections::BTreeMap;

fn dev(id: &str) -> Device {
    Device {
        id: id.into(),
        name: id.into(),
    }
}

fn link(c: &str, a: &str, b: &str, s: &str) -> Link {
    Link {
        cable_id: c.into(),
        from: a.into(),
        to: b.into(),
        signal: s.into(),
    }
}

fn map(v: &[(&str, i64)]) -> BTreeMap<String, i64> {
    v.iter().map(|(k, n)| (k.to_string(), *n)).collect()
}

#[test]
fn nothing_to_check_gives_nothing() {
    assert!(check(&[], &[], &BTreeMap::new(), &BTreeMap::new()).is_empty());
    assert!(check(&[dev("a")], &[], &map(&[("C", 1)]), &map(&[("X", 1)])).is_empty());
}

#[test]
fn both_unknown_ends_are_reported_in_from_then_to_order() {
    let f = check(
        &[],
        &[link("C1", "ghost-a", "ghost-b", "X")],
        &map(&[("C1", 1)]),
        &map(&[("X", 10)]),
    );
    assert_eq!(
        f,
        [
            Finding::UnknownDevice {
                cable_id: "C1".into(),
                device: "ghost-a".into()
            },
            Finding::UnknownDevice {
                cable_id: "C1".into(),
                device: "ghost-b".into()
            },
        ]
    );
}

#[test]
fn a_link_from_a_device_to_itself_is_not_an_error_by_itself() {
    let f = check(
        &[dev("a")],
        &[link("C1", "a", "a", "X")],
        &map(&[("C1", 5)]),
        &map(&[("X", 10)]),
    );
    assert!(f.is_empty());
}

#[test]
fn a_missing_limit_hides_neither_the_unknown_device_nor_hints_a_length_check() {
    // No limit: the cable is NOT checked (no invented limit), but an unknown
    // device on the same link is still reported, once, before NoLimit.
    let f = check(
        &[dev("a")],
        &[link("C1", "a", "ghost", "Y")],
        &map(&[("C1", i64::MAX)]),
        &map(&[("X", 1)]),
    );
    assert_eq!(
        f,
        [
            Finding::UnknownDevice {
                cable_id: "C1".into(),
                device: "ghost".into()
            },
            Finding::NoLimit {
                cable_id: "C1".into(),
                signal: "Y".into()
            },
        ]
    );
}

#[test]
fn signal_names_and_ids_are_compared_exactly() {
    let devices = [dev("Cam")];
    let f = check(
        &devices,
        &[link("C1", "cam", "Cam", "hdmi")],
        &map(&[("C1", 1)]),
        &map(&[("HDMI", 10)]),
    );
    assert!(f.contains(&Finding::UnknownDevice {
        cable_id: "C1".into(),
        device: "cam".into()
    }));
    assert!(f.contains(&Finding::NoLimit {
        cable_id: "C1".into(),
        signal: "hdmi".into()
    }));
}

#[test]
fn limits_are_inclusive_and_one_micrometre_over_is_flagged() {
    let devices = [dev("a"), dev("b")];
    let links = [link("C1", "a", "b", "X"), link("C2", "a", "b", "X")];
    let f = check(
        &devices,
        &links,
        &map(&[("C1", 100), ("C2", 101)]),
        &map(&[("X", 100)]),
    );
    assert_eq!(
        f,
        [Finding::OverLimit {
            cable_id: "C2".into(),
            length_um: 101,
            max_um: 100
        }]
    );
}

#[test]
fn findings_follow_link_order_and_each_link_is_checked_independently() {
    let devices = [dev("a"), dev("b")];
    let links = [
        link("C2", "a", "b", "X"),
        link("C1", "a", "b", "X"),
        link("C2", "a", "b", "X"), // same cable on two links: reported twice
    ];
    let f = check(&devices, &links, &BTreeMap::new(), &map(&[("X", 5)]));
    let ids: Vec<&str> = f
        .iter()
        .map(|x| match x {
            Finding::Unmeasured { cable_id } => cable_id.as_str(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(ids, ["C2", "C1", "C2"]);
}

#[test]
fn metres_text_edges() {
    // French and English decimals, padding, surrounding spaces.
    assert_eq!(parse_metres_um("0,5"), Some(500_000));
    assert_eq!(parse_metres_um("1.50"), Some(1_500_000));
    assert_eq!(parse_metres_um("007"), Some(7_000_000));
    assert_eq!(parse_metres_um("15."), Some(15_000_000));
    assert_eq!(parse_metres_um("0.1"), Some(100_000));
    // Seven decimals would need sub-µm precision: refused, not rounded.
    assert_eq!(parse_metres_um("0.0000001"), None);
    // Anything not plain ASCII digits is refused.
    for bad in [
        "+1", "1 000", "1,000.5", "１５", "٣", "1m", "15 m", "--1", "0.0", "0,000000", "NaN",
    ] {
        assert_eq!(parse_metres_um(bad), None, "{bad:?}");
    }
    // Overflow is refused instead of wrapping.
    assert_eq!(parse_metres_um("9223372036855"), None);
    assert_eq!(parse_metres_um("99999999999999999999999"), None);
    assert_eq!(
        parse_metres_um("9223372036854"),
        Some(9_223_372_036_854_000_000)
    );
}
