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

mod avoffice_catalog {
    use crate::{
        Category, Config, Connect, Dir, Family, avoffice, connect, default_config, resolve,
    };

    #[test]
    fn catalogue_loads_with_unique_ids_and_a_source() {
        let all = avoffice::models();
        assert_eq!(all.len(), avoffice::model_count());
        assert!(all.len() >= 400, "{} models", all.len());
        let mut ids: Vec<&str> = all.iter().map(|m| m.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), all.len(), "duplicate ids");
        assert!(all.iter().all(|m| m.source == avoffice::SOURCE));
        assert!(
            all.iter()
                .all(|m| !m.manufacturer.is_empty() && !m.name.is_empty())
        );
    }

    #[test]
    fn catalogue_ids_do_not_clash_with_builtin_ids() {
        let builtin: Vec<String> = crate::builtin::models().into_iter().map(|m| m.id).collect();
        assert!(avoffice::models().iter().all(|m| !builtin.contains(&m.id)));
    }

    #[test]
    fn every_slot_default_is_a_card_the_slot_accepts() {
        for m in avoffice::models() {
            for s in &m.slots {
                if s.default_card.is_empty() {
                    continue;
                }
                let c = m
                    .cards
                    .iter()
                    .find(|c| c.id == s.default_card)
                    .unwrap_or_else(|| panic!("{}: default card {} missing", m.id, s.default_card));
                assert!(
                    s.accepts_card(c),
                    "{}: slot {} refuses {}",
                    m.id,
                    s.id,
                    c.id
                );
            }
            // The shipped configuration always resolves.
            resolve(&m, &default_config(&m)).unwrap_or_else(|e| panic!("{}: {e}", m.id));
        }
    }

    #[test]
    fn processor_with_default_cards_has_the_cards_ports() {
        let m = avoffice::models()
            .into_iter()
            .find(|m| m.id == "barco-e2")
            .unwrap();
        assert_eq!(m.category, Category::Processor);
        assert_eq!(m.rack_units, Some(4));
        let bare = resolve(&m, &Config::default()).unwrap().len();
        let full = resolve(&m, &default_config(&m)).unwrap();
        assert!(full.len() > bare + 20, "{} vs {bare}", full.len());
        assert!(full.iter().any(|p| p.id.starts_with("in3/")));
    }

    #[test]
    fn a_restricted_slot_refuses_other_cards() {
        let m = avoffice::models()
            .into_iter()
            .find(|m| m.id == "barco-ip4k")
            .unwrap();
        let cfg = Config {
            cards: [("in1".to_string(), "em-hdmi4-out".to_string())].into(),
            lens: None,
        };
        assert!(resolve(&m, &cfg).is_err());
    }

    #[test]
    fn port_reading_is_confirmed_only_when_the_word_settles_it() {
        use crate::Connector::*;
        assert_eq!(
            avoffice::read_port("SDI", "SDI IN 1"),
            (Family::Sdi, Bnc, true)
        );
        assert_eq!(
            avoffice::read_port("BNC", "REF IN"),
            (Family::Sync, Bnc, true)
        );
        assert_eq!(
            avoffice::read_port("BNC", "LTC IN"),
            (Family::Timecode, Bnc, true)
        );
        assert_eq!(
            avoffice::read_port("BNC", "MADI OUT 2"),
            (Family::AudioDigital, Bnc, true)
        );
        // A bare "OUT 3" on a BNC is only a reading of the label.
        assert!(!avoffice::read_port("BNC", "OUT 3").2);
        assert!(!avoffice::read_port("DIN", "S3D IN 1").2);
        assert_eq!(avoffice::read_port("4PIN", "OUT 1").0, Family::LedData);
    }

    #[test]
    fn catalogue_ports_connect_by_the_same_rules() {
        let all = avoffice::models();
        let port = |model: &str, id: &str| {
            all.iter()
                .find(|m| m.id == model)
                .unwrap()
                .ports
                .iter()
                .find(|p| p.id == id)
                .unwrap_or_else(|| panic!("{model} has no {id}"))
                .clone()
        };
        let sync_out = port("rosendahl-nanosync", "vout1");
        let ref_in = port("barco-e2", "gin");
        assert!(
            matches!(connect(&sync_out, &ref_in), Connect::Direct),
            "{sync_out:?} {ref_in:?}"
        );
        assert_eq!(ref_in.dir, Dir::In);
    }

    #[test]
    fn weights_and_lenses_are_kept() {
        let udx = avoffice::models()
            .into_iter()
            .find(|m| m.id == "barco-udx")
            .unwrap();
        assert_eq!(udx.weight_g, Some(92_000));
        assert!(udx.lenses.len() > 5);
    }
}

#[test]
fn rack_units_come_from_the_catalogue_and_are_unknown_otherwise() {
    use crate::gear_link::rack_units_of;
    assert_eq!(rack_units_of("barco-e2"), Some(4));
    assert_eq!(
        rack_units_of("barco-udx"),
        None,
        "a projector is not rack mounted"
    );
    assert_eq!(rack_units_of("no-such-model"), None);
}

#[test]
fn half_width_devices_carry_their_rack_slot_count() {
    use crate::gear_link::rack_parts_of;
    let half: Vec<_> = crate::avoffice::models()
        .into_iter()
        .filter(|m| m.rack_parts == 2)
        .collect();
    assert!(half.len() >= 20, "{} half-width models", half.len());
    assert_eq!(rack_parts_of(&half[0].id), 2);
    assert_eq!(rack_parts_of("barco-e2"), 1);
    assert_eq!(rack_parts_of("no-such-model"), 1);
}

#[test]
fn an_edge_path_reads_back_as_a_cubic_curve() {
    use crate::{layout::layout, svg::rgb};
    let wires = vec![
        wire("V1", "A", "B", Family::Sdi),
        wire("V2", "B", "A", Family::Sdi),
    ];
    let sub = sub_diagram(Diagram::Video, &wires);
    let l = layout(&sub, &Default::default());
    assert!(!l.edges.is_empty());
    for e in &l.edges {
        let c = e.curve().expect("curve");
        assert!(e.path.starts_with(&format!("M{} {}", c[0].0, c[0].1)));
        assert!(e.path.ends_with(&format!("{} {}", c[3].0, c[3].1)));
    }
    let mut bad = l.edges[0].clone();
    bad.path = "M1 2 L3 4".into();
    assert!(bad.curve().is_none());
    assert_eq!(rgb(Diagram::Video), [0x1f, 0x6f, 0xb7]);
}

#[test]
fn svg_wraps_long_device_names_to_fit_the_box() {
    use crate::svg::wrap_label;
    assert_eq!(wrap_label("Cam 1"), vec!["Cam 1"]);
    let two = wrap_label("Mixeur vidéo 2 emplacements");
    assert_eq!(two, vec!["Mixeur vidéo 2", "emplacements"]);
    let long = wrap_label("Processeur vidéo multi-écrans modulaire 8 sorties rack");
    assert_eq!(long.len(), 2);
    assert!(long.iter().all(|l| l.chars().count() <= 19), "{long:?}");
    assert!(long[1].ends_with('\u{2026}'));
    // One unbroken word is cut rather than left to spill out of the box.
    let word = wrap_label("ABCDEFGHIJKLMNOPQRSTUVWXYZABCDEFGHIJKLMNOPQRSTUVWXYZ");
    assert!(word.iter().all(|l| l.chars().count() <= 19), "{word:?}");
}

mod pinned {
    use crate::Diagram;
    use crate::diagram::{Pins, sub_diagram, with_pinned, with_pinned_wires};

    #[test]
    fn empty_gear_still_has_a_master_canvas() {
        let subs = with_pinned(vec![], &Pins::new());
        assert_eq!(subs.len(), 1);
        assert_eq!(subs[0].diagram, Diagram::Master);
        assert!(subs[0].devices.is_empty());
    }

    #[test]
    fn pinned_devices_join_only_their_own_diagram() {
        let mut pins = Pins::new();
        pins.entry("MASTER".into())
            .or_default()
            .insert("B".into(), (0, 0));
        pins.entry("VIDEO".into())
            .or_default()
            .insert("A".into(), (10, 10));
        let subs = with_pinned(
            vec![
                sub_diagram(Diagram::Master, &[]),
                sub_diagram(Diagram::Video, &[]),
            ],
            &pins,
        );
        assert_eq!(subs[0].devices, vec!["B".to_string()]);
        assert_eq!(subs[1].devices, vec!["A".to_string()]);
    }

    #[test]
    fn a_device_dropped_on_a_diagram_that_has_no_wire_is_kept() {
        let mut pins = Pins::new();
        pins.entry("MASTER".into())
            .or_default()
            .insert("B".into(), (0, 0));
        let subs = with_pinned_wires(vec![sub_diagram(Diagram::Video, &[])], &pins, &[]);
        assert_eq!(subs.len(), 2);
        assert_eq!(subs[0].diagram, Diagram::Master);
        assert_eq!(subs[0].devices, vec!["B".to_string()]);
    }
}

#[test]
fn deleting_a_block_or_a_link_removes_its_patches_and_spot() {
    let mut g = sdi_gear();
    gear_link::patch(&mut g, end("cam", "P1"), end("mon", "P1"), "C-01").unwrap();
    gear_link::patch(&mut g, end("cam", "P2"), end("mon2", "P1"), "C-02").unwrap();
    g.set_diagram_pos("VIDEO", "cam", 10, 10).unwrap();
    let before = g.clone();
    gear_link::remove_link(&mut g, "mon", "cam", crate::Family::Sdi);
    assert_eq!(g.patches.len(), 1);
    assert_eq!(g.patches[0].to.item, "mon2");
    let mut g = before;
    gear_link::remove_from_diagram(&mut g, Diagram::Video, "cam");
    assert!(g.patches.is_empty() && g.diagram_pos.is_empty());
    assert_eq!(
        g.items.len(),
        3,
        "the device itself stays in the equipment list"
    );
}

fn sdi_gear() -> cablepath_gear::Gear {
    use cablepath_gear::{Dir as G, Gear, numbered_ports};
    let mut g = Gear::default();
    for (id, dir) in [("cam", G::Out), ("mon", G::In), ("mon2", G::In)] {
        g.add_item(id, id).unwrap();
        g.add_module(id, "IO", numbered_ports("P", 2, "SDI", dir, "BNC").unwrap())
            .unwrap();
    }
    g
}

fn end(i: &str, p: &str) -> cablepath_gear::End {
    cablepath_gear::End {
        item: i.into(),
        port: p.into(),
    }
}

#[test]
fn rear_ports_show_what_each_port_is_patched_to_from_either_side() {
    let mut g = sdi_gear();
    gear_link::patch(&mut g, end("cam", "P1"), end("mon", "P1"), "C-01").unwrap();
    let cam = gear_link::rear_ports(&g, "cam");
    assert_eq!(cam.len(), 2);
    assert_eq!(cam[0].links.len(), 1);
    assert_eq!(cam[0].links[0].other, end("mon", "P1"));
    assert_eq!(cam[0].links[0].cable, "C-01");
    assert!(cam[1].links.is_empty());
    let mon = gear_link::rear_ports(&g, "mon");
    assert_eq!(mon[0].links[0].other, end("cam", "P1"));
    assert!(gear_link::rear_ports(&g, "nope").is_empty());
}

#[test]
fn targets_are_only_the_ports_a_patch_would_accept_in_the_right_direction() {
    let mut g = sdi_gear();
    gear_link::patch(&mut g, end("cam", "P1"), end("mon", "P1"), "").unwrap();
    // from an input: the outputs of other devices, patched output to input
    let t = gear_link::patch_targets(&g, &end("mon", "P2"));
    assert_eq!(
        t.iter().map(|t| t.other.clone()).collect::<Vec<_>>(),
        vec![end("cam", "P1"), end("cam", "P2")]
    );
    assert_eq!(t[0].from, end("cam", "P1"));
    assert_eq!(t[0].to, end("mon", "P2"));
    // a busy input offers nothing
    assert!(gear_link::patch_targets(&g, &end("mon", "P1")).is_empty());
    // from an output: free inputs only
    let t = gear_link::patch_targets(&g, &end("cam", "P2"));
    assert_eq!(t.len(), 3);
    assert!(t.iter().all(|t| t.from == end("cam", "P2")));
    for t in t {
        let mut h = g.clone();
        gear_link::patch(&mut h, t.from, t.to, "").unwrap();
    }
}

#[test]
fn a_users_correction_replaces_only_what_it_states_and_says_so_in_the_source() {
    use crate::overrides::{Override, Overrides};
    let mut o = Overrides::default();
    o.set(
        "barco-e2",
        Override {
            rack_units: Some(5),
            weight_g: Some(30_000),
            ..Override::default()
        },
    )
    .unwrap();
    let before = crate::gear_link::models();
    let after = o.apply(before.clone());
    let pick = |v: &[DeviceModel]| v.iter().find(|m| m.id == "barco-e2").unwrap().clone();
    let (a, b) = (pick(&before), pick(&after));
    assert_eq!((b.rack_units, b.weight_g), (Some(5), Some(30_000)));
    assert_eq!((&b.name, &b.ports), (&a.name, &a.ports));
    assert!(b.source.starts_with(&a.source) && b.source.contains("corrig"));
    assert_eq!(after.len(), before.len());
}

#[test]
fn an_empty_correction_removes_it_and_bad_values_are_refused() {
    use crate::overrides::{Override, Overrides};
    let mut o = Overrides::default();
    let named = |n: &str| Override {
        name: Some(n.into()),
        ..Override::default()
    };
    o.set("barco-e2", named("E2 maison")).unwrap();
    o.set("barco-e2", named("  ")).unwrap();
    assert!(o.models.is_empty());
    let tall = Override {
        rack_units: Some(0),
        ..Override::default()
    };
    assert!(o.set("barco-e2", tall).is_err());
    assert!(o.set(" ", named("x")).is_err());
}

#[test]
fn corrections_survive_the_file_and_a_broken_file_is_an_error_not_a_loss() {
    use crate::overrides::{Override, Overrides};
    let mut o = Overrides::default();
    o.set(
        "barco-e2",
        Override {
            manufacturer: Some("Barco".into()),
            ..Override::default()
        },
    )
    .unwrap();
    assert_eq!(Overrides::parse(&o.to_text()).unwrap(), o);
    assert_eq!(Overrides::parse("").unwrap(), Overrides::default());
    assert!(Overrides::parse("{oops").is_err());
}
