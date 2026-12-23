use super::*;
use crate::builtin::models;
use crate::diagram::*;

fn m(id: &str) -> DeviceModel {
    models().into_iter().find(|x| x.id == id).unwrap()
}
fn port<'a>(r: &'a [ResolvedPort], id: &str) -> &'a PortSpec {
    &r.iter().find(|p| p.id == id).unwrap().spec
}

#[test]
fn builtin_models_are_consistent() {
    let all = models();
    let mut ids = std::collections::BTreeSet::new();
    for d in &all {
        assert!(ids.insert(d.id.clone()), "duplicate model {}", d.id);
        assert!(d.source.contains("generic template"));
        let mut pids = std::collections::BTreeSet::new();
        for p in d
            .ports
            .iter()
            .chain(d.cards.iter().flat_map(|c| c.ports.iter()))
        {
            if d.cards.iter().all(|c| !c.ports.contains(p)) {
                assert!(pids.insert(&p.id), "{} duplicate port {}", d.id, p.id);
            }
        }
    }
}

#[test]
fn card_ports_are_prefixed_by_slot_and_slot_tags_are_checked() {
    let sw = m("gen-switcher-2slot");
    let cfg = Config {
        cards: [
            ("A".into(), "sdi-in4".into()),
            ("B".into(), "hdmi-out4".into()),
        ]
        .into(),
        lens: None,
    };
    let r = resolve(&sw, &cfg).unwrap();
    assert_eq!(port(&r, "A/IN1").family, Family::Sdi);
    assert_eq!(port(&r, "B/OUT4").connector, Connector::Hdmi);
    assert_eq!(r.len(), 3 + 8);
    let bad = Config {
        cards: [("C".into(), "sdi-in4".into())].into(),
        lens: None,
    };
    assert!(resolve(&sw, &bad).is_err());
    let mut sw2 = sw.clone();
    sw2.slots[0].accepts = vec!["audio".into()];
    assert!(resolve(&sw2, &cfg).unwrap_err().contains("ne va pas"));
}

#[test]
fn lens_must_belong_to_the_model() {
    let cam = m("gen-sdi-camera");
    let ok = Config {
        cards: Default::default(),
        lens: Some("zoom".into()),
    };
    assert!(resolve(&cam, &ok).is_ok());
    let bad = Config {
        cards: Default::default(),
        lens: Some("nope".into()),
    };
    assert!(resolve(&cam, &bad).is_err());
}

#[test]
fn out_to_in_same_family_is_direct() {
    let cam = resolve(&m("gen-sdi-camera"), &Config::default()).unwrap();
    let proj = resolve(&m("gen-projector"), &Config::default()).unwrap();
    assert_eq!(
        connect(port(&cam, "SDI-OUT"), port(&proj, "SDI-IN")),
        Connect::Direct
    );
}

#[test]
fn direction_is_enforced() {
    let cam = resolve(&m("gen-sdi-camera"), &Config::default()).unwrap();
    let proj = resolve(&m("gen-projector"), &Config::default()).unwrap();
    assert!(matches!(
        connect(port(&proj, "SDI-IN"), port(&cam, "SDI-OUT")),
        Connect::Refused(_)
    ));
    assert!(matches!(
        connect(port(&cam, "SDI-OUT"), port(&cam, "SDI-OUT")),
        Connect::Refused(_)
    ));
}

#[test]
fn other_family_is_refused_not_adapted() {
    let src = resolve(&m("gen-hdmi-source"), &Config::default()).unwrap();
    let proj = resolve(&m("gen-projector"), &Config::default()).unwrap();
    match connect(port(&src, "HDMI-OUT"), port(&proj, "SDI-IN")) {
        Connect::Refused(r) => assert!(r.contains("convertisseur")),
        other => panic!("{other:?}"),
    }
}

#[test]
fn same_family_other_connector_adds_an_adapter() {
    let src = resolve(&m("gen-hdmi-source"), &Config::default()).unwrap();
    let proj = resolve(&m("gen-projector"), &Config::default()).unwrap();
    match connect(port(&src, "HDMI-OUT"), port(&proj, "DVI-IN")) {
        Connect::NeedsAdapter(a) => {
            assert!(a.name.contains("DVI"));
            assert!(a.note.contains("son"));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn fibre_mode_mismatch_is_refused_and_connector_swap_is_adapted() {
    let mk = |f, c| PortSpec {
        id: "X".into(),
        label: "X".into(),
        dir: Dir::Io,
        family: f,
        connector: c,
        confirmed: true,
        note: String::new(),
    };
    assert!(matches!(
        connect(
            &mk(Family::FibreSingle, Connector::FibreLc),
            &mk(Family::FibreMulti, Connector::FibreLc)
        ),
        Connect::Refused(_)
    ));
    assert!(matches!(
        connect(
            &mk(Family::FibreSingle, Connector::FibreLc),
            &mk(Family::FibreSingle, Connector::FibreSc)
        ),
        Connect::NeedsAdapter(_)
    ));
    // same family, no known adapter (BNC sync to XLR-style mismatch is a different family anyway)
    assert!(matches!(
        connect(
            &mk(Family::Usb, Connector::UsbA),
            &mk(Family::Usb, Connector::Bnc)
        ),
        Connect::Refused(_)
    ));
}

fn wire(id: &str, a: &str, b: &str, f: Family) -> Wire {
    Wire {
        id: id.into(),
        from_device: a.into(),
        from_port: "o".into(),
        to_device: b.into(),
        to_port: "i".into(),
        family: f,
    }
}

#[test]
fn sub_diagrams_split_by_family_and_group_parallel_wires() {
    let wires = [
        wire("W1", "cam", "sw", Family::Sdi),
        wire("W2", "cam", "sw", Family::Sdi),
        wire("W3", "sw", "proj", Family::Tmds),
        wire("W4", "sw", "net", Family::Ethernet),
        wire("W5", "ups", "sw", Family::Power),
        wire("W6", "ref", "sw", Family::Sync),
    ];
    let v = sub_diagram(Diagram::Video, &wires);
    assert_eq!(v.devices, vec!["cam", "proj", "sw"]);
    assert_eq!(v.groups.len(), 2);
    let g = v.groups.iter().find(|g| g.family == Family::Sdi).unwrap();
    assert_eq!(g.wires, vec!["W1", "W2"]);
    let all = all_sub_diagrams(&wires);
    let order: Vec<_> = all.iter().map(|s| s.diagram).collect();
    assert_eq!(
        order,
        vec![
            Diagram::Video,
            Diagram::Network,
            Diagram::Sync,
            Diagram::Power
        ]
    );
    assert!(sub_diagram(Diagram::Usb, &wires).groups.is_empty());
}

#[test]
fn model_round_trips_through_json() {
    let sw = m("gen-switcher-2slot");
    let s = serde_json::to_string(&sw).unwrap();
    assert_eq!(serde_json::from_str::<DeviceModel>(&s).unwrap(), sw);
}

#[test]
fn layout_puts_sources_left_and_is_deterministic() {
    use crate::layout::*;
    let wires = vec![
        wire("V1", "CAM", "SW", Family::Sdi),
        wire("V2", "SW", "PRJ", Family::Sdi),
        wire("V3", "SW", "REC", Family::Sdi),
        wire("E1", "SW", "PRJ", Family::Ethernet),
    ];
    let sub = sub_diagram(Diagram::Video, &wires);
    let names: std::collections::BTreeMap<String, String> =
        [("SW".to_string(), "Switcher".to_string())].into();
    let l = layout(&sub, &names);
    let x = |id: &str| l.nodes.iter().find(|n| n.id == id).unwrap().x;
    assert!(x("CAM") < x("SW") && x("SW") < x("PRJ") && x("SW") < x("REC"));
    assert_eq!(
        l.nodes.iter().find(|n| n.id == "SW").unwrap().label,
        "Switcher"
    );
    assert_eq!(l.nodes.iter().find(|n| n.id == "CAM").unwrap().label, "CAM");
    assert_eq!(l.edges.len(), 3);
    // No two devices overlap and all stay inside the canvas.
    for a in &l.nodes {
        assert!(a.x >= 0 && a.y >= 0 && a.x + NODE_W <= l.width && a.y + NODE_H <= l.height);
        for b in l.nodes.iter().filter(|b| b.id != a.id) {
            let apart = a.x + NODE_W <= b.x
                || b.x + NODE_W <= a.x
                || a.y + NODE_H <= b.y
                || b.y + NODE_H <= a.y;
            assert!(apart, "{} overlaps {}", a.id, b.id);
        }
    }
    assert_eq!(l, layout(&sub, &names));
}

#[test]
fn layout_survives_cycles_and_self_loops() {
    use crate::layout::*;
    let wires = vec![
        wire("A", "X", "Y", Family::Sdi),
        wire("B", "Y", "X", Family::Sdi),
        wire("C", "X", "X", Family::Sdi),
    ];
    let l = layout(&sub_diagram(Diagram::Video, &wires), &Default::default());
    assert_eq!(l.nodes.len(), 2);
    assert_eq!(l.edges.len(), 3);
    assert!(l.edges.iter().all(|e| e.path.starts_with('M')));
    let empty = layout(&sub_diagram(Diagram::Video, &[]), &Default::default());
    assert!(empty.nodes.is_empty() && empty.width > 0);
}

#[test]
fn svg_export_escapes_user_text_and_lists_every_device() {
    use crate::{layout::layout, svg::to_svg};
    let wires = vec![wire("V<1>", "A&B", "C", Family::Sdi)];
    let sub = sub_diagram(Diagram::Video, &wires);
    let names = [("C".to_string(), "\"Cam\" </text><script>".to_string())].into();
    let l = layout(&sub, &names);
    let s = to_svg(Diagram::Video, "Show & <tell>", &l);
    assert!(s.starts_with("<?xml") && s.trim_end().ends_with("</svg>"));
    assert!(!s.contains("<script>") && !s.contains("<tell>"));
    assert!(s.contains("A&amp;B") && s.contains("V&lt;1&gt;") && s.contains("VIDEO"));
    assert_eq!(s.matches("<rect").count(), 1 + l.nodes.len());
}

#[test]
fn pinned_devices_keep_their_place_and_the_canvas_grows() {
    use crate::layout::*;
    let wires = vec![wire("V1", "A", "B", Family::Sdi)];
    let sub = sub_diagram(Diagram::Video, &wires);
    let auto = layout(&sub, &Default::default());
    let pins = [("B".to_string(), (500, 300)), ("ZZ".to_string(), (1, 1))].into();
    let l = layout_with(&sub, &Default::default(), &pins);
    let b = l.nodes.iter().find(|n| n.id == "B").unwrap();
    assert_eq!((b.x, b.y), (500, 300));
    assert!(l.width >= 500 + NODE_W && l.height >= 300 + NODE_H);
    // The unpinned device and the unknown pin do not move or appear.
    let a = |l: &Layout| l.nodes.iter().find(|n| n.id == "A").map(|n| (n.x, n.y));
    assert_eq!(a(&l), a(&auto));
    assert_eq!(l.nodes.len(), 2);
    // The link follows the moved device.
    assert!(l.edges[0].path.contains("500"));
    assert_ne!(l.edges[0].path, auto.edges[0].path);
}

#[test]
fn master_holds_every_wire_and_only_appears_with_two_sub_diagrams() {
    use crate::diagram::with_master;
    let one = vec![wire("V1", "A", "B", Family::Sdi)];
    assert_eq!(with_master(&one).len(), 1);
    let two = vec![
        wire("V1", "A", "B", Family::Sdi),
        wire("N1", "B", "C", Family::Ethernet),
    ];
    let subs = with_master(&two);
    assert_eq!(subs[0].diagram, Diagram::Master);
    assert_eq!(subs[0].devices, ["A", "B", "C"]);
    assert_eq!(subs[0].groups.len(), 2);
    assert_eq!(subs.len(), 3);
    assert!(!Diagram::ALL.contains(&Diagram::Master));
}
