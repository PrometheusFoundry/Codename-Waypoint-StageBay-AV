use cablepath_gear::{Dir, Gear, Port, PortInfo};

fn gear() -> Gear {
    let mut g = Gear::default();
    g.add_item("SW1", "Switch").unwrap();
    g.add_module(
        "SW1",
        "Ports",
        vec![Port {
            id: "P1".into(),
            label: "P1".into(),
            signal: "SDI".into(),
            dir: Dir::Out,
            connector: "BNC".into(),
        }],
    )
    .unwrap();
    g
}

#[test]
fn info_is_trimmed_stored_and_cleared_when_empty() {
    let mut g = gear();
    let info = PortInfo {
        ip: " 10.0.0.5 ".into(),
        resolution: "1920x1080".into(),
        rate: "59.94".into(),
        note: String::new(),
    };
    g.set_port_info("SW1", "P1", info).unwrap();
    assert_eq!(g.item("SW1").unwrap().port_info["P1"].ip, "10.0.0.5");
    let json = serde_json::to_string(&g).unwrap();
    let back: Gear = serde_json::from_str(&json).unwrap();
    assert_eq!(back, g);
    g.set_port_info("SW1", "P1", PortInfo::default()).unwrap();
    assert!(g.item("SW1").unwrap().port_info.is_empty());
}

#[test]
fn unknown_item_or_port_is_refused_and_old_files_still_load() {
    let mut g = gear();
    assert!(g.set_port_info("NOPE", "P1", PortInfo::default()).is_err());
    assert!(g.set_port_info("SW1", "P9", PortInfo::default()).is_err());
    let old = r#"{"items":[{"id":"A","name":"A","modules":[]}],"patches":[]}"#;
    let g: Gear = serde_json::from_str(old).unwrap();
    assert!(g.items[0].port_info.is_empty());
}

#[test]
fn removing_a_module_drops_its_port_info() {
    let mut g = gear();
    g.set_port_info(
        "SW1",
        "P1",
        PortInfo {
            rate: "50".into(),
            ..Default::default()
        },
    )
    .unwrap();
    let mid = g.item("SW1").unwrap().modules[0].id.clone();
    g.remove_module("SW1", &mid);
    assert!(g.item("SW1").unwrap().port_info.is_empty());
}
