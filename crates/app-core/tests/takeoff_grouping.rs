//! Takeoff grouping (spec §10, stage 10b) on SYNTHETIC files: the cable
//! list grouped by type, De, À and status, with totals from the core.

use cablepath_app_core::ProjectWorkspace;
use cablepath_app_dto::{TakeoffGroupDto, WorkspaceStateDto};
use std::path::{Path, PathBuf};

const DXF: &[u8] = include_bytes!("../../../fixtures/synthetic/dxf/synthetic-venue-mm-r2018.dxf");
const INVENTORY: &[u8] = include_bytes!("../../inventory/tests/fixtures/synthetic-inventory.csv");

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-group-{}-{}-{name}",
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

fn groups<'a>(st: &'a WorkspaceStateDto, by: &str) -> Vec<&'a TakeoffGroupDto> {
    st.takeoff_groups.iter().filter(|g| g.by == by).collect()
}

fn keys_and_ids(gs: &[&TakeoffGroupDto]) -> Vec<(Option<String>, Vec<String>)> {
    gs.iter()
        .map(|g| (g.key.clone(), g.route_ids.clone()))
        .collect()
}

#[test]
fn the_takeoff_is_grouped_by_type_endpoints_and_status_with_core_totals() {
    let root = tmp("groups");
    let (_project, mut ws) = build(&root);
    let st = ws
        .set_cable_type_many(&ids(&["C-001", "C-003"]), Some("XLR3"))
        .unwrap();
    let all: Vec<String> = st
        .cable_list
        .routes
        .iter()
        .map(|r| r.route_id.clone())
        .collect();
    // Every grouping holds each line of the cable list exactly once.
    for by in ["type", "from", "to", "status"] {
        let mut seen: Vec<String> = groups(&st, by)
            .iter()
            .flat_map(|g| g.route_ids.clone())
            .collect();
        seen.sort();
        let mut want = all.clone();
        want.sort();
        assert_eq!(seen, want, "{by}");
    }
    // Type: the value groups first, lines without a type last, list order inside.
    assert_eq!(
        keys_and_ids(&groups(&st, "type")),
        vec![
            (Some("XLR3".to_string()), ids(&["C-001", "C-003"])),
            (None, ids(&["SHEET-9", "C-002"])),
        ]
    );
    // Status: unresolved, untraced, resolved.
    assert_eq!(
        keys_and_ids(&groups(&st, "status")),
        vec![
            (Some("unresolved".to_string()), ids(&["C-002"])),
            (Some("untraced".to_string()), ids(&["SHEET-9"])),
            (Some("resolved".to_string()), ids(&["C-001", "C-003"])),
        ]
    );
    // From: every line starts at RACK-01 (the sheet line too).
    assert_eq!(
        keys_and_ids(&groups(&st, "from")),
        vec![(Some("RACK-01".to_string()), all.clone())]
    );
    // Group totals are the core's, for the group's cables only.
    let req = |id: &str| {
        st.cable_list
            .results
            .iter()
            .find(|r| r.route_id == id)
            .and_then(|r| r.required_length_um)
            .unwrap()
    };
    let xlr = groups(&st, "type")[0];
    assert_eq!(xlr.summary.route_count, 2);
    assert_eq!(xlr.summary.resolved_count, 2);
    assert_eq!(
        xlr.summary.total_required_resolved_um,
        Some(req("C-001") + req("C-003"))
    );
    assert!(!xlr.summary.stock.is_empty());
    let none = groups(&st, "type")[1];
    assert_eq!(none.summary.resolved_count, 0);
    assert_eq!(
        none.summary.unresolved_route_ids,
        ids(&["SHEET-9", "C-002"])
    );
    // A route change updates the groups at once: clear C-003's type.
    let st = ws.set_cable_type_many(&ids(&["C-003"]), None).unwrap();
    assert_eq!(
        keys_and_ids(&groups(&st, "type")),
        vec![
            (Some("XLR3".to_string()), ids(&["C-001"])),
            (None, ids(&["SHEET-9", "C-002", "C-003"])),
        ]
    );
}
