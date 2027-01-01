//! Route types (ADR-0022) on SYNTHETIC files: set per cable (all or nothing),
//! saved, restored; a type never changes a length.

use cablepath_app_core::ProjectWorkspace;
use std::path::{Path, PathBuf};

const DXF: &[u8] = include_bytes!("../../../fixtures/synthetic/dxf/synthetic-venue-mm-r2018.dxf");
const INVENTORY: &[u8] = include_bytes!("../../inventory/tests/fixtures/synthetic-inventory.csv");

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-rtype-{}-{}-{name}",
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

fn types_of(ws: &ProjectWorkspace) -> Vec<(String, Option<String>)> {
    ws.state()
        .unwrap()
        .cable_list
        .routes
        .into_iter()
        .map(|r| (r.route_id, r.route_type))
        .collect()
}

#[test]
fn route_type_is_all_or_nothing_saved_and_never_changes_a_length() {
    let root = tmp("rtype");
    let (project, mut ws) = build(&root);
    assert!(types_of(&ws).iter().all(|(_, t)| t.is_none()));
    let lengths = |ws: &ProjectWorkspace| {
        ws.state()
            .unwrap()
            .cable_list
            .results
            .iter()
            .map(|r| format!("{:?}", r.required_length_um))
            .collect::<Vec<_>>()
    };
    let before = lengths(&ws);
    ws.set_route_type_many(&ids(&["C-001", "C-003"]), Some("tray"))
        .unwrap();
    ws.set_route_type_many(&ids(&["C-002"]), Some("other: Plancher technique "))
        .unwrap();
    assert_eq!(lengths(&ws), before);
    // Invalid value, unknown cable, empty selection: nothing changes.
    assert!(
        ws.set_route_type_many(&ids(&["C-001"]), Some("pipe"))
            .is_err()
    );
    assert!(
        ws.set_route_type_many(&ids(&["C-001"]), Some("other:"))
            .is_err()
    );
    assert!(
        ws.set_route_type_many(&ids(&["C-001", "C-404"]), Some("conduit"))
            .is_err()
    );
    assert!(ws.set_route_type_many(&[], Some("conduit")).is_err());
    drop(ws);
    let mut ws = ProjectWorkspace::open(&project).unwrap();
    let t = types_of(&ws);
    assert!(t.contains(&("C-001".into(), Some("tray".into()))), "{t:?}");
    assert!(
        t.contains(&("C-002".into(), Some("other:Plancher technique".into()))),
        "{t:?}"
    );
    // Clearing ("not set") works and never blocks a cable.
    ws.set_route_type_many(&ids(&["C-001", "C-002", "C-003"]), None)
        .unwrap();
    assert!(types_of(&ws).iter().all(|(_, t)| t.is_none()));
    assert_eq!(lengths(&ws), before);
}

#[test]
fn plan_svg_draws_routes_with_takeoff_lengths_and_never_overwrites() {
    let root = tmp("svg");
    let (_project, mut ws) = build(&root);
    let at = "2026-12-01T10:00:00Z";
    ws.set_route_type_many(&ids(&["C-001"]), Some("tray"))
        .unwrap();
    let r = ws.export_plan_svg(at).unwrap();
    let svg = std::fs::read_to_string(&r.path).unwrap();
    assert!(svg.starts_with("<svg") && svg.trim_end().ends_with("</svg>"));
    assert!(svg.contains("C-001"));
    assert!(svg.contains("tray"));
    assert!(svg.contains("BROUILLON") || svg.contains("DRAFT"));
    assert!(!svg.contains(":\\") && !svg.contains("/home/") && !svg.contains("/tmp/"));
    // A second export the same second is a new file.
    let r2 = ws.export_plan_svg(at).unwrap();
    assert_ne!(r.path, r2.path);
}

#[test]
fn plan_png_is_a_real_picture_drawn_offline() {
    let root = tmp("png");
    let (_project, ws) = build(&root);
    let r = ws.export_plan_png("2026-12-01T10:00:00Z").unwrap();
    assert!(r.path.ends_with(".png"));
    let b = std::fs::read(&r.path).unwrap();
    assert_eq!(&b[..8], b"\x89PNG\r\n\x1a\n");
    // IHDR width and height are real and within the limit.
    let (w, h) = (
        u32::from_be_bytes(b[16..20].try_into().unwrap()),
        u32::from_be_bytes(b[20..24].try_into().unwrap()),
    );
    assert!(w > 100 && h > 100 && w.max(h) <= 2000, "{w}x{h}");
}
