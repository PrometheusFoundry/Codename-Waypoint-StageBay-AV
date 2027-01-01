//! The equipment document is validated, stored canonically and reloaded.

use cablepath_app_core::ProjectWorkspace;

fn project_path() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-gear-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("synthetic.cablepath")
}

#[test]
fn gear_is_validated_stored_and_reloaded() {
    let path = project_path();
    let mut ws = ProjectWorkspace::create(&path).unwrap();
    assert_eq!(ws.state().unwrap().gear, None);
    assert!(ws.set_gear(Some("not json")).is_err());
    assert!(ws.set_gear(Some("{\"items\":5}")).is_err());
    assert_eq!(ws.state().unwrap().gear, None);

    let mut g = cablepath_gear::Gear::default();
    g.add_item("CONSOLE", "Console").unwrap();
    let json = serde_json::to_string(&g).unwrap();
    assert_eq!(
        ws.set_gear(Some(&json)).unwrap().gear.as_deref(),
        Some(json.as_str())
    );
    drop(ws);
    let ws = ProjectWorkspace::open(&path).unwrap();
    assert_eq!(ws.state().unwrap().gear.as_deref(), Some(json.as_str()));
    let mut ws = ws;
    assert_eq!(ws.set_gear(None).unwrap().gear, None);
}

#[test]
fn the_patch_list_is_exported_and_an_empty_one_is_refused() {
    use cablepath_gear::{Dir, End, Gear, numbered_ports};
    let mut ws = ProjectWorkspace::create(&project_path()).unwrap();
    assert!(ws.export_gear_patch("2026-12-23T10:00:00Z").is_err());
    let mut g = Gear::default();
    for (id, dir, p) in [("SB", Dir::Out, "OUT"), ("CON", Dir::In, "IN")] {
        g.add_item(id, id).unwrap();
        g.add_module(id, "M", numbered_ports(p, 2, "SDI", dir, "BNC").unwrap())
            .unwrap();
    }
    let end = |item: &str, port: &str| End {
        item: item.into(),
        port: port.into(),
    };
    g.add_patch(end("SB", "OUT1"), end("CON", "IN2"), "C-007")
        .unwrap();
    ws.set_gear(Some(&serde_json::to_string(&g).unwrap()))
        .unwrap();
    let out = ws.export_gear_patch("2026-12-23T10:00:00Z").unwrap();
    assert_eq!(out.route_count, 1);
    let csv = std::fs::read_to_string(&out.path).unwrap();
    assert_eq!(csv, cablepath_gear::patch_list_csv(&g.patch_list()));
    // A second export never replaces the first file.
    let again = ws.export_gear_patch("2026-12-23T10:00:00Z").unwrap();
    assert_ne!(again.path, out.path);
}

#[test]
fn list_pages_are_exported_as_csv_and_empty_or_unknown_lists_are_refused() {
    let at = "2026-12-23T10:00:00Z";
    let mut ws = ProjectWorkspace::create(&project_path()).unwrap();
    for kind in ["racks", "ip", "gearlist", "nothing"] {
        assert!(ws.export_list(kind, at).is_err(), "{kind}");
    }
    let mut g = cablepath_gear::Gear::default();
    g.add_item("SW", "Switch").unwrap();
    g.items[0].ip = "10.0.1.5".into();
    ws.set_gear(Some(&serde_json::to_string(&g).unwrap()))
        .unwrap();
    let mut r = cablepath_rack::Racks::default();
    r.add_rack("r1", "Baie", 12).unwrap();
    // A rack with nothing in it has no list.
    ws.set_racks(Some(&serde_json::to_string(&r).unwrap()))
        .unwrap();
    assert!(ws.export_list("racks", at).is_err());
    let p = cablepath_rack::Placement {
        id: "p1".into(),
        content: cablepath_rack::Content::Device("SW".into()),
        face: cablepath_rack::Face::Front,
        ru: 3,
        height: 1,
        parts: 1,
        slot: 0,
    };
    r.place("r1", p, &g).unwrap();
    ws.set_racks(Some(&serde_json::to_string(&r).unwrap()))
        .unwrap();
    let out = ws.export_list("racks", at).unwrap();
    assert_eq!(out.route_count, 1);
    assert_eq!(
        std::fs::read_to_string(&out.path).unwrap(),
        cablepath_rack::rack_list_csv(&r, &g)
    );
    // Addresses typed on the equipment are in the IP list without any IP plan.
    let ip = ws.export_list("ip", at).unwrap();
    let csv = std::fs::read_to_string(&ip.path).unwrap();
    assert!(csv.contains("10.0.1.5,Switch"), "{csv}");
}

#[test]
fn patch_diagrams_are_exported_as_one_svg_and_none_is_refused() {
    use cablepath_gear::Gear;
    use cablepath_library::gear_link;
    let mut ws = ProjectWorkspace::create(&project_path()).unwrap();
    assert!(ws.export_patch_diagrams("2026-12-23T10:00:00Z").is_err());
    let mut g = Gear::default();
    gear_link::place_device(
        &mut g,
        "CAM",
        "Cam <1>",
        "gen-sdi-camera",
        Default::default(),
        None,
    )
    .unwrap();
    gear_link::place_device(
        &mut g,
        "PRJ",
        "Projector",
        "gen-projector",
        Default::default(),
        None,
    )
    .unwrap();
    let end = |i: &str, p: &str| cablepath_gear::End {
        item: i.into(),
        port: p.into(),
    };
    gear_link::patch(&mut g, end("CAM", "SDI-OUT"), end("PRJ", "SDI-IN"), "V1").unwrap();
    gear_link::patch(&mut g, end("CAM", "LAN"), end("PRJ", "LAN"), "N1").unwrap();
    ws.set_gear(Some(&serde_json::to_string(&g).unwrap()))
        .unwrap();
    g.set_diagram_pos("VIDEO", "PRJ", 700, 120).unwrap();
    ws.set_gear(Some(&serde_json::to_string(&g).unwrap()))
        .unwrap();
    let out = ws.export_patch_diagrams("2026-12-23T10:00:00Z").unwrap();
    assert_eq!(out.route_count, 3);
    assert!(
        std::fs::read_to_string(&out.path)
            .unwrap()
            .contains("x=\"700\"")
    );
    let svg = std::fs::read_to_string(&out.path).unwrap();
    assert!(
        svg.contains("MASTER")
            && svg.contains("VIDEO")
            && svg.contains("NETWORK")
            && svg.contains("Cam &lt;1&gt;")
    );
    assert!(!svg.contains("Cam <1>"));
    let again = ws.export_patch_diagrams("2026-12-23T10:00:00Z").unwrap();
    assert_ne!(again.path, out.path);
    let pdf = ws
        .export_patch_diagrams_pdf("2026-12-23T10:00:00Z")
        .unwrap();
    assert_eq!(pdf.route_count, 3);
    assert!(pdf.path.ends_with(".pdf"));
    let bytes = std::fs::read(&pdf.path).unwrap();
    assert!(bytes.starts_with(b"%PDF-1.4"));
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("/Count 3") && text.contains("MASTER") && text.contains("VIDEO"));
}

#[test]
fn saving_over_a_locked_device_is_refused_until_it_is_unlocked() {
    let mut ws = ProjectWorkspace::create(&project_path()).unwrap();
    let mut g = cablepath_gear::Gear::default();
    g.add_item("CONSOLE", "Console").unwrap();
    g.set_locked("CONSOLE", true).unwrap();
    let json = |g: &cablepath_gear::Gear| serde_json::to_string(g).unwrap();
    ws.set_gear(Some(&json(&g))).unwrap();

    let mut changed = g.clone();
    changed.items[0].name = "Other".into();
    assert!(ws.set_gear(Some(&json(&changed))).is_err());
    assert!(ws.set_gear(None).is_err());
    assert_eq!(ws.state().unwrap().gear.as_deref(), Some(json(&g).as_str()));

    g.set_locked("CONSOLE", false).unwrap();
    ws.set_gear(Some(&json(&g))).unwrap();
    ws.set_gear(None).unwrap();
}
