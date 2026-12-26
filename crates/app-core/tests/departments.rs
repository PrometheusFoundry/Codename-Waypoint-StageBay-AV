//! Cable path departments (ADR-0012) on SYNTHETIC files: assigned per
//! cable (all or nothing), saved, grouped, exported; colour and visibility
//! never change a length.

use cablepath_app_core::{AppError, ProjectWorkspace};
use cablepath_app_dto::ExportFormatDto;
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

fn dept_of(ws: &ProjectWorkspace) -> Vec<(String, Option<String>)> {
    ws.state()
        .unwrap()
        .cable_list
        .routes
        .into_iter()
        .map(|r| (r.route_id, r.department))
        .collect()
}

#[test]
fn four_departments_exist_and_new_cables_take_the_chosen_one() {
    let root = tmp("seed");
    let (_project, mut ws) = build(&root);
    let st = ws.state().unwrap();
    let keys: Vec<_> = st.departments.iter().map(|d| d.key.as_str()).collect();
    assert_eq!(keys, ["electrical", "audio", "video", "lighting"]);
    assert!(st.departments.iter().all(|d| d.visible));
    // The three cables traced before a department was chosen have none.
    assert!(dept_of(&ws).iter().all(|(_, d)| d.is_none()));
    let picks = vec![snap(&ws, "RACK-01"), snap(&ws, "SPK-R")];
    let st = ws.trace_in(&picks, Some("video")).unwrap();
    let last = st
        .cable_list
        .routes
        .iter()
        .find(|r| r.department.as_deref() == Some("video"));
    assert!(last.is_some());
    // An unknown department is refused and nothing is traced.
    let before = ws.state().unwrap().cable_list.routes.len();
    assert!(matches!(
        ws.trace_in(&picks, Some("pyro")),
        Err(AppError::Inventory(_))
    ));
    assert_eq!(ws.state().unwrap().cable_list.routes.len(), before);
}

#[test]
fn assignment_is_all_or_nothing_and_survives_reopening() {
    let root = tmp("assign");
    let (project, mut ws) = build(&root);
    let st = ws
        .set_department_many(&ids(&["C-001", "C-003"]), Some("audio"))
        .unwrap();
    let got: Vec<_> = st
        .cable_list
        .routes
        .iter()
        .map(|r| (r.route_id.as_str(), r.department.as_deref()))
        .collect();
    assert!(got.contains(&("C-001", Some("audio"))), "{got:?}");
    assert!(got.contains(&("C-002", None)), "{got:?}");
    assert!(got.contains(&("C-003", Some("audio"))), "{got:?}");
    // One unknown cable, or an unknown department, changes nothing.
    assert!(
        ws.set_department_many(&ids(&["C-002", "C-404"]), Some("video"))
            .is_err()
    );
    assert!(
        ws.set_department_many(&ids(&["C-002"]), Some("pyro"))
            .is_err()
    );
    assert!(ws.set_department_many(&[], Some("video")).is_err());
    assert_eq!(dept_of(&ws).iter().filter(|(_, d)| d.is_some()).count(), 2);
    drop(ws);
    let mut ws = ProjectWorkspace::open(&project).unwrap();
    assert_eq!(
        dept_of(&ws)
            .iter()
            .filter(|(_, d)| d.as_deref() == Some("audio"))
            .count(),
        2
    );
    // Clearing works.
    ws.set_department_many(&ids(&["C-001"]), None).unwrap();
    assert_eq!(dept_of(&ws).iter().filter(|(_, d)| d.is_some()).count(), 1);
}

#[test]
fn styling_a_department_never_changes_a_length_and_names_are_unique() {
    let root = tmp("style");
    let (project, mut ws) = build(&root);
    ws.set_department_many(&ids(&["C-001", "C-002"]), Some("lighting"))
        .unwrap();
    // Everything the core measured and totalled, as text.
    let lengths = |ws: &ProjectWorkspace| {
        let st = ws.state().unwrap();
        format!("{:?}|{:?}", st.cable_list, st.takeoff_groups)
    };
    let before = lengths(&ws);
    ws.set_department_style("lighting", Some("#112233"), Some(false))
        .unwrap();
    assert_eq!(lengths(&ws), before);
    let st = ws.state().unwrap();
    let l = st.departments.iter().find(|d| d.key == "lighting").unwrap();
    assert_eq!((l.color.as_str(), l.visible), ("#112233", false));
    // Bad colour / unknown key refused.
    assert!(
        ws.set_department_style("lighting", Some("red"), None)
            .is_err()
    );
    assert!(ws.set_department_style("pyro", None, Some(true)).is_err());
    // Add: new key, duplicate refused.
    let st = ws.add_department("Rigging", "#00ff88").unwrap();
    assert_eq!(st.departments.last().unwrap().key, "rigging");
    assert!(ws.add_department("rigging", "#00ff88").is_err());
    assert!(ws.add_department("  ", "#00ff88").is_err());
    drop(ws);
    let ws = ProjectWorkspace::open(&project).unwrap();
    let st = ws.state().unwrap();
    assert_eq!(st.departments.len(), 5);
    assert!(
        !st.departments
            .iter()
            .find(|d| d.key == "lighting")
            .unwrap()
            .visible
    );
}

#[test]
fn takeoff_groups_and_exports_carry_the_department() {
    let root = tmp("export");
    let (project, mut ws) = build(&root);
    ws.set_department_many(&ids(&["C-001", "C-002"]), Some("audio"))
        .unwrap();
    ws.set_department_many(&ids(&["C-003"]), Some("video"))
        .unwrap();
    let st = ws.state().unwrap();
    let groups: Vec<_> = st
        .takeoff_groups
        .iter()
        .filter(|g| g.by == "department")
        .collect();
    let n = |k: &str| {
        groups
            .iter()
            .find(|g| g.key.as_deref() == Some(k))
            .map(|g| g.route_ids.len())
    };
    assert_eq!((n("audio"), n("video")), (Some(2), Some(1)), "{groups:?}");
    let x = ws
        .export(ExportFormatDto::Csv, "2026-12-22T10:00:00Z")
        .unwrap();
    let csv = std::fs::read_to_string(&x.path).unwrap();
    assert!(csv.contains("Son") || csv.contains("Sound"), "{csv}");
    assert!(csv.contains("Vid"), "{csv}");
    for f in [ExportFormatDto::Xlsx, ExportFormatDto::Pdf] {
        assert!(ws.export(f, "2026-12-22T10:00:00Z").is_ok());
    }
    assert!(Path::new(&x.path).starts_with(project.join("exports")));
}

#[test]
fn a_typed_department_is_created_once_and_reused() {
    let root = tmp("named");
    let (project, mut ws) = build(&root);
    let picks = vec![snap(&ws, "RACK-01"), snap(&ws, "SPK-R")];
    let st = ws
        .trace_in_named_department(&picks, "Pyro", "#ff8800")
        .unwrap();
    let pyro = st.departments.iter().find(|d| d.key == "pyro").unwrap();
    assert_eq!(pyro.color, "#ff8800");
    assert_eq!(st.departments.len(), 5);
    // The same name again reuses it, whatever the case, and keeps its colour.
    let st = ws
        .trace_in_named_department(&picks, "PYRO", "#00ff00")
        .unwrap();
    assert_eq!(st.departments.len(), 5);
    assert_eq!(
        st.departments.iter().find(|d| d.key == "pyro").unwrap().color,
        "#ff8800"
    );
    // A built-in name lands in the built-in department.
    let st = ws
        .trace_in_named_department(&picks, "Audio", "#00ff00")
        .unwrap();
    assert_eq!(st.departments.len(), 5);
    let n = st
        .cable_list
        .routes
        .iter()
        .filter(|r| r.department.as_deref() == Some("pyro"))
        .count();
    assert_eq!(n, 2);
    // Bad input traces nothing and creates nothing.
    let before = st.cable_list.routes.len();
    assert!(ws.trace_in_named_department(&picks, "  ", "#ff8800").is_err());
    assert!(ws.trace_in_named_department(&picks, "X", "red").is_err());
    let st = ws.state().unwrap();
    assert_eq!(st.cable_list.routes.len(), before);
    assert_eq!(st.departments.len(), 5);
    drop(ws);
    let ws = ProjectWorkspace::open(&project).unwrap();
    assert!(ws.state().unwrap().departments.iter().any(|d| d.key == "pyro"));
}

#[test]
fn the_audio_department_is_named_sound_and_keeps_its_key() {
    let root = tmp("sound");
    let (_project, ws) = build(&root);
    let st = ws.state().unwrap();
    let a = st.departments.iter().find(|d| d.key == "audio").unwrap();
    assert_eq!((a.name_en.as_str(), a.name_fr.as_str()), ("Sound", "Son"));
}
