//! Pull sheet manager stages 9a and 9b (spec §9): optional sheet columns
//! kept verbatim, reconciliation of the sheet against the routes, and
//! explicit line ↔ route links (many to many). The checks only report: no
//! route, link or cable type is changed. SYNTHETIC data.

use cablepath_app_core::ProjectWorkspace;
use cablepath_app_core::reconcile::{RouteFacts, reconcile};
use cablepath_app_dto::ReconFindingDto;
use cablepath_project_store::{PlannedRecord, SheetLinkRecord};
use std::path::{Path, PathBuf};

const DXF: &[u8] = include_bytes!("../../../fixtures/synthetic/dxf/synthetic-venue-mm-r2018.dxf");
const INVENTORY: &[u8] = include_bytes!("../../inventory/tests/fixtures/synthetic-inventory.csv");

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-recon-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(dir.join("originals")).unwrap();
    dir
}

fn line(id: &str, from: &str, to: &str, ty: &str, qty: &str) -> PlannedRecord {
    PlannedRecord {
        cable_id: id.into(),
        from: from.into(),
        to: to.into(),
        cable_type: ty.into(),
        quantity_raw: qty.into(),
        sheet_row: 2,
        ..Default::default()
    }
}

fn route(id: &str, ty: Option<&str>, missing: bool) -> RouteFacts {
    RouteFacts {
        route_id: id.into(),
        traced: true,
        cable_type: ty.map(str::to_string),
        catalog_missing: missing,
    }
}

fn link(item: &str, route: &str) -> SheetLinkRecord {
    SheetLinkRecord {
        cable_id: item.into(),
        route_id: route.into(),
    }
}

/// Each route linked to the line with its id (what tracing a line does).
fn same_id(planned: &[PlannedRecord], routes: &[RouteFacts]) -> Vec<SheetLinkRecord> {
    planned
        .iter()
        .filter(|p| routes.iter().any(|r| r.route_id == p.cable_id))
        .map(|p| link(&p.cable_id, &p.cable_id))
        .collect()
}

fn codes(f: &[ReconFindingDto]) -> Vec<(String, String)> {
    f.iter()
        .map(|f| {
            let who = f.cable_id.clone().unwrap_or_else(|| f.route_ids.join("+"));
            (f.code.clone(), who)
        })
        .collect()
}

#[test]
fn every_kind_of_mismatch_is_reported_once_and_nothing_is_guessed() {
    let planned = [
        line("A", "FOH", "STG", "XLR3", "1"),
        line("B", "FOH", "STG", "XLR3", "2"),
        line("C", "FOH", "", "SDI", ""),
        line("D", "FOH", "PJ", "SDI", "deux"),
        line("E", "FOH", "PJ", "HDMI", ""),
        line("F", "foh", " stg ", "xlr3", ""),
    ];
    let routes = [
        route("A", Some("xlr3"), false),
        route("B", Some("XLR3"), false),
        route("D", Some("SDI"), false),
        route("E", Some("SDI"), false),
        route("C-001", None, false),
        route("C-002", Some("Fibre"), true),
    ];
    let links = same_id(&planned, &routes);
    let f = reconcile(&planned, &routes, &links, true);
    let got = codes(&f);
    let expect: Vec<(String, String)> = [
        ("DUPLICATE_RECORD", "B"),
        ("QUANTITY_MISMATCH", "B"),
        ("MISSING_ENDPOINT", "C"),
        ("SHEET_ITEM_NO_ROUTE", "C"),
        ("QUANTITY_UNREADABLE", "D"),
        ("CABLE_TYPE_MISMATCH", "E"),
        ("DUPLICATE_RECORD", "F"),
        ("SHEET_ITEM_NO_ROUTE", "F"),
        ("ROUTE_NO_SHEET_REF", "C-001"),
        ("UNRESOLVED_ASSIGNMENT", "C-001"),
        ("ROUTE_NO_SHEET_REF", "C-002"),
        ("UNRESOLVED_ASSIGNMENT", "C-002"),
    ]
    .iter()
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .collect();
    assert_eq!(got, expect, "{f:#?}");
    // Messages name both sides.
    let t = f.iter().find(|f| f.code == "CABLE_TYPE_MISMATCH").unwrap();
    assert_eq!(
        t.message,
        "E : type « HDMI » sur la feuille, « SDI » sur le parcours"
    );
    assert_eq!(t.route_ids, ["E"]);
    let d = f.iter().find(|f| f.code == "DUPLICATE_RECORD").unwrap();
    assert!(d.message.contains("que A"), "{}", d.message);
    // Without an applied sheet, drawing routes are not "without reference".
    let none = reconcile(&[], &routes, &[], false);
    assert!(none.iter().all(|f| f.code == "UNRESOLVED_ASSIGNMENT"));
    // Clean data: no finding.
    assert!(reconcile(&planned[..1], &routes[..1], &links[..1], true).is_empty());
}

#[test]
fn links_go_both_ways_and_stale_links_are_reported_not_dropped() {
    let planned = [
        line("SPK-L", "RACK", "SPK-L", "XLR3", "2"),
        line("SPK-R", "RACK", "SPK-R", "XLR3", "1"),
    ];
    let routes = [
        route("C-001", Some("XLR3"), false),
        route("C-002", Some("XLR3"), false),
        route("C-003", Some("XLR3"), false),
    ];
    // SPK-L has two routes; C-002 also serves SPK-R; C-003 is linked to a
    // line that left the sheet.
    let links = [
        link("SPK-L", "C-001"),
        link("SPK-L", "C-002"),
        link("SPK-R", "C-002"),
        link("OLD-9", "C-003"),
    ];
    let f = reconcile(&planned, &routes, &links, true);
    assert_eq!(codes(&f), [("ROUTE_NO_SHEET_REF".into(), "C-003".into())]);
    assert_eq!(
        f[0].message,
        "C-003 : parcours sans ligne dans la feuille de tirage (lié à OLD-9, absent de la feuille)"
    );
    // One route fewer: SPK-L's quantity no longer matches.
    let f = reconcile(&planned, &routes, &links[1..], true);
    assert_eq!(codes(&f)[0], ("QUANTITY_MISMATCH".into(), "SPK-L".into()));
    assert!(
        f[0].message
            .contains("quantité 2 sur la feuille, 1 parcours")
    );
}

fn snap(ws: &ProjectWorkspace, tag: &str) -> String {
    ws.plan()
        .unwrap()
        .plan()
        .equipment
        .iter()
        .find(|b| b.tag.as_deref() == Some(tag))
        .unwrap()
        .snap_id()
}

const SHEET: &str = "Item #;Désignation;Qté;Départ;Arrivée;Type;Événement;Salle;Système;Notes\r\n\
SPK-L-01;Enceinte gauche;1;RACK-01;SPK-L;XLR3;Gala;517A;Audio;gauche\r\n\
PJ-01;Projecteur;2;RACK-01;PJ-01;SDI;Gala;517A;Vidéo;\r\n\
MON-09;Retour;1;RACK-01;;XLR3;Gala;517A;Audio;\r\n";

fn project(root: &Path) -> ProjectWorkspace {
    let dxf = root.join("originals/venue.dxf");
    let inv = root.join("originals/inv.csv");
    std::fs::write(&dxf, DXF).unwrap();
    std::fs::write(&inv, INVENTORY).unwrap();
    let mut ws = ProjectWorkspace::create(&root.join("P.cablepath")).unwrap();
    ws.import_drawing(&dxf, true).unwrap();
    ws.preview_inventory(&inv).unwrap();
    ws.apply_inventory().unwrap();
    ws
}

#[test]
fn the_workspace_reports_the_sheet_against_its_routes_and_keeps_the_originals() {
    let root = tmp("ws");
    let mut ws = project(&root);
    let sheet = root.join("originals/pull.csv");
    std::fs::write(&sheet, SHEET).unwrap();
    ws.preview_pullsheet(&sheet, None).unwrap();
    ws.apply_pullsheet().unwrap();
    let st = ws
        .trace_planned("PJ-01", &[snap(&ws, "RACK-01"), snap(&ws, "PJ-01")])
        .unwrap();
    // A drawing cable not on the sheet, with no type.
    let st2 = ws
        .trace(&[snap(&ws, "RACK-01"), snap(&ws, "SPK-R")])
        .unwrap();
    assert_eq!(st.sheet_lines.len(), 3);
    let pj = &st.sheet_lines[1];
    assert_eq!(
        (
            pj.description.as_str(),
            pj.quantity.as_str(),
            pj.event.as_str(),
            pj.room.as_str(),
            pj.system.as_str()
        ),
        ("Projecteur", "2", "Gala", "517A", "Vidéo")
    );
    let got = codes(&st2.reconciliation);
    assert!(
        got.contains(&("SHEET_ITEM_NO_ROUTE".into(), "SPK-L-01".into())),
        "{got:?}"
    );
    assert!(
        got.contains(&("QUANTITY_MISMATCH".into(), "PJ-01".into())),
        "{got:?}"
    );
    assert!(
        got.contains(&("MISSING_ENDPOINT".into(), "MON-09".into())),
        "{got:?}"
    );
    assert!(
        got.contains(&("ROUTE_NO_SHEET_REF".into(), "C-001".into())),
        "{got:?}"
    );
    assert!(
        got.contains(&("UNRESOLVED_ASSIGNMENT".into(), "C-001".into())),
        "{got:?}"
    );
    // An updated sheet: the preview names the traced line whose sheet data
    // changes; applying keeps the route and its cable type.
    std::fs::write(&sheet, SHEET.replace("Projecteur;2;", "Projecteur;1;")).unwrap();
    let pre = ws.preview_pullsheet(&sheet, None).unwrap();
    assert_eq!(pre.changed, ["PJ-01"]);
    assert_eq!(pre.traced_changed, ["PJ-01"]);
    let after = ws.apply_pullsheet().unwrap();
    let r = after
        .cable_list
        .routes
        .iter()
        .find(|r| r.route_id == "PJ-01")
        .unwrap();
    assert!(r.traced);
    assert_eq!(r.cable_type.as_deref(), Some("SDI"));
    assert!(!codes(&after.reconciliation).contains(&("QUANTITY_MISMATCH".into(), "PJ-01".into())));
    // Saved with the project.
    drop(ws);
    let ws = ProjectWorkspace::open(&root.join("P.cablepath")).unwrap();
    let again = ws.state().unwrap();
    assert_eq!(again.sheet_lines, after.sheet_lines);
    assert_eq!(again.reconciliation, after.reconciliation);
}

#[test]
fn the_operator_links_and_unlinks_and_a_sheet_update_keeps_every_link() {
    let root = tmp("links");
    let mut ws = project(&root);
    let sheet = root.join("originals/pull.csv");
    std::fs::write(&sheet, SHEET).unwrap();
    ws.preview_pullsheet(&sheet, None).unwrap();
    ws.apply_pullsheet().unwrap();
    // PJ-01 (quantity 2): one route traced from the line, one drawn freely.
    ws.trace_planned("PJ-01", &[snap(&ws, "RACK-01"), snap(&ws, "PJ-01")])
        .unwrap();
    ws.trace(&[snap(&ws, "RACK-01"), snap(&ws, "PJ-01")])
        .unwrap();
    let st = ws.link_route("PJ-01", "C-001").unwrap();
    let pairs = |st: &cablepath_app_dto::WorkspaceStateDto| -> Vec<(String, String)> {
        st.sheet_links
            .iter()
            .map(|l| (l.cable_id.clone(), l.route_id.clone()))
            .collect()
    };
    assert_eq!(
        pairs(&st),
        [
            ("PJ-01".to_string(), "PJ-01".to_string()),
            ("PJ-01".to_string(), "C-001".to_string())
        ]
    );
    assert!(
        !codes(&st.reconciliation)
            .iter()
            .any(|(c, _)| c == "QUANTITY_MISMATCH" || c == "ROUTE_NO_SHEET_REF")
    );
    // Both routes sit under the line in the cable list; no "not traced" row.
    let ids: Vec<_> = st
        .cable_list
        .routes
        .iter()
        .map(|r| (r.route_id.as_str(), r.traced))
        .collect();
    assert_eq!(
        ids,
        [
            ("SPK-L-01", false),
            ("PJ-01", true),
            ("C-001", true),
            ("MON-09", false)
        ]
    );
    // C-001 also serves SPK-L-01: that line is no longer "not traced".
    let st = ws.link_route("SPK-L-01", "C-001").unwrap();
    assert!(
        !st.cable_list
            .routes
            .iter()
            .any(|r| r.route_id == "SPK-L-01")
    );
    // Refusals change nothing.
    assert!(ws.link_route("SPK-L-01", "C-001").is_err());
    assert!(ws.link_route("NOPE", "C-001").is_err());
    assert!(ws.link_route("MON-09", "C-999").is_err());
    let e = ws.unlink_route("PJ-01", "PJ-01").unwrap_err().to_string();
    assert!(e.contains("retirez le parcours"), "{e}");
    assert!(ws.unlink_route("MON-09", "C-001").is_err());
    let st = ws.unlink_route("SPK-L-01", "C-001").unwrap();
    assert_eq!(pairs(&st).len(), 2);
    // A sheet without PJ-01: the preview names it, applying keeps both
    // routes and both links; the routes are reported, not unlinked.
    std::fs::write(
        &sheet,
        SHEET
            .lines()
            .filter(|l| !l.starts_with("PJ-01"))
            .collect::<Vec<_>>()
            .join("\r\n"),
    )
    .unwrap();
    let pre = ws.preview_pullsheet(&sheet, None).unwrap();
    assert_eq!(pre.removed, ["PJ-01"]);
    assert_eq!(pre.traced_changed, ["PJ-01"]);
    assert_eq!(pre.traced_not_in_sheet, ["PJ-01", "C-001"]);
    let st = ws.apply_pullsheet().unwrap();
    assert_eq!(pairs(&st).len(), 2);
    let stale: Vec<_> = st
        .reconciliation
        .iter()
        .filter(|f| f.code == "ROUTE_NO_SHEET_REF")
        .map(|f| f.message.as_str())
        .collect();
    assert_eq!(
        stale,
        [
            "PJ-01 : parcours sans ligne dans la feuille de tirage (lié à PJ-01, absent de la feuille)",
            "C-001 : parcours sans ligne dans la feuille de tirage (lié à PJ-01, absent de la feuille)"
        ]
    );
    // The line comes back: its links work again.
    std::fs::write(&sheet, SHEET).unwrap();
    ws.preview_pullsheet(&sheet, None).unwrap();
    let st = ws.apply_pullsheet().unwrap();
    assert!(
        !codes(&st.reconciliation)
            .iter()
            .any(|(c, _)| c == "ROUTE_NO_SHEET_REF")
    );
    // Removing a route removes its own links only; saved with the project.
    let st = ws.remove_route("C-001").unwrap();
    assert_eq!(pairs(&st), [("PJ-01".to_string(), "PJ-01".to_string())]);
    ws.trace(&[snap(&ws, "RACK-01"), snap(&ws, "SPK-L")])
        .unwrap();
    ws.link_route("SPK-L-01", "C-002").unwrap();
    let st = ws.undo_last().unwrap();
    assert_eq!(pairs(&st).len(), 1);
    ws.trace(&[snap(&ws, "RACK-01"), snap(&ws, "SPK-L")])
        .unwrap();
    let st = ws.link_route("SPK-L-01", "C-003").unwrap();
    drop(ws);
    let ws = ProjectWorkspace::open(&root.join("P.cablepath")).unwrap();
    assert_eq!(pairs(&ws.state().unwrap()), pairs(&st));
}

const XLSX: &[u8] = include_bytes!("../../pullsheet/tests/fixtures/synthetic-pull.xlsx");

#[test]
fn an_excel_sheet_is_staged_reviewed_and_applied_like_a_csv() {
    let root = tmp("xlsx");
    let mut ws = project(&root);
    let book = root.join("originals/pull.xlsx");
    std::fs::write(&book, XLSX).unwrap();
    let pre = ws.preview_pullsheet(&book, None).unwrap();
    assert_eq!(pre.encoding, "Excel (.xlsx)");
    assert_eq!(pre.delimiter, "");
    assert_eq!(pre.sheet.as_deref(), Some("Tirage"));
    assert_eq!(pre.sheets, ["Tirage", "Notes", "Résumé"]);
    assert_eq!(pre.added, ["SPK-L-01", "PJ-01", "MON-09", "1001", "ERR-1"]);
    assert_eq!(pre.issues.len(), 3, "{:?}", pre.issues);
    // Nothing applied yet; another worksheet replaces the staged preview.
    assert!(ws.state().unwrap().sheet_lines.is_empty());
    let other = ws
        .preview_pullsheet_sheet(&book, None, Some("Résumé"))
        .unwrap();
    assert_eq!(other.added, ["SUM-1"]);
    assert_ne!(other.revision, pre.revision);
    // Back to the first worksheet, then apply: lines keep their Excel rows.
    ws.preview_pullsheet_sheet(&book, None, Some("Tirage"))
        .unwrap();
    let st = ws.apply_pullsheet().unwrap();
    let rows: Vec<_> = st
        .sheet_lines
        .iter()
        .map(|l| (l.cable_id.as_str(), l.sheet_row, l.quantity.as_str()))
        .collect();
    assert_eq!(
        rows,
        [
            ("SPK-L-01", 2, "1"),
            ("PJ-01", 3, "2"),
            ("MON-09", 4, "1.5"),
            ("1001", 6, "1"),
            ("ERR-1", 7, "#DIV/0!")
        ]
    );
    // Reconciliation reads the cells as text: no guessing at "1.5" or an
    // error value.
    let got = codes(&st.reconciliation);
    assert!(
        got.contains(&("QUANTITY_UNREADABLE".into(), "MON-09".into())),
        "{got:?}"
    );
    assert!(
        got.contains(&("QUANTITY_UNREADABLE".into(), "ERR-1".into())),
        "{got:?}"
    );
    // The same file again: unchanged. A changed file after the preview is
    // refused, as for CSV.
    assert!(ws.preview_pullsheet(&book, None).unwrap().unchanged);
    let mut changed = XLSX.to_vec();
    changed.extend_from_slice(b"trailing");
    ws.preview_pullsheet(&book, None).unwrap();
    std::fs::write(&book, &changed).unwrap();
    assert!(ws.apply_pullsheet().is_err());
    // Not a spreadsheet extension: refused before reading.
    let e = ws
        .preview_pullsheet(&root.join("originals/pull.docx"), None)
        .unwrap_err()
        .to_string();
    assert!(e.contains(".xlsx"), "{e}");
}

const PDF: &[u8] = include_bytes!("../../pullsheet/tests/fixtures/synthetic-pull.pdf");

/// Stage 9g (ADR-0006): a text PDF goes through the same review as Excel:
/// staged preview, page-named issues, apply, saved reading, manual edits.
#[test]
fn a_text_pdf_is_staged_reviewed_and_applied_like_excel() {
    let root = tmp("pdf");
    let mut ws = project(&root);
    let pdf = root.join("originals/pull.pdf");
    std::fs::write(&pdf, PDF).unwrap();
    let pre = ws.preview_pullsheet(&pdf, None).unwrap();
    assert_eq!(pre.encoding, "PDF (texte)");
    assert_eq!((pre.delimiter.as_str(), pre.sheet.as_deref()), ("", None));
    assert_eq!(pre.header_line, 2);
    assert_eq!(
        pre.added,
        ["SPK-L-01", "PJ-01", "MON-09", "SPK-R-01", "NET-04"]
    );
    let issues: Vec<_> = pre.issues.iter().map(|i| i.message.as_str()).collect();
    assert!(
        issues.contains(&"page 2 : en-tête répété, ignoré"),
        "{issues:?}"
    );
    assert!(issues.iter().all(|m| m.starts_with("page ")), "{issues:?}");
    // Nothing applied before review.
    assert!(ws.state().unwrap().sheet_lines.is_empty());
    let st = ws.apply_pullsheet().unwrap();
    let rows: Vec<_> = st
        .sheet_lines
        .iter()
        .map(|l| (l.cable_id.as_str(), l.sheet_row, l.quantity.as_str()))
        .collect();
    assert_eq!(
        rows,
        [
            ("SPK-L-01", 3, "1"),
            ("PJ-01", 4, "2"),
            ("MON-09", 5, "12"),
            ("SPK-R-01", 8, "1"),
            ("NET-04", 9, "3"),
        ]
    );
    // MON-09 has no destination in the PDF: reported, never filled.
    assert!(
        codes(&st.reconciliation).contains(&("MISSING_ENDPOINT".into(), "MON-09".into())),
        "{:?}",
        codes(&st.reconciliation)
    );
    // A manual edit sits beside the PDF's value.
    let st = ws.edit_sheet_value("MON-09", "to", "MON-09").unwrap();
    let line = st
        .sheet_lines
        .iter()
        .find(|l| l.cable_id == "MON-09")
        .unwrap();
    assert_eq!(line.to, "");
    assert_eq!(line.edits[0].value, "MON-09");
    // Reopened, the same PDF again: unchanged, and the saved reading is
    // reused (same header names on line 2).
    drop(ws);
    let mut ws = ProjectWorkspace::open(&root.join("P.cablepath")).unwrap();
    let again = ws.preview_pullsheet(&pdf, None).unwrap();
    assert!(again.unchanged && again.reused, "{again:?}");
    // A broken PDF is refused and nothing is staged.
    std::fs::write(&pdf, &PDF[..PDF.len() / 2]).unwrap();
    let e = ws.preview_pullsheet(&pdf, None).unwrap_err().to_string();
    assert!(e.contains("PDF illisible"), "{e}");
    assert!(ws.apply_pullsheet().is_err());
}

/// Stage 9d: a title above the header, columns the names do not give, and
/// an automatic match that must be confirmed.
#[test]
fn the_header_line_and_columns_chosen_in_review_are_applied_as_previewed() {
    use cablepath_app_dto::{ColumnMappingDto, SheetReadDto};
    let root = tmp("mapping");
    let mut ws = project(&root);
    // Unknown names under a title: previewed, nothing staged.
    let sheet = root.join("originals/pull.csv");
    std::fs::write(
        &sheet,
        "Gala 2026 · tirage;;;\nRef;Alpha;Omega;Kind\nX-1;RACK-01;PJ-01;SDI\nX-2;RACK-01;SPK-L;XLR\n",
    )
    .unwrap();
    let pre = ws.preview_pullsheet(&sheet, None).unwrap();
    assert_eq!(pre.missing.len(), 3, "{:?}", pre.missing);
    assert_eq!(pre.row_count, 0);
    let lines: Vec<u32> = pre.head.iter().map(|l| l.line).collect();
    assert_eq!(lines, [1, 2, 3, 4]);
    assert!(ws.apply_pullsheet().is_err());
    // Header line 2, columns by hand.
    let read = SheetReadDto {
        sheet: None,
        header_line: Some(2),
        mapping: Some(ColumnMappingDto {
            cable_id: 0,
            from: 1,
            to: 2,
            cable_type: Some(3),
            ..Default::default()
        }),
        ..Default::default()
    };
    let pre = ws.preview_pullsheet_with(&sheet, &read).unwrap();
    assert!(pre.missing.is_empty() && !pre.auto_mapped);
    assert_eq!(pre.header_line, 2);
    assert_eq!(pre.headers, ["Ref", "Alpha", "Omega", "Kind"]);
    assert_eq!(pre.added, ["X-1", "X-2"]);
    let st = ws.apply_pullsheet().unwrap();
    let rows: Vec<_> = st
        .sheet_lines
        .iter()
        .map(|l| (l.cable_id.as_str(), l.sheet_row, l.cable_type.as_str()))
        .collect();
    assert_eq!(rows, [("X-1", 3, "SDI"), ("X-2", 4, "XLR")]);

    // Two columns could be the cable id: shown, and applying waits for the
    // operator to confirm a mapping.
    std::fs::write(
        &sheet,
        "Câble;Item #;De;À\nC-1;X-1;RACK-01;PJ-01\nC-2;X-2;RACK-01;SPK-L\n",
    )
    .unwrap();
    let pre = ws.preview_pullsheet(&sheet, None).unwrap();
    assert_eq!(pre.ambiguous.len(), 1, "{:?}", pre.ambiguous);
    let e = ws.apply_pullsheet().unwrap_err().to_string();
    assert!(e.contains("à confirmer"), "{e}");
    let confirmed = SheetReadDto {
        header_line: Some(pre.header_line),
        mapping: Some(ColumnMappingDto {
            cable_id: 0,
            ..pre.mapping.clone()
        }),
        ..Default::default()
    };
    let pre = ws.preview_pullsheet_with(&sheet, &confirmed).unwrap();
    assert!(pre.ambiguous.is_empty());
    let st = ws.apply_pullsheet().unwrap();
    let ids: Vec<_> = st.sheet_lines.iter().map(|l| l.cable_id.as_str()).collect();
    assert_eq!(ids, ["C-1", "C-2"]);
}

/// Stage 9e: the reading of the applied sheet (header line, columns) is
/// saved with the project and offered again for the same header only.
#[test]
fn the_reading_of_the_applied_sheet_is_reused_for_the_same_header() {
    use cablepath_app_dto::{ColumnMappingDto, SheetReadDto};
    let root = tmp("reading");
    let mut ws = project(&root);
    let sheet = root.join("originals/pull.csv");
    std::fs::write(
        &sheet,
        "Gala 2026;;;\nRef;Alpha;Omega;Kind\nX-1;RACK-01;PJ-01;SDI\n",
    )
    .unwrap();
    let mapped = SheetReadDto {
        header_line: Some(2),
        mapping: Some(ColumnMappingDto {
            cable_id: 0,
            from: 1,
            to: 2,
            cable_type: Some(3),
            ..Default::default()
        }),
        ..Default::default()
    };
    let pre = ws.preview_pullsheet_with(&sheet, &mapped).unwrap();
    assert!(!pre.reused && pre.reading_note.is_none());
    ws.apply_pullsheet().unwrap();
    // Reopened, the next revision of the same template: read the same way.
    drop(ws);
    let mut ws = ProjectWorkspace::open(&root.join("P.cablepath")).unwrap();
    std::fs::write(
        &sheet,
        "Gala 2026 rév. 2;;;\nRef;Alpha;Omega;Kind\nX-1;RACK-01;PJ-01;SDI\nX-2;RACK-01;SPK-L;XLR\n",
    )
    .unwrap();
    let pre = ws.preview_pullsheet(&sheet, None).unwrap();
    assert!(pre.reused, "{pre:?}");
    assert!(pre.missing.is_empty() && pre.ambiguous.is_empty());
    assert_eq!(pre.header_line, 2);
    assert_eq!(pre.added, ["X-2"]);
    let note = pre.reading_note.clone().unwrap();
    assert!(
        note.contains("reprise") && note.contains("choisies à la main"),
        "{note}"
    );
    let st = ws.apply_pullsheet().unwrap();
    assert_eq!(st.sheet_lines.len(), 2);
    // Still "chosen by hand" after applying the reused reading.
    let pre = ws.preview_pullsheet(&sheet, None).unwrap();
    assert!(pre.reused && pre.unchanged);
    assert!(pre.reading_note.unwrap().contains("à la main"));
    // The operator can ask for detection: nothing reused.
    let fresh = ws
        .preview_pullsheet_with(
            &sheet,
            &SheetReadDto {
                ignore_saved: true,
                ..Default::default()
            },
        )
        .unwrap();
    assert!(!fresh.reused && fresh.reading_note.is_none());
    assert_eq!(fresh.missing.len(), 3);
    // Another header: not reused, said so, columns detected again.
    std::fs::write(&sheet, "Câble;De;À\nX-1;RACK-01;PJ-01\n").unwrap();
    let pre = ws.preview_pullsheet(&sheet, None).unwrap();
    assert!(!pre.reused);
    assert!(pre.reading_note.unwrap().contains("non reprise"));
    assert!(pre.auto_mapped && pre.missing.is_empty());
    assert_eq!(pre.header_line, 1);
}

/// Stage 9f: an edited value sits beside the sheet's value, the checks
/// read the edit, and a sheet update keeps it and says what changed.
#[test]
fn a_manual_edit_is_kept_beside_the_sheet_value_and_survives_an_update() {
    let root = tmp("edits");
    let mut ws = project(&root);
    let sheet = root.join("originals/pull.csv");
    std::fs::write(&sheet, SHEET).unwrap();
    ws.preview_pullsheet(&sheet, None).unwrap();
    ws.apply_pullsheet().unwrap();
    let st = ws
        .trace_planned("PJ-01", &[snap(&ws, "RACK-01"), snap(&ws, "PJ-01")])
        .unwrap();
    let got = codes(&st.reconciliation);
    assert!(got.contains(&("QUANTITY_MISMATCH".into(), "PJ-01".into())));
    assert!(got.contains(&("MISSING_ENDPOINT".into(), "MON-09".into())));
    // Edits: the checks read them; the sheet's values stay as written.
    ws.edit_sheet_value("PJ-01", "quantity", "1").unwrap();
    let st = ws.edit_sheet_value("MON-09", "to", " MON-09 ").unwrap();
    let got = codes(&st.reconciliation);
    assert!(
        !got.contains(&("QUANTITY_MISMATCH".into(), "PJ-01".into())),
        "{got:?}"
    );
    assert!(
        !got.contains(&("MISSING_ENDPOINT".into(), "MON-09".into())),
        "{got:?}"
    );
    let mon = st
        .sheet_lines
        .iter()
        .find(|l| l.cable_id == "MON-09")
        .unwrap();
    assert_eq!(mon.to, "");
    assert_eq!(mon.edits.len(), 1);
    assert_eq!(
        (mon.edits[0].field.as_str(), mon.edits[0].value.as_str()),
        ("to", "MON-09")
    );
    // The cable list shows the edited destination.
    let row = st
        .cable_list
        .routes
        .iter()
        .find(|r| r.route_id == "MON-09")
        .unwrap();
    assert_eq!(row.to.as_deref(), Some("MON-09"));
    // Refused: unknown field or line, the id or length, nothing to change,
    // nothing to revert.
    for (id, field, value) in [
        ("PJ-01", "length", "9"),
        ("PJ-01", "cable_id", "X"),
        ("NOPE", "to", "X"),
        ("SPK-L-01", "room", "517A"),
    ] {
        assert!(
            ws.edit_sheet_value(id, field, value).is_err(),
            "{id} {field}"
        );
    }
    let e = ws
        .revert_sheet_value("SPK-L-01", "room")
        .unwrap_err()
        .to_string();
    assert!(e.contains("aucune modification"), "{e}");
    // A sheet update that changes the edited quantity: named in the
    // preview, the edit is kept.
    std::fs::write(
        &sheet,
        SHEET.replace("PJ-01;Projecteur;2;", "PJ-01;Projecteur;4;"),
    )
    .unwrap();
    let pre = ws.preview_pullsheet(&sheet, None).unwrap();
    assert_eq!(pre.edits_affected.len(), 1, "{:?}", pre.edits_affected);
    assert!(
        pre.edits_affected[0].contains("PJ-01 · quantité"),
        "{:?}",
        pre.edits_affected
    );
    assert!(pre.edits_affected[0].contains("de « 2 » à « 4 »"));
    let st = ws.apply_pullsheet().unwrap();
    let pj = st
        .sheet_lines
        .iter()
        .find(|l| l.cable_id == "PJ-01")
        .unwrap();
    assert_eq!(pj.quantity, "4");
    assert_eq!(pj.edits[0].value, "1");
    assert_eq!(pj.edits[0].original, "2");
    assert!(!codes(&st.reconciliation).contains(&("QUANTITY_MISMATCH".into(), "PJ-01".into())));
    // Editing back to the sheet's value removes the edit; revert too.
    let st = ws.edit_sheet_value("PJ-01", "quantity", "4").unwrap();
    let pj = st
        .sheet_lines
        .iter()
        .find(|l| l.cable_id == "PJ-01")
        .unwrap();
    assert!(pj.edits.is_empty());
    assert!(codes(&st.reconciliation).contains(&("QUANTITY_MISMATCH".into(), "PJ-01".into())));
    ws.revert_sheet_value("MON-09", "to").unwrap();
    ws.edit_sheet_value("SPK-L-01", "notes", "côté jardin")
        .unwrap();
    // Reopened: the edit is there; the history has every change.
    drop(ws);
    let ws = ProjectWorkspace::open(&root.join("P.cablepath")).unwrap();
    let st = ws.state().unwrap();
    let spk = st
        .sheet_lines
        .iter()
        .find(|l| l.cable_id == "SPK-L-01")
        .unwrap();
    assert_eq!(spk.notes, "gauche");
    assert_eq!(spk.edits[0].value, "côté jardin");
    drop(ws);
    let store = cablepath_project_store::ProjectStore::open(&root.join("P.cablepath")).unwrap();
    let h: Vec<_> = store
        .sheet_edit_history()
        .unwrap()
        .into_iter()
        .map(|e| (e.cable_id, e.field, e.value))
        .collect();
    let s = |v: &str| v.to_string();
    assert_eq!(
        h,
        [
            (s("PJ-01"), s("quantity"), Some(s("1"))),
            (s("MON-09"), s("to"), Some(s("MON-09"))),
            (s("PJ-01"), s("quantity"), None),
            (s("MON-09"), s("to"), None),
            (s("SPK-L-01"), s("notes"), Some(s("côté jardin"))),
        ]
    );
}
