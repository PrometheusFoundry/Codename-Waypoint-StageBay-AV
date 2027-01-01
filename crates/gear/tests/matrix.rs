use cablepath_gear::{Dir, End, Gear, Port, PortInfo};

fn port(id: &str, dir: Dir) -> Port {
    Port {
        id: id.into(),
        label: id.into(),
        signal: "SDI".into(),
        dir,
        connector: "BNC".into(),
    }
}

fn rig() -> Gear {
    let mut g = Gear::default();
    g.add_item("cam", "Camera").unwrap();
    g.add_module("cam", "Out", vec![port("o", Dir::Out)])
        .unwrap();
    g.add_item("mx", "Matrix").unwrap();
    g.add_module(
        "mx",
        "IO",
        vec![
            port("i1", Dir::In),
            port("i2", Dir::In),
            port("o1", Dir::Out),
        ],
    )
    .unwrap();
    g.add_item("mon", "Monitor").unwrap();
    g.add_module("mon", "In", vec![port("i", Dir::In)]).unwrap();
    g.add_patch(
        End {
            item: "cam".into(),
            port: "o".into(),
        },
        End {
            item: "mx".into(),
            port: "i1".into(),
        },
        "",
    )
    .unwrap();
    g.add_patch(
        End {
            item: "mx".into(),
            port: "o1".into(),
        },
        End {
            item: "mon".into(),
            port: "i".into(),
        },
        "",
    )
    .unwrap();
    g
}

#[test]
fn route_checks_directions_and_clears() {
    let mut g = rig();
    g.set_route("mx", "o1", "i1").unwrap();
    assert_eq!(g.item("mx").unwrap().routes["o1"], "i1");
    assert!(
        g.set_route("mx", "i1", "i2").is_err(),
        "output must be an output"
    );
    assert!(
        g.set_route("mx", "o1", "o1").is_err(),
        "input must be an input"
    );
    assert!(g.set_route("mx", "zz", "i1").is_err());
    assert!(g.set_route("nope", "o1", "i1").is_err());
    g.set_route("mx", "o1", "").unwrap();
    assert!(g.item("mx").unwrap().routes.is_empty());
}

#[test]
fn resolution_follows_route_and_cable_and_is_never_invented() {
    let mut g = rig();
    assert_eq!(
        g.resolution_at("mx", "o1"),
        None,
        "no route, nothing stated"
    );
    g.set_route("mx", "o1", "i1").unwrap();
    assert_eq!(
        g.resolution_at("mx", "o1"),
        None,
        "route but nobody states a resolution"
    );
    g.set_port_info(
        "cam",
        "o",
        PortInfo {
            resolution: "1920x1080".into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        g.resolution_at("mx", "o1").as_deref(),
        Some("1920x1080"),
        "through the cable and the crosspoint"
    );
    assert_eq!(
        g.resolution_at("mon", "i").as_deref(),
        Some("1920x1080"),
        "and on to the monitor"
    );
    g.set_port_info(
        "mx",
        "i1",
        PortInfo {
            resolution: "3840x2160".into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        g.resolution_at("mx", "o1").as_deref(),
        Some("3840x2160"),
        "a stated input wins"
    );
    g.set_route("mx", "o1", "i2").unwrap();
    assert_eq!(g.resolution_at("mx", "o1"), None, "i2 is unfed");
}

#[test]
fn a_loop_of_matrices_ends_in_none() {
    let mut g = Gear::default();
    for id in ["a", "b"] {
        g.add_item(id, id).unwrap();
        g.add_module(id, "IO", vec![port("i", Dir::In), port("o", Dir::Out)])
            .unwrap();
        g.set_route(id, "o", "i").unwrap();
    }
    g.add_patch(
        End {
            item: "a".into(),
            port: "o".into(),
        },
        End {
            item: "b".into(),
            port: "i".into(),
        },
        "",
    )
    .unwrap();
    g.add_patch(
        End {
            item: "b".into(),
            port: "o".into(),
        },
        End {
            item: "a".into(),
            port: "i".into(),
        },
        "",
    )
    .unwrap();
    assert_eq!(g.resolution_at("a", "o"), None);
}

#[test]
fn removing_a_module_drops_its_routes() {
    let mut g = rig();
    g.set_route("mx", "o1", "i1").unwrap();
    let mid = g.item("mx").unwrap().modules[0].id.clone();
    g.remove_module("mx", &mid);
    assert!(g.item("mx").unwrap().routes.is_empty());
}

#[test]
fn a_group_moves_together_and_never_comes_apart() {
    use std::collections::BTreeMap;
    let mut g = Gear::default();
    for (id, grp) in [("a", "FOH"), ("b", "FOH"), ("c", "Stage"), ("d", "")] {
        g.add_item(id, id).unwrap();
        g.items.iter_mut().find(|i| i.id == id).unwrap().group = grp.into();
    }
    let cur: BTreeMap<String, (i32, i32)> = [
        ("a", (100, 100)),
        ("b", (200, 140)),
        ("c", (300, 100)),
        ("d", (0, 0)),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    assert_eq!(g.move_group("VIDEO", "a", 130, 90, &cur).unwrap(), 2);
    let pos = &g.diagram_pos["VIDEO"];
    assert_eq!((pos["a"], pos["b"]), ((130, 90), (230, 130)));
    assert!(!pos.contains_key("c"), "other groups stay");
    // An item without a group moves alone.
    assert_eq!(g.move_group("VIDEO", "d", 10, 10, &cur).unwrap(), 1);
    // A move that would push a member off the diagram is refused whole.
    let mut g2 = g.clone();
    g2.diagram_pos.clear();
    assert!(g2.move_group("VIDEO", "b", 0, 0, &cur).is_err());
    assert!(g2.diagram_pos.is_empty());
}
