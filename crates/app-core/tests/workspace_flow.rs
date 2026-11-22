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
    ws.set_route_cable_type("C-002", Some("XLR3")).unwrap();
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

// --- Pull sheet and CRITIC DT-022 regressions ---

const SHEET: &str = "N° câble;Départ;Arrivée;Type;Longueur;Notes\r\n\
SPK-L-01;RACK-01;SPK-L;xlr3;45';gauche\r\n\
PJ-01;RACK-01;PJ-01;SDI;;\r\n\
MON-09;RACK-01;MON-09;HDMI 2.1;;pas sur le plan\r\n";

fn sheet_file(root: &Path, text: &str) -> PathBuf {
    let p = root.join("originals").join("pull.csv");
    std::fs::write(&p, text).unwrap();
    p
}

#[test]
fn pull_sheet_lines_are_traced_in_place_and_untraced_ones_stay_unresolved() {
    let root = tmp("sheet");
    let (project, mut ws) = build(&root);
    let sheet = sheet_file(&root, SHEET);
    let pre = ws.preview_pullsheet(&sheet, None).unwrap();
    assert_eq!(pre.delimiter, ";");
    assert_eq!(pre.row_count, 3);
    assert_eq!(pre.added, ["SPK-L-01", "PJ-01", "MON-09"]);
    // The drawing's C-001..C-003 are not on the sheet: kept, and said so.
    assert_eq!(pre.traced_not_in_sheet, ["C-001", "C-002", "C-003"]);
    let st = ws.apply_pullsheet().unwrap();
    assert_eq!(st.planned_count, 3);
    assert_eq!(st.untraced_count, 3);
    // Trace one sheet line: it keeps the sheet id, notes, and the type
    // (exact family, case ignored).
    let picks = vec![snap(&ws, "RACK-01"), snap(&ws, "SPK-L")];
    let st = ws.trace_planned("SPK-L-01", &picks).unwrap();
    let list = &st.cable_list;
    let ids: Vec<_> = list.routes.iter().map(|r| r.route_id.as_str()).collect();
    assert_eq!(
        ids,
        ["SPK-L-01", "PJ-01", "MON-09", "C-001", "C-002", "C-003"]
    );
    let l = &list.routes[0];
    assert!(l.traced);
    assert_eq!(l.cable_type.as_deref(), Some("XLR3"));
    assert_eq!(l.notes, "gauche");
    assert_eq!(l.sheet_length.as_deref(), Some("45'"));
    assert!(list.results[0].resolved);
    // The sheet's 45' is evidence only: the length is the traced one.
    assert_ne!(list.results[0].required_length_um, Some(45 * FT));
    // Untraced lines: unresolved, empty length, with the reason.
    assert!(!list.routes[1].traced);
    assert!(!list.results[1].resolved);
    assert_eq!(list.results[1].required_length_um, None);
    assert_eq!(list.results[1].findings[0].code, "ROUTE_NOT_TRACED");
    // "HDMI 2.1" is not an inventory family: no loose match, left untraced.
    assert_eq!(st.untraced_count, 2);
    // Survives reopening; exports carry every line.
    drop(ws);
    let ws = ProjectWorkspace::open(&project).unwrap();
    assert_eq!(ws.state().unwrap().cable_list, *list);
    let e = ws
        .export(ExportFormatDto::Csv, "2026-11-20T16:00:00Z")
        .unwrap();
    assert_eq!(e.route_count, 6);
    assert_eq!(e.unresolved_count, 2);
}

#[test]
fn a_real_drawing_cable_without_a_type_has_no_stock_until_one_is_picked() {
    let root = tmp("no-type");
    let (_project, mut ws) = build(&root);
    let st = ws.set_route_cable_type("C-002", None).unwrap();
    let r = &st.cable_list.results[1];
    assert!(!r.resolved);
    assert_eq!(r.stock, StockSelectionDto::Unresolved);
    assert!(r.findings.iter().any(|f| f.code == "STOCK_CATALOG_MISSING"));
    // The measured and required lengths are still shown (they are real).
    assert!(r.required_length_um.is_some());
}

#[test]
fn a_sheet_type_missing_from_the_inventory_is_left_for_the_operator() {
    let root = tmp("sheet-type");
    let (_project, mut ws) = build(&root);
    ws.preview_pullsheet(&sheet_file(&root, SHEET), None)
        .unwrap();
    ws.apply_pullsheet().unwrap();
    let picks = vec![snap(&ws, "RACK-01"), snap(&ws, "SPK-R")];
    let st = ws.trace_planned("MON-09", &picks).unwrap();
    let line = st
        .cable_list
        .routes
        .iter()
        .find(|r| r.route_id == "MON-09")
        .unwrap();
    assert_eq!(line.cable_type, None);
    assert!(
        st.notices.iter().any(|n| n.contains("HDMI 2.1")),
        "{:?}",
        st.notices
    );
}

#[test]
fn a_changed_sheet_file_between_preview_and_apply_is_refused() {
    let root = tmp("sheet-race");
    let (_project, mut ws) = build(&root);
    let p = sheet_file(&root, SHEET);
    ws.preview_pullsheet(&p, None).unwrap();
    std::fs::write(&p, SHEET.replace("gauche", "droite")).unwrap();
    assert!(ws.apply_pullsheet().is_err());
    assert_eq!(ws.state().unwrap().planned_count, 0);
}

#[test]
fn exports_include_routes_that_could_not_be_restored() {
    let root = tmp("unrestored-export");
    let (project, ws) = build(&root);
    drop(ws);
    // Make the registered drawing copy unreadable as a DXF.
    let originals = project.join("sources").join("originals");
    for e in std::fs::read_dir(&originals).unwrap() {
        for f in std::fs::read_dir(e.unwrap().path()).unwrap() {
            let p = f.unwrap().path();
            if p.extension().is_some_and(|x| x == "dxf") {
                std::fs::remove_file(&p).unwrap();
            }
        }
    }
    let ws = ProjectWorkspace::open(&project).unwrap();
    let st = ws.state().unwrap();
    assert_eq!(st.unrestored.len(), 3);
    assert_eq!(st.cable_list.routes.len(), 3);
    assert!(
        st.cable_list
            .results
            .iter()
            .all(|r| r.findings[0].code == "ROUTE_NOT_RESTORED")
    );
    let e = ws
        .export(ExportFormatDto::Csv, "2026-11-20T16:00:00Z")
        .unwrap();
    assert_eq!((e.route_count, e.unresolved_count), (3, 3));
}

#[test]
fn a_deleted_last_id_is_never_reused_even_after_reopening() {
    let root = tmp("ids2");
    let (project, mut ws) = build(&root);
    ws.remove_route("C-003").unwrap();
    drop(ws);
    let mut ws = ProjectWorkspace::open(&project).unwrap();
    let picks = vec![snap(&ws, "RACK-01"), snap(&ws, "PJ-01")];
    let st = ws.trace(&picks).unwrap();
    let ids: Vec<_> = st
        .cable_list
        .routes
        .iter()
        .map(|r| r.route_id.clone())
        .collect();
    assert_eq!(ids, ["C-001", "C-002", "C-004"]);
}

#[test]
fn a_removed_then_re_added_slack_policy_gets_a_new_revision() {
    let root = tmp("slack-rev");
    let (project, mut ws) = build(&root);
    // build() set the default policy once: revision 1.
    ws.remove_slack(None).unwrap();
    let mut again = slack(None);
    again.percent_bp = 800;
    assert_eq!(ws.set_slack(&again).unwrap().revision, 2);
    ws.remove_slack(None).unwrap();
    drop(ws);
    let mut ws = ProjectWorkspace::open(&project).unwrap();
    assert_eq!(ws.set_slack(&slack(None)).unwrap().revision, 3);
}
