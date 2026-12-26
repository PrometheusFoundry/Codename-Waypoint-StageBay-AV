//! Ceiling height (ADR-0016) on SYNTHETIC files.

use cablepath_app_core::ProjectWorkspace;
use std::path::{Path, PathBuf};

const DXF: &[u8] = include_bytes!("../../../fixtures/synthetic/dxf/synthetic-venue-mm-r2018.dxf");
const INVENTORY: &[u8] = include_bytes!("../../inventory/tests/fixtures/synthetic-inventory.csv");

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-dept-{}-{}-{name}",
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

/// 3 traced cables (no type), the inventory applied, and a pull sheet line
/// SHEET-9 that is not traced.
fn build(root: &Path) -> (PathBuf, ProjectWorkspace) {
    let dir = root.join("originals");
    std::fs::create_dir_all(&dir).unwrap();
    let (dxf, csv, sheet) = (
        dir.join("venue.dxf"),
        dir.join("ProductList.csv"),
        dir.join("pull.csv"),
    );
    std::fs::write(&dxf, DXF).unwrap();
    std::fs::write(&csv, INVENTORY).unwrap();
    std::fs::write(&sheet, "Câble;De;À\nSHEET-9;RACK-01;SPK-L\n").unwrap();
    let project = root.join("Dept.cablepath");
    let mut ws = ProjectWorkspace::create(&project).unwrap();
    ws.import_drawing(&dxf, true).unwrap();
    for to in ["SPK-L", "SPK-R", "PJ-01"] {
        let picks = vec![snap(&ws, "RACK-01"), snap(&ws, to)];
        ws.trace(&picks).unwrap();
    }
    ws.preview_inventory(&csv).unwrap();
    ws.apply_inventory().unwrap();
    ws.preview_pullsheet(&sheet, None).unwrap();
    ws.apply_pullsheet().unwrap();
    (project, ws)
}


fn result(ws: &ProjectWorkspace, id: &str) -> cablepath_app_dto::CalculationResultDto {
    ws.state()
        .unwrap()
        .cable_list
        .results
        .into_iter()
        .find(|r| r.route_id == id)
        .unwrap()
}

#[test]
fn the_ceiling_height_is_added_twice_as_its_own_line_once_approved() {
    let root = tmp("ceiling");
    let (project, mut ws) = build(&root);
    let base = result(&ws, "C-001");
    let required0 = base.required_length_um.expect("resolved");
    let three_m = 3_000_000;
    // Saved but not approved: nothing is added, and the engine says why.
    ws.set_ceiling(Some(three_m), None, None).unwrap();
    let r = result(&ws, "C-001");
    assert_eq!(r.required_length_um, Some(required0));
    assert!(!r.findings.is_empty());
    // Approved: exactly 2 x 3 m more, as a line of its own.
    let st = ws
        .set_ceiling(Some(three_m), Some("TD"), Some("2026-12-26"))
        .unwrap();
    assert_eq!(st.ceiling.as_ref().unwrap().height_um, three_m);
    let r = result(&ws, "C-001");
    assert_eq!(r.required_length_um, Some(required0 + 2 * three_m));
    assert!(
        r.contributions
            .iter()
            .any(|c| c.label.contains("plafond") && c.length_um == 2 * three_m),
        "{:?}",
        r.contributions
    );
    // The measured path itself is untouched.
    assert_eq!(r.measured_path_um, base.measured_path_um);
    // Saved with the project.
    drop(ws);
    let mut ws = ProjectWorkspace::open(&project).unwrap();
    assert_eq!(
        result(&ws, "C-001").required_length_um,
        Some(required0 + 2 * three_m)
    );
    // Removed: back to the old length; a bad height is refused.
    assert!(ws.set_ceiling(Some(0), Some("TD"), Some("d")).is_err());
    assert!(ws.set_ceiling(Some(200_000_000), Some("TD"), Some("d")).is_err());
    ws.set_ceiling(None, None, None).unwrap();
    assert_eq!(result(&ws, "C-001").required_length_um, Some(required0));
    assert!(ws.state().unwrap().ceiling.is_none());
}
