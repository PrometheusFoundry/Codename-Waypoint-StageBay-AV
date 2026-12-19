//! DXF annotation export (spec §14) on a SYNTHETIC drawing.

use cablepath_app_core::{AppError, ProjectWorkspace};
use std::path::{Path, PathBuf};

const DXF: &[u8] = include_bytes!("../../../fixtures/synthetic/dxf/synthetic-venue-mm-r2018.dxf");

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-annot-{}-{}-{name}",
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

#[test]
fn annotated_dxf_has_every_traced_cable_and_never_replaces_a_file() {
    let root = tmp("a");
    let mut ws = ProjectWorkspace::create(&root.join("P.cablepath")).unwrap();
    // No drawing yet: refused, nothing written.
    let err = ws.export_annotated_dxf("2026-12-19T10:00:00Z").unwrap_err();
    assert!(matches!(err, AppError::Plan(_)), "{err:?}");
    let dxf = root.join("venue.dxf");
    std::fs::write(&dxf, DXF).unwrap();
    ws.import_drawing(&dxf, true).unwrap();
    // A drawing but no cable: refused.
    let err = ws.export_annotated_dxf("2026-12-19T10:00:00Z").unwrap_err();
    assert!(matches!(err, AppError::Export(_)), "{err:?}");
    for to in ["SPK-L", "SPK-R"] {
        let picks = vec![snap(&ws, "RACK-01"), snap(&ws, to)];
        ws.trace(&picks).unwrap();
    }
    let out = ws.export_annotated_dxf("2026-12-19T10:00:00Z").unwrap();
    assert_eq!(out.route_count, 2);
    assert!(out.path.ends_with(".dxf") && out.path.contains("annotations"));
    assert!(Path::new(&out.path).starts_with(root.join("P.cablepath").join("exports")));
    let bytes = std::fs::read(&out.path).unwrap();
    let plan = cablepath_cad::parse_dxf(&bytes, "out.dxf").unwrap();
    let on_layer = |l: &str| plan.paths.iter().filter(|p| p.layer == l).count();
    assert_eq!(on_layer(cablepath_cad::ANNOTATION_LAYER), 2);
    let labels: Vec<&str> = plan
        .texts
        .iter()
        .filter(|t| t.layer == cablepath_cad::ANNOTATION_LAYER)
        .map(|t| t.text.as_str())
        .collect();
    assert!(labels.iter().any(|t| t.starts_with("C-001 ")), "{labels:?}");
    assert!(labels.iter().any(|t| t.starts_with("C-002 ")), "{labels:?}");
    // Same stamp again gets a new name; the first file is untouched.
    let again = ws.export_annotated_dxf("2026-12-19T10:00:00Z").unwrap();
    assert_ne!(again.path, out.path);
    assert_eq!(std::fs::read(&out.path).unwrap(), bytes);
    // The stored original is byte-identical to the input.
    let stored = std::fs::read_dir(root.join("P.cablepath/sources/originals"))
        .unwrap()
        .flatten()
        .flat_map(|d| std::fs::read_dir(d.path()).unwrap().flatten())
        .map(|f| std::fs::read(f.path()).unwrap())
        .next()
        .unwrap();
    assert_eq!(stored, DXF);
}
