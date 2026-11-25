//! Pull sheet manager stage 9a (spec §9): optional sheet columns kept
//! verbatim, and reconciliation of the sheet against the routes. The checks
//! only report: no route, link or cable type is changed. SYNTHETIC data.

use cablepath_app_core::ProjectWorkspace;
use cablepath_app_core::reconcile::{RouteFacts, reconcile};
use cablepath_app_dto::ReconFindingDto;
use cablepath_project_store::PlannedRecord;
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
    let f = reconcile(&planned, &routes, true);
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
    let none = reconcile(&[], &routes, false);
    assert!(none.iter().all(|f| f.code == "UNRESOLVED_ASSIGNMENT"));
    // Clean data: no finding.
    assert!(reconcile(&planned[..1], &routes[..1], true).is_empty());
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
