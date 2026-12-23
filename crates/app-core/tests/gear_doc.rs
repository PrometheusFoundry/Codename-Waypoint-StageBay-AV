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
}
