//! The core flow end to end on SYNTHETIC files: create a project, import a
//! drawing, trace cables, apply an inventory, set slack, close, reopen, and
//! export CSV / XLSX / PDF. Nothing here is client data.

use cablepath_app_core::{AppError, ProjectWorkspace};
use cablepath_app_dto::{ExportFormatDto, SlackPolicyInputDto, StockSelectionDto};
use cablepath_inventory::UM_PER_FOOT as FT;
use std::path::{Path, PathBuf};

const DXF: &[u8] = include_bytes!("../../../fixtures/synthetic/dxf/synthetic-venue-mm-r2018.dxf");
const INVENTORY: &[u8] = include_bytes!("../../inventory/tests/fixtures/synthetic-inventory.csv");

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-flow-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Originals live outside the project folder, like on a real PC.
fn originals(root: &Path) -> (PathBuf, PathBuf) {
    let dir = root.join("originals");
    std::fs::create_dir_all(&dir).unwrap();
    let dxf = dir.join("venue.dxf");
    let csv = dir.join("ProductList.csv");
    std::fs::write(&dxf, DXF).unwrap();
    std::fs::write(&csv, INVENTORY).unwrap();
    (dxf, csv)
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

fn slack(family: Option<&str>) -> SlackPolicyInputDto {
    SlackPolicyInputDto {
        family: family.map(str::to_string),
        percent_bp: 1_000,
        min_um: 3 * FT,
        max_um: 15 * FT,
        approved_by: Some("TD".into()),
        approved_date: Some("2026-11-20".into()),
    }
}

/// Builds the project used by several tests: 3 cables, inventory, slack.
fn build(root: &Path) -> (PathBuf, ProjectWorkspace) {
    let (dxf, csv) = originals(root);
    let project = root.join("Salle 710.cablepath");
    let mut ws = ProjectWorkspace::create(&project).unwrap();
    ws.import_drawing(&dxf, true).unwrap();
    for to in ["SPK-L", "SPK-R", "PJ-01"] {
        let picks = vec![snap(&ws, "RACK-01"), snap(&ws, to)];
        ws.trace(&picks).unwrap();
    }
    ws.preview_inventory(&csv).unwrap();
    ws.apply_inventory().unwrap();
    ws.set_route_cable_type("C-001", Some("XLR3")).unwrap();
    ws.set_route_cable_type("C-003", Some("SDI")).unwrap();
    ws.set_route_notes("C-003", "via passerelle nord").unwrap();
    ws.set_slack(&slack(None)).unwrap();
    (project, ws)
}

#[test]
fn the_whole_flow_survives_closing_and_reopening() {
    let root = tmp("reopen");
    let (project, ws) = build(&root);
    let before = ws.state().unwrap();
    drop(ws);
    let ws = ProjectWorkspace::open(&project).unwrap();
    let after = ws.state().unwrap();
    assert!(after.notices.is_empty(), "{:?}", after.notices);
    assert!(after.unrestored.is_empty());
    assert_eq!(
        before.plan.as_ref().unwrap().snapshot,
        after.plan.as_ref().unwrap().snapshot
    );
    assert_eq!(before.slack, after.slack);
    assert_eq!(before.inventory, after.inventory);
    let s = &after.plan.unwrap().snapshot;
    assert_eq!(s.routes.len(), 3);
    assert_eq!(s.routes[2].notes, "via passerelle nord");
    assert_eq!(s.routes[2].cable_type.as_deref(), Some("SDI"));
    // C-001: 40 m XLR3 + 10 % capped at 15' -> longer than 100': joined.
    assert!(matches!(
        s.results[0].stock,
        StockSelectionDto::Joined { .. }
    ));
    // C-003: 7 m + min 3' slack on SDI.
    assert_eq!(s.results[2].required_length_um, Some(7_000_000 + 3 * FT));
    assert!(s.results.iter().all(|r| r.resolved));
}

#[test]
fn the_original_files_can_change_without_changing_the_project() {
    let root = tmp("orig");
    let (project, ws) = build(&root);
    let before = ws.state().unwrap().plan.unwrap().snapshot;
    drop(ws);
    // The user edits their own files afterwards: the project kept copies.
    std::fs::write(root.join("originals/venue.dxf"), b"garbage").unwrap();
    std::fs::write(root.join("originals/ProductList.csv"), b"x").unwrap();
    let ws = ProjectWorkspace::open(&project).unwrap();
    assert_eq!(ws.state().unwrap().plan.unwrap().snapshot, before);
}

#[test]
fn a_tampered_registered_copy_is_reported_and_routes_are_kept() {
    let root = tmp("tamper");
    let (project, ws) = build(&root);
    drop(ws);
    // Break the project's own read-only copy of the drawing.
    let originals = project.join("sources").join("originals");
    let mut dxf_copy = None;
    for e in std::fs::read_dir(&originals).unwrap() {
        for f in std::fs::read_dir(e.unwrap().path()).unwrap() {
            let p = f.unwrap().path();
            if p.extension().is_some_and(|x| x == "dxf") {
                dxf_copy = Some(p);
            }
        }
    }
    let dxf_copy = dxf_copy.expect("registered copy of the drawing");
    let mut perms = std::fs::metadata(&dxf_copy).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    perms.set_readonly(false);
    std::fs::set_permissions(&dxf_copy, perms).unwrap();
    std::fs::write(&dxf_copy, b"tampered").unwrap();
    let mut ws = ProjectWorkspace::open(&project).unwrap();
    let st = ws.state().unwrap();
    assert!(st.plan.is_none());
    assert_eq!(st.notices.len(), 1, "{:?}", st.notices);
    assert_eq!(st.unrestored.len(), 3, "routes are kept, never dropped");
    // Re-importing the same drawing repairs the copy and brings every
    // route back.
    let st = ws
        .import_drawing(&root.join("originals/venue.dxf"), true)
        .unwrap();
    assert!(st.unrestored.is_empty());
    assert_eq!(st.plan.unwrap().snapshot.routes.len(), 3);
}

#[test]
fn new_ids_never_reuse_an_unrestored_route_id() {
    let root = tmp("ids");
    let (project, mut ws) = build(&root);
    ws.remove_route("C-002").unwrap();
    let picks = vec![snap(&ws, "RACK-01"), snap(&ws, "SPK-R")];
    let st = ws.trace(&picks).unwrap();
    let ids: Vec<_> = st
        .plan
        .unwrap()
        .snapshot
        .routes
        .into_iter()
        .map(|r| r.route_id)
        .collect();
    assert_eq!(ids, ["C-001", "C-003", "C-004"]);
    drop(ws);
    let ws = ProjectWorkspace::open(&project).unwrap();
    assert_eq!(ws.state().unwrap().plan.unwrap().snapshot.routes.len(), 3);
}

#[test]
fn exports_are_written_in_the_project_and_never_overwrite() {
    let root = tmp("export");
    let (project, ws) = build(&root);
    let at = "2026-11-20T15:04:05-05:00";
    for (f, magic) in [
        (ExportFormatDto::Csv, &b"\xEF\xBB\xBF"[..]),
        (ExportFormatDto::Xlsx, &b"PK"[..]),
        (ExportFormatDto::Pdf, &b"%PDF-1.4"[..]),
    ] {
        let a = ws.export(f, at).unwrap();
        let b = ws.export(f, at).unwrap();
        assert_ne!(a.path, b.path, "a second export never overwrites the first");
        let bytes = std::fs::read(&a.path).unwrap();
        assert!(bytes.starts_with(magic), "{}", a.path);
        assert_eq!(bytes, std::fs::read(&b.path).unwrap());
        assert!(Path::new(&a.path).starts_with(project.join("exports")));
        assert_eq!(a.route_count, 3);
        assert_eq!(a.unresolved_count, 0);
    }
    let csv = std::fs::read_to_string(
        std::fs::read_dir(project.join("exports"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| p.extension().is_some_and(|x| x == "csv"))
            .unwrap(),
    )
    .unwrap();
    assert!(csv.contains("C-003,RACK-01,PJ-01,SDI,BNC,"), "{csv}");
    assert!(csv.contains("STOCK_JOINED"), "{csv}");
}

#[test]
fn errors_change_nothing() {
    let root = tmp("err");
    let (project, mut ws) = build(&root);
    let before = ws.state().unwrap();
    assert!(matches!(
        ws.set_route_cable_type("C-001", Some("NOPE")),
        Err(AppError::Inventory(_))
    ));
    assert!(ws.set_route_notes("C-404", "x").is_err());
    assert!(ws.trace(&["nope".to_string()]).is_err());
    assert!(ws.export(ExportFormatDto::Csv, "not a date").is_err());
    assert_eq!(ws.state().unwrap(), before);
    drop(ws);
    assert_eq!(
        ProjectWorkspace::open(&project)
            .unwrap()
            .state()
            .unwrap()
            .plan
            .unwrap()
            .snapshot,
        before.plan.unwrap().snapshot
    );
}

#[test]
fn a_project_with_no_drawing_explains_what_to_do() {
    let root = tmp("empty");
    let mut ws = ProjectWorkspace::create(&root.join("Vide.cablepath")).unwrap();
    assert!(ws.trace(&["x".to_string()]).is_err());
    let e = ws
        .export(ExportFormatDto::Pdf, "2026-11-20T10:00:00Z")
        .unwrap_err();
    assert!(e.to_string().contains("importez un plan"), "{e}");
}
