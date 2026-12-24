//! Pull list ("liste de sortie") on SYNTHETIC files: the takeoff's stock
//! pieces mapped to inventory products with the shortfall against Owned,
//! and its CSV export.

use cablepath_app_core::{AppError, ProjectWorkspace};
use std::path::{Path, PathBuf};

const DXF: &[u8] = include_bytes!("../../../fixtures/synthetic/dxf/synthetic-venue-mm-r2018.dxf");
const INVENTORY: &[u8] = include_bytes!("../../inventory/tests/fixtures/synthetic-inventory.csv");

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-pull-{}-{}-{name}",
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

#[test]
fn pull_list_counts_the_takeoff_pieces_per_inventory_product() {
    let root = tmp("list");
    let (project, mut ws) = build(&root);
    // No type yet: nothing to pull, every cable is unresolved.
    let st = ws.state().unwrap();
    assert!(st.pull_list.lines.is_empty());
    assert_eq!(st.pull_list.unresolved_count, 4);
    assert_eq!(
        st.pull_list.inventory_revision,
        st.inventory.as_ref().map(|i| i.revision.clone())
    );

    let st = ws
        .set_cable_type_many(&ids(&["C-001", "C-002", "C-003"]), Some("XLR3"))
        .unwrap();
    let pl = &st.pull_list;
    assert_eq!(pl.rules_version, "PULL-2026-12-01");
    // Same pieces as the engine's summary, nothing added.
    let summary_pieces: u32 = st.cable_list.summary.stock.iter().map(|l| l.count).sum();
    let pulled: u32 = pl.lines.iter().map(|l| l.needed).sum();
    assert!(summary_pieces >= 3);
    assert_eq!(pulled, summary_pieces);
    assert!(pl.outside.is_empty());
    for l in &pl.lines {
        assert_eq!(l.family, "XLR3");
        assert_eq!(l.connector, "XLR3");
        assert!(!l.products.is_empty());
        assert!(l.products[0].product_id.starts_with("9000"));
        let owned: i64 = l.products.iter().map(|p| p.owned).sum();
        assert_eq!(l.owned, owned);
        assert_eq!(l.shortfall, (i64::from(l.needed) - owned.max(0)).max(0));
        assert!(
            st.cable_list
                .summary
                .stock
                .iter()
                .any(|s| s.length_um == l.length_um && s.count == l.needed)
        );
    }
    // Only the untraced sheet line is left out.
    assert_eq!(pl.unresolved_count, 1);
    // Same list after reopening.
    let before = pl.clone();
    drop(ws);
    let ws = ProjectWorkspace::open(&project).unwrap();
    assert_eq!(ws.state().unwrap().pull_list, before);
}

#[test]
fn pull_list_export_writes_a_new_csv_and_refuses_an_empty_list() {
    let root = tmp("export");
    let (project, mut ws) = build(&root);
    ws.set_export_lang(cablepath_app_dto::i18n_msg::ExportLang::Fr); // these checks read French file text
    let err = ws.export_pull_list("2026-12-01T10:00:00Z").unwrap_err();
    assert!(matches!(err, AppError::Export(_)), "{err:?}");
    ws.set_cable_type_many(&ids(&["C-001"]), Some("XLR3"))
        .unwrap();
    let out = ws.export_pull_list("2026-12-01T10:00:00Z").unwrap();
    assert!(out.path.contains("liste-de-sortie"), "{}", out.path);
    assert!(Path::new(&out.path).starts_with(project.join("exports")));
    let text = std::fs::read_to_string(&out.path).unwrap();
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    let header = lines.next().unwrap();
    assert!(
        header.starts_with("Famille,Connecteur,Longueur ("),
        "{header}"
    );
    assert!(header.contains("Requis,Possédé,Manque,No produit,Produit,Statut"));
    let row = lines.next().unwrap();
    assert!(row.starts_with("XLR3,XLR3,"), "{row}");
    assert!(row.contains(",OK,") || row.contains(",MANQUE,"), "{row}");
    assert!(row.contains("PULL-2026-12-01"));
    // Never replaces a file: the same stamp again gets a new name.
    let again = ws.export_pull_list("2026-12-01T10:00:00Z").unwrap();
    assert_ne!(again.path, out.path);
    assert_eq!(std::fs::read_to_string(&out.path).unwrap(), text);
}

#[test]
fn pull_list_export_follows_the_export_language() {
    use cablepath_app_dto::i18n_msg::ExportLang;
    let root = tmp("export-en");
    let (_project, mut ws) = build(&root);
    ws.set_cable_type_many(&ids(&["C-001"]), Some("XLR3"))
        .unwrap();
    assert_eq!(ws.export_lang(), ExportLang::En);
    let out = ws.export_pull_list("2026-12-01T10:00:00Z").unwrap();
    let text = std::fs::read_to_string(&out.path).unwrap();
    let header = text.trim_start_matches('\u{feff}').lines().next().unwrap();
    assert!(header.starts_with("Family,Connector,Length ("), "{header}");
    assert!(header.contains("Required,Owned,Short,Product no.,Product,Status"));
    assert!(!text.contains("MANQUE"));
}
