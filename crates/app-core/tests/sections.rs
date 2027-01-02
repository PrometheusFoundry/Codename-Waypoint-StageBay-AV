//! Cable path sections (migration 54) on SYNTHETIC files.

use cablepath_app_core::ProjectWorkspace;
use std::path::PathBuf;

const DXF: &[u8] = include_bytes!("../../../fixtures/synthetic/dxf/synthetic-venue-mm-r2018.dxf");

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-sect-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn snap(ws: &ProjectWorkspace, tag: &str) -> String {
    ws.plan()
        .unwrap()
        .plan()
        .equipment
        .iter()
        .find(|b| b.tag.as_deref() == Some(tag))
        .unwrap_or_else(|| panic!("{tag}"))
        .snap_id()
}

fn section_of(ws: &ProjectWorkspace, id: &str) -> Option<String> {
    ws.state()
        .unwrap()
        .cable_list
        .routes
        .into_iter()
        .find(|r| r.route_id == id)
        .unwrap()
        .section
}

#[test]
fn a_cable_goes_in_a_section_of_its_department_and_it_is_kept_on_reopen() {
    let root = tmp("basic");
    let dxf = root.join("venue.dxf");
    std::fs::write(&dxf, DXF).unwrap();
    let project = root.join("S.cablepath");
    let mut ws = ProjectWorkspace::create(&project).unwrap();
    ws.import_drawing(&dxf, true).unwrap();
    let picks = vec![snap(&ws, "RACK-01"), snap(&ws, "SPK-L")];

    // Sections belong to a listed department; the same name twice is one.
    assert!(ws.add_section("nope", "Scène").is_err());
    ws.add_section("audio", "Main stage").unwrap();
    let st = ws.add_section("audio", "  main   STAGE ").unwrap();
    assert_eq!(st.sections.len(), 1);
    assert!(ws.add_section("audio", "   ").is_err());

    // A section needs a listed department: nothing is traced otherwise.
    assert!(
        ws.trace_with_section(&picks, None, None, Some("Main stage"))
            .is_err()
    );
    assert!(
        ws.trace_with_section(&picks, Some("nope"), None, Some("Main stage"))
            .is_err()
    );
    assert!(ws.state().unwrap().cable_list.routes.is_empty());

    ws.trace_with_section(&picks, Some("audio"), None, Some("main stage"))
        .unwrap();
    assert_eq!(section_of(&ws, "C-001").as_deref(), Some("Main stage"));
    // A new name typed while tracing is made with the cable.
    ws.trace_with_section(&picks, Some("audio"), None, Some("Delay towers"))
        .unwrap();
    assert_eq!(section_of(&ws, "C-002").as_deref(), Some("Delay towers"));
    assert_eq!(ws.state().unwrap().sections.len(), 2);

    // Moving the cable to another department drops its section.
    ws.set_department_many(&["C-001".to_string()], Some("video"))
        .unwrap();
    assert_eq!(section_of(&ws, "C-001"), None);

    // Put back, saved with the project, and clearable.
    ws.set_department_many(&["C-001".to_string()], Some("audio"))
        .unwrap();
    ws.set_section_many(&["C-001".to_string()], Some("Main stage"))
        .unwrap();
    drop(ws);
    let mut ws = ProjectWorkspace::open(&project).unwrap();
    assert_eq!(section_of(&ws, "C-001").as_deref(), Some("Main stage"));
    assert_eq!(ws.state().unwrap().sections.len(), 2);
    ws.set_section_many(&["C-001".to_string()], None).unwrap();
    assert_eq!(section_of(&ws, "C-001"), None);
}

#[test]
fn a_section_never_changes_a_length() {
    let root = tmp("length");
    let dxf = root.join("venue.dxf");
    std::fs::write(&dxf, DXF).unwrap();
    let mut ws = ProjectWorkspace::create(&root.join("L.cablepath")).unwrap();
    ws.import_drawing(&dxf, true).unwrap();
    let picks = vec![snap(&ws, "RACK-01"), snap(&ws, "SPK-L")];
    ws.trace_with_section(&picks, Some("audio"), None, None)
        .unwrap();
    let len = |ws: &ProjectWorkspace| ws.state().unwrap().cable_list.results[0].required_length_um;
    let before = len(&ws);
    ws.add_section("audio", "Delay towers").unwrap();
    ws.set_section_many(&["C-001".to_string()], Some("Delay towers"))
        .unwrap();
    assert_eq!(len(&ws), before);
}
