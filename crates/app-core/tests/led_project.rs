//! The LED wall project is stored in the project folder and survives a reopen.

use cablepath_app_core::ProjectWorkspace;
use std::path::PathBuf;

fn project_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-led-{}-{}-{name}",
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
fn led_project_is_validated_stored_and_reloaded() {
    let path = project_dir("roundtrip");
    let mut ws = ProjectWorkspace::create(&path).unwrap();
    assert_eq!(ws.state().unwrap().led_project, None);

    // Not a planner project: refused, nothing stored.
    assert!(ws.set_led_project(Some("{\"nope\":1}")).is_err());
    assert!(ws.set_led_project(Some("not json")).is_err());
    assert_eq!(ws.state().unwrap().led_project, None);

    let json = serde_json::to_string(&cablepath_ledwall::LedProject {
        name: "synthetic".into(),
        ..Default::default()
    })
    .unwrap();
    let st = ws.set_led_project(Some(&json)).unwrap();
    assert_eq!(st.led_project.as_deref(), Some(json.as_str()));
    drop(ws);

    let ws = ProjectWorkspace::open(&path).unwrap();
    assert_eq!(
        ws.state().unwrap().led_project.as_deref(),
        Some(json.as_str())
    );
}

#[test]
fn led_exports_are_written_to_the_project_and_refused_when_empty() {
    use cablepath_ledwall::catalog::{panel_named, processor_named};
    use cablepath_ledwall::{LedProject, Processor, Wall};
    let path = project_dir("export");
    let mut ws = ProjectWorkspace::create(&path).unwrap();
    // No LED data yet.
    assert!(ws.export_led("cables", "2026-12-21T00:00:00Z").is_err());

    let mut wall = Wall::new("Main Wall", 0, 16, 8);
    wall.processor = Some(1);
    let p = LedProject {
        name: "synthetic".into(),
        panel_types: vec![panel_named("Unilumin UPAD IV 2.6").unwrap()],
        walls: vec![wall],
        processors: vec![Processor {
            id: 1,
            name: "Processor 1".into(),
            number: "1".into(),
            spec: processor_named("Tessera SX40").unwrap(),
            input_w: 4096,
            input_h: 2160,
            distros: 2,
            auto_distros: false,
            backup: false,
            port_pixels_override: 0,
            receiving_card: String::new(),
            use_fiber: false,
            fiber_backup: false,
            source: None,
            source_output: 0,
        }],
        ..Default::default()
    };
    ws.set_led_project(Some(&serde_json::to_string(&p).unwrap()))
        .unwrap();
    for (kind, head) in [
        ("cables", "Mur,Circuit,Type"),
        ("parts", "Cat\u{e9}gorie,Article"),
    ] {
        let r = ws.export_led(kind, "2026-12-21T00:00:00Z").unwrap();
        assert!(r.route_count > 0, "{kind}");
        let text = std::fs::read_to_string(&r.path).unwrap();
        assert!(text.starts_with(head), "{kind}: {text}");
        assert!(r.path.contains("exports"), "{}", r.path);
    }
    let r = ws.export_led("pixelmap", "2026-12-21T00:00:00Z").unwrap();
    assert!(r.path.ends_with(".svg"), "{}", r.path);
    assert!(
        std::fs::read_to_string(&r.path)
            .unwrap()
            .starts_with("<svg")
    );
    assert!(ws.export_led("nonsense", "2026-12-21T00:00:00Z").is_err());
}

const SAMPLE: &str =
    include_str!("../../ledwall/tests/fixtures/ledwalltool/novastar-simple-wall.ledwall");

#[test]
fn a_ledwall_file_is_imported_once_and_replaced_only_when_confirmed() {
    let path = project_dir("import");
    let mut ws = ProjectWorkspace::create(&path).unwrap();
    let file = path.parent().unwrap().join("Simple Wall.ledwall");
    std::fs::write(&file, SAMPLE).unwrap();

    let st = ws.import_ledwall(&file, false).unwrap();
    let p: cablepath_ledwall::LedProject =
        serde_json::from_str(st.led_project.as_deref().unwrap()).unwrap();
    assert_eq!(p.name, "Novastar Simple Wall");
    assert_eq!(p.walls.len(), 1);
    // Sections the planner does not model are reported, not dropped.
    assert!(
        st.led_import_notes.iter().any(|n| n == "drawing"),
        "{:?}",
        st.led_import_notes
    );

    // A second import over existing LED data needs the replace confirmation.
    assert!(ws.import_ledwall(&file, false).is_err());
    assert!(ws.import_ledwall(&file, true).is_ok());

    // Wrong extension and broken content are refused, and the saved project is untouched.
    let txt = path.parent().unwrap().join("x.txt");
    std::fs::write(&txt, SAMPLE).unwrap();
    assert!(ws.import_ledwall(&txt, true).is_err());
    let bad = path.parent().unwrap().join("bad.ledwall");
    std::fs::write(&bad, "{\"panelTypes\":[{\"spec\":{\"pxW\":-1}}]}").unwrap();
    assert!(ws.import_ledwall(&bad, true).is_err());
    assert!(ws.state().unwrap().led_project.is_some());
}
