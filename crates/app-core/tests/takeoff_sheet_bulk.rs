//! Bulk De/À editing of pull sheet lines from the takeoff (spec §10, stage
//! 10c) on SYNTHETIC files: manual edits (9f), all or nothing.

use cablepath_app_core::ProjectWorkspace;
use cablepath_app_dto::WorkspaceStateDto;
use std::path::{Path, PathBuf};

const DXF: &[u8] = include_bytes!("../../../fixtures/synthetic/dxf/synthetic-venue-mm-r2018.dxf");
const INVENTORY: &[u8] = include_bytes!("../../inventory/tests/fixtures/synthetic-inventory.csv");

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-sheetbulk-{}-{}-{name}",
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

fn ids(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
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
    std::fs::write(
        &sheet,
        "Câble;De;À\nSHEET-9;RACK-01;SPK-L\nSHEET-10;RACK-01;\n",
    )
    .unwrap();
    let project = root.join("Bulk.cablepath");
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

fn ends(st: &WorkspaceStateDto, id: &str) -> (Option<String>, Option<String>) {
    let r = st
        .cable_list
        .routes
        .iter()
        .find(|r| r.route_id == id)
        .unwrap();
    (r.from.clone(), r.to.clone())
}

fn s(v: &str) -> Option<String> {
    Some(v.to_string())
}

#[test]
fn de_and_a_are_set_on_many_sheet_lines_as_manual_edits() {
    let root = tmp("set");
    let (project, mut ws) = build(&root);
    let st = ws
        .edit_sheet_values_many(&ids(&["SHEET-9", "SHEET-10"]), "to", Some(" MON-09 "))
        .unwrap();
    assert_eq!(ends(&st, "SHEET-9"), (s("RACK-01"), s("MON-09")));
    assert_eq!(ends(&st, "SHEET-10"), (s("RACK-01"), s("MON-09")));
    // The sheet's own values are kept beside the edits.
    let line = |st: &WorkspaceStateDto, id: &str| {
        st.sheet_lines
            .iter()
            .find(|l| l.cable_id == id)
            .unwrap()
            .clone()
    };
    let l9 = line(&st, "SHEET-9");
    assert_eq!(l9.to, "SPK-L");
    assert_eq!(
        (l9.edits[0].field.as_str(), l9.edits[0].value.as_str()),
        ("to", "MON-09")
    );
    assert_eq!(line(&st, "SHEET-10").edits[0].original, "");
    // Groups follow at once.
    assert!(st.takeoff_groups.iter().any(|g| g.by == "to"
        && g.key.as_deref() == Some("MON-09")
        && g.route_ids == ids(&["SHEET-9", "SHEET-10"])));
    // Back to the sheet's value on one line: SHEET-10 keeps its edit.
    let st = ws
        .edit_sheet_values_many(&ids(&["SHEET-9"]), "to", None)
        .unwrap();
    assert_eq!(ends(&st, "SHEET-9"), (s("RACK-01"), s("SPK-L")));
    assert_eq!(ends(&st, "SHEET-10"), (s("RACK-01"), s("MON-09")));
    // Saved, and every change is in the edit history.
    drop(ws);
    let ws = ProjectWorkspace::open(&project).unwrap();
    assert_eq!(
        ends(&ws.state().unwrap(), "SHEET-10"),
        (s("RACK-01"), s("MON-09"))
    );
    drop(ws);
    let store = cablepath_project_store::ProjectStore::open(&project).unwrap();
    let h: Vec<_> = store
        .sheet_edit_history()
        .unwrap()
        .into_iter()
        .map(|e| (e.cable_id, e.field, e.value))
        .collect();
    let t = |v: &str| v.to_string();
    assert_eq!(
        h,
        [
            (t("SHEET-9"), t("to"), s("MON-09")),
            (t("SHEET-10"), t("to"), s("MON-09")),
            (t("SHEET-9"), t("to"), None),
        ]
    );
}

#[test]
fn a_refused_bulk_endpoint_edit_changes_nothing() {
    let root = tmp("refuse");
    let (project, mut ws) = build(&root);
    let before = ws.state().unwrap();
    // A traced route in the selection: named, nothing changed.
    let e = ws
        .edit_sheet_values_many(&ids(&["SHEET-9", "C-001"]), "from", Some("RACK-02"))
        .unwrap_err()
        .to_string();
    assert!(e.contains("C-001") && e.contains("viennent du plan"), "{e}");
    assert!(ws.edit_sheet_values_many(&[], "from", Some("X")).is_err());
    assert!(
        ws.edit_sheet_values_many(&ids(&["SHEET-9"]), "notes", Some("X"))
            .is_err()
    );
    // Nothing would change: same value, or no edit to put back.
    let e = ws
        .edit_sheet_values_many(&ids(&["SHEET-9"]), "from", Some("RACK-01"))
        .unwrap_err()
        .to_string();
    assert!(e.contains("rien à modifier"), "{e}");
    assert!(
        ws.edit_sheet_values_many(&ids(&["SHEET-9", "SHEET-10"]), "to", None)
            .is_err()
    );
    assert_eq!(ws.state().unwrap(), before);
    drop(ws);
    assert_eq!(
        ProjectWorkspace::open(&project).unwrap().state().unwrap(),
        before
    );
}
