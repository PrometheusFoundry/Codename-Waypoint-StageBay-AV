//! Takeoff manager bulk actions (spec §10, stage 10a) on SYNTHETIC files:
//! one cable type on many cables in one save (all or nothing), and an
//! export of the selected cables only.

use cablepath_app_core::{AppError, ProjectWorkspace};
use cablepath_app_dto::ExportFormatDto;
use std::path::{Path, PathBuf};

const DXF: &[u8] = include_bytes!("../../../fixtures/synthetic/dxf/synthetic-venue-mm-r2018.dxf");
const INVENTORY: &[u8] = include_bytes!("../../inventory/tests/fixtures/synthetic-inventory.csv");

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-bulk-{}-{}-{name}",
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

fn types(ws: &ProjectWorkspace) -> Vec<(String, Option<String>)> {
    ws.state()
        .unwrap()
        .cable_list
        .routes
        .into_iter()
        .map(|r| (r.route_id, r.cable_type))
        .collect()
}

#[test]
fn one_type_is_assigned_to_every_selected_cable_and_saved() {
    let root = tmp("assign");
    let (project, mut ws) = build(&root);
    let st = ws
        .set_cable_type_many(&ids(&["C-001", "C-003"]), Some("xlr3"))
        .unwrap();
    let got: Vec<_> = st
        .cable_list
        .routes
        .iter()
        .map(|r| (r.route_id.as_str(), r.cable_type.as_deref()))
        .collect();
    // The canonical family name is stored; C-002 is untouched.
    assert!(got.contains(&("C-001", Some("XLR3"))), "{got:?}");
    assert!(got.contains(&("C-003", Some("XLR3"))), "{got:?}");
    assert!(got.contains(&("C-002", None)), "{got:?}");
    // The total of both is now computed by the core (stock chosen).
    let resolved: Vec<_> = st
        .cable_list
        .results
        .iter()
        .filter(|r| r.resolved)
        .map(|r| r.route_id.as_str())
        .collect();
    assert_eq!(resolved, ["C-001", "C-003"]);
    // Saved: the same after reopening. Clearing works the same way.
    drop(ws);
    let mut ws = ProjectWorkspace::open(&project).unwrap();
    assert!(types(&ws).contains(&("C-003".into(), Some("XLR3".into()))));
    ws.set_cable_type_many(&ids(&["C-001", "C-003"]), None)
        .unwrap();
    assert!(
        types(&ws)
            .iter()
            .all(|(id, t)| id == "SHEET-9" || t.is_none())
    );
}

#[test]
fn a_refused_bulk_assignment_changes_nothing() {
    let root = tmp("refuse");
    let (project, mut ws) = build(&root);
    let before = ws.state().unwrap();
    // An untraced pull sheet line in the selection: named, nothing assigned.
    let e = ws
        .set_cable_type_many(&ids(&["C-001", "SHEET-9"]), Some("XLR3"))
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("SHEET-9") && e.contains("sans parcours tracé"),
        "{e}"
    );
    // Unknown id, unknown type, empty selection.
    assert!(matches!(
        ws.set_cable_type_many(&ids(&["C-001", "C-404"]), Some("XLR3")),
        Err(AppError::UnknownRoute(id)) if id == "C-404"
    ));
    assert!(matches!(
        ws.set_cable_type_many(&ids(&["C-001", "C-002"]), Some("NOPE")),
        Err(AppError::Inventory(_))
    ));
    assert!(ws.set_cable_type_many(&[], Some("XLR3")).is_err());
    assert_eq!(ws.state().unwrap(), before);
    drop(ws);
    assert_eq!(
        ProjectWorkspace::open(&project)
            .unwrap()
            .state()
            .unwrap()
            .cable_list,
        before.cable_list
    );
}

#[test]
fn the_selection_is_exported_alone_in_list_order() {
    let root = tmp("export");
    let (project, mut ws) = build(&root);
    ws.set_cable_type_many(&ids(&["C-001", "C-002", "C-003"]), Some("XLR3"))
        .unwrap();
    let at = "2026-11-30T10:00:00-05:00";
    // Given out of order, with an untraced line: list order, totals for
    // these cables only, the untraced line unresolved and empty.
    let x = ws
        .export_selection(
            ExportFormatDto::Csv,
            at,
            &ids(&["C-003", "SHEET-9", "C-001"]),
        )
        .unwrap();
    assert_eq!((x.route_count, x.unresolved_count), (3, 1));
    let name = Path::new(&x.path)
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert!(
        name.starts_with("Bulk-takeoff-selection-20261130100000"),
        "{name}"
    );
    assert!(Path::new(&x.path).starts_with(project.join("exports")));
    let csv = std::fs::read_to_string(&x.path).unwrap();
    let pos = |id: &str| {
        csv.find(&format!("\n{id},"))
            .unwrap_or_else(|| panic!("{id}: {csv}"))
    };
    assert!(
        pos("SHEET-9") < pos("C-001") && pos("C-001") < pos("C-003"),
        "{csv}"
    );
    assert!(!csv.contains("\nC-002,"), "{csv}");
    // The whole-project export is unchanged and separate.
    let all = ws.export(ExportFormatDto::Csv, at).unwrap();
    assert_eq!(all.route_count, 4);
    for f in [ExportFormatDto::Xlsx, ExportFormatDto::Pdf] {
        assert_eq!(
            ws.export_selection(f, at, &ids(&["C-002"]))
                .unwrap()
                .route_count,
            1
        );
    }
    // Empty or unknown selection: refused, nothing written.
    let n = std::fs::read_dir(project.join("exports")).unwrap().count();
    assert!(ws.export_selection(ExportFormatDto::Csv, at, &[]).is_err());
    let e = ws
        .export_selection(ExportFormatDto::Csv, at, &ids(&["C-001", "C-404"]))
        .unwrap_err()
        .to_string();
    assert!(e.contains("C-404"), "{e}");
    assert_eq!(
        std::fs::read_dir(project.join("exports")).unwrap().count(),
        n
    );
}

#[test]
fn labels_are_written_as_a_pdf_for_all_or_the_selection() {
    let root = tmp("labels");
    let (project, ws) = build(&root);
    let at = "2026-11-30T10:00:00-05:00";
    let all = ws.export_labels(at, &[], "avery-5160", 2, 0).unwrap();
    assert_eq!(all.route_count, 4);
    let name = Path::new(&all.path)
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert!(
        name.contains("-etiquettes-") && name.ends_with(".pdf"),
        "{name}"
    );
    let pdf = std::fs::read(&all.path).unwrap();
    assert!(pdf.starts_with(b"%PDF-1.4"));
    let text = String::from_utf8_lossy(&pdf);
    assert!(text.contains("(C-001)"), "{text}");
    // Selection only: the other cable is not on the page.
    let one = ws
        .export_labels(at, &ids(&["C-002"]), "avery-5163", 1, 3)
        .unwrap();
    assert_eq!(one.route_count, 1);
    let t = String::from_utf8_lossy(&std::fs::read(&one.path).unwrap()).into_owned();
    assert!(t.contains("(C-002)") && !t.contains("(C-001)"), "{t}");
    // Refused, nothing written: unknown sheet, zero copies, unknown cable.
    let n = std::fs::read_dir(project.join("exports")).unwrap().count();
    assert!(ws.export_labels(at, &[], "avery-0", 1, 0).is_err());
    assert!(ws.export_labels(at, &[], "avery-5160", 0, 0).is_err());
    assert!(
        ws.export_labels(at, &ids(&["C-404"]), "avery-5160", 1, 0)
            .is_err()
    );
    assert_eq!(
        std::fs::read_dir(project.join("exports")).unwrap().count(),
        n
    );
}

#[test]
fn signal_flow_findings_use_measured_lengths_and_entered_limits() {
    use cablepath_app_dto::{SignalDeviceDto, SignalFlowDto, SignalLimitDto, SignalLinkDto};
    let root = tmp("signal");
    let (_project, mut ws) = build(&root);
    let st = ws
        .set_cable_type_many(&ids(&["C-001"]), Some("xlr3"))
        .unwrap();
    let traced: Vec<(String, i64)> = st
        .cable_list
        .routes
        .iter()
        .zip(&st.cable_list.results)
        .filter(|(r, res)| r.traced && res.resolved)
        .filter_map(|(r, res)| res.required_length_um.map(|l| (r.route_id.clone(), l)))
        .collect();
    assert!(!traced.is_empty(), "fixture has measured cables");
    let (id, len) = traced[0].clone();
    let dev = |i: &str| SignalDeviceDto {
        id: i.into(),
        name: i.into(),
    };
    let link = |c: &str, to: &str| SignalLinkDto {
        cable_id: c.into(),
        from: "a".into(),
        to: to.into(),
        signal: "X".into(),
    };
    let flow = SignalFlowDto {
        devices: vec![dev("a"), dev("b")],
        links: vec![link(&id, "b"), link("SHEET-9", "b"), link(&id, "ghost")],
        limits: vec![SignalLimitDto {
            signal: "X".into(),
            max_um: len - 1,
        }],
    };
    // the duplicate cable id is refused whole and nothing is kept
    assert!(ws.set_signal_flow(&flow).is_err());
    assert!(ws.state().unwrap().signal_flow.links.is_empty());
    let flow = SignalFlowDto {
        links: vec![link(&id, "b"), link("SHEET-9", "b")],
        ..flow
    };
    let st = ws.set_signal_flow(&flow).unwrap();
    let codes: Vec<&str> = st.validation.iter().map(|i| i.code.as_str()).collect();
    assert!(codes.contains(&"SIGNAL_OVER_LIMIT"), "{codes:?}");
    assert!(
        codes.contains(&"SIGNAL_UNMEASURED"),
        "untraced sheet line is never guessed: {codes:?}"
    );
    // raise the limit to exactly the length: no over-limit finding
    let ok = SignalFlowDto {
        limits: vec![SignalLimitDto {
            signal: "X".into(),
            max_um: len,
        }],
        ..flow
    };
    let st = ws.set_signal_flow(&ok).unwrap();
    assert!(!st.validation.iter().any(|i| i.code == "SIGNAL_OVER_LIMIT"));
    // reopening keeps it
    drop(ws);
    let ws = ProjectWorkspace::open(&_project).unwrap();
    assert_eq!(ws.state().unwrap().signal_flow, ok);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn the_run_of_show_is_saved_whole_and_reopens() {
    use cablepath_app_dto::{ShowCueDto, ShowDto};
    let root = tmp("show");
    let (project, mut ws) = build(&root);
    assert!(ws.state().unwrap().show.cues.is_empty());
    let cue = |n: &str, ms: i64| ShowCueDto {
        name: n.into(),
        duration_ms: ms,
    };
    let show = ShowDto {
        cues: vec![cue("Message", 1_800_000), cue("Marker", 0)],
    };
    assert_eq!(ws.set_show(&show).unwrap().show, show);
    // a refused list (blank name) changes nothing
    assert!(
        ws.set_show(&ShowDto {
            cues: vec![cue(" ", 5)]
        })
        .is_err()
    );
    assert_eq!(ws.state().unwrap().show, show);
    drop(ws);
    let ws = ProjectWorkspace::open(&project).unwrap();
    assert_eq!(ws.state().unwrap().show, show);
    let _ = std::fs::remove_dir_all(root);
}
