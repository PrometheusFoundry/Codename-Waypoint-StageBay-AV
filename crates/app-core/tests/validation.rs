//! Project validation (spec §12, stage 12a) on SYNTHETIC files: issues come
//! from the project data, each with severity, object, action and fix.

use cablepath_app_core::ProjectWorkspace;
use cablepath_app_dto::{SeverityDto, WorkspaceStateDto};
use std::path::{Path, PathBuf};

const DXF: &[u8] = include_bytes!("../../../fixtures/synthetic/dxf/synthetic-venue-mm-r2018.dxf");
const INVENTORY: &[u8] = include_bytes!("../../inventory/tests/fixtures/synthetic-inventory.csv");

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-valid-{}-{}-{name}",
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
    std::fs::write(&sheet, "Câble;De;À\nSHEET-9;RACK-01;SPK-L\n").unwrap();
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

fn issues(st: &WorkspaceStateDto) -> Vec<(SeverityDto, String, Option<String>, String)> {
    st.validation
        .iter()
        .map(|i| {
            (
                i.severity,
                i.code.clone(),
                i.object_id.clone(),
                i.fix.clone(),
            )
        })
        .collect()
}

fn has(st: &WorkspaceStateDto, code: &str, obj: Option<&str>) -> bool {
    st.validation
        .iter()
        .any(|i| i.code == code && i.object_id.as_deref() == obj)
}

#[test]
fn an_empty_project_only_lacks_a_drawing() {
    let root = tmp("empty");
    let ws = ProjectWorkspace::create(&root.join("E.cablepath")).unwrap();
    let st = ws.state().unwrap();
    assert_eq!(
        issues(&st),
        vec![(
            SeverityDto::Info,
            "DRAWING_MISSING".into(),
            None,
            "open_drawing".into()
        )]
    );
}

#[test]
fn validation_follows_the_project_data_and_its_fixes() {
    let root = tmp("data");
    let (_project, mut ws) = build(&root);
    let st = ws.state().unwrap();
    // Every issue has a description, an affected object kind, a suggested
    // action and a fix; errors come first, then warnings, then info.
    assert!(st.validation.iter().all(|i| !i.message.is_empty()
        && !i.action.is_empty()
        && !i.object_kind.is_empty()
        && !i.fix.is_empty()));
    let ranks: Vec<u8> = st
        .validation
        .iter()
        .map(|i| match i.severity {
            SeverityDto::Error => 0,
            SeverityDto::Warning => 1,
            SeverityDto::Info => 2,
        })
        .collect();
    let mut sorted = ranks.clone();
    sorted.sort();
    assert_eq!(ranks, sorted);
    // The synthetic drawing declares millimetres: scale from the header.
    assert!(
        has(&st, "SCALE_FROM_HEADER", Some("venue.dxf")),
        "{:#?}",
        issues(&st)
    );
    assert!(!has(&st, "DRAWING_UNCALIBRATED", Some("venue.dxf")));
    // Three traced cables without a type; the sheet line is not traced.
    for id in ["C-001", "C-002", "C-003"] {
        assert!(has(&st, "CABLE_TYPE_MISSING", Some(id)), "{id}");
        assert!(!has(&st, "STANDARD_LENGTHS_MISSING", Some(id)), "{id}");
        // One issue per cause: not repeated as an unresolved assignment.
        assert!(
            !st.validation
                .iter()
                .any(|i| i.code == "UNRESOLVED_ASSIGNMENT" && i.object_id.as_deref() == Some(id)),
            "{id}"
        );
    }
    let line = st
        .validation
        .iter()
        .find(|i| i.code == "SHEET_ITEM_NO_ROUTE")
        .unwrap();
    assert_eq!(line.object_id.as_deref(), Some("SHEET-9"));
    assert_eq!(line.fix, "trace_line");
    assert_eq!(line.severity, SeverityDto::Warning);
    // Assigning a type clears those issues; the cables are now resolved.
    let st = ws
        .set_cable_type_many(&ids(&["C-001", "C-002", "C-003"]), Some("XLR3"))
        .unwrap();
    assert!(
        !st.validation.iter().any(|i| i.code == "CABLE_TYPE_MISSING"),
        "{:#?}",
        issues(&st)
    );
    assert!(
        !st.validation
            .iter()
            .any(|i| i.severity == SeverityDto::Error),
        "{:#?}",
        issues(&st)
    );
    // A manual edit, then the sheet changes under it: the edit is stale.
    ws.edit_sheet_value("SHEET-9", "to", "MON-09").unwrap();
    assert!(!has(
        &ws.state().unwrap(),
        "SHEET_EDIT_STALE",
        Some("SHEET-9")
    ));
    let sheet = root.join("originals").join("pull2.csv");
    std::fs::write(&sheet, "Câble;De;À\nSHEET-9;RACK-01;SPK-R\n").unwrap();
    ws.preview_pullsheet(&sheet, None).unwrap();
    let st = ws.apply_pullsheet().unwrap();
    let stale = st
        .validation
        .iter()
        .find(|i| i.code == "SHEET_EDIT_STALE")
        .unwrap_or_else(|| panic!("{:#?}", issues(&st)));
    assert_eq!(stale.object_id.as_deref(), Some("SHEET-9"));
    assert!(
        stale.message.contains("SPK-L") && stale.message.contains("SPK-R"),
        "{}",
        stale.message
    );
}
