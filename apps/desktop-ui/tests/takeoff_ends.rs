//! Takeoff manager (spec §10, stage 10c): bulk De/À on pull sheet lines
//! from the bulk bar. Native SSR.
#![recursion_limit = "512"]
use cablepath_app_dto::CalculationResultDto;
use cablepath_desktop_ui::api;
use cablepath_desktop_ui::components::{BulkBar, RouteEntry, TakeoffCtl};
use leptos::prelude::*;

fn unresolved() -> CalculationResultDto {
    serde_json::from_str(include_str!("../fixtures/unresolved.json")).unwrap()
}

fn entry(id: &str, traced: bool) -> RouteEntry {
    RouteEntry {
        route_id: id.into(),
        label: id.into(),
        from: Some("RACK-01".into()),
        to: None,
        cable_type: None,
        connector: None,
        notes: String::new(),
        traced,
        sheet_length: None,
        drawing: None,
        result: unresolved(),
    }
}

fn ctl(sheet: &[&str]) -> TakeoffCtl {
    let sheet: Vec<String> = sheet.iter().map(|s| s.to_string()).collect();
    TakeoffCtl {
        sheet_ids: Signal::stored(sheet),
        ..TakeoffCtl::inert()
    }
}

fn sel(v: &[&str]) -> RwSignal<Vec<String>> {
    RwSignal::new(v.iter().map(|s| s.to_string()).collect())
}

#[test]
fn sheet_lines_take_a_bulk_de_or_a() {
    let v = vec![
        entry("SHEET-9", false),
        entry("SHEET-10", false),
        entry("C-001", true),
    ];
    let html = view! { <BulkBar entries=v.clone() selection=sel(&["SHEET-9", "SHEET-10"])
    ctl=ctl(&["SHEET-9", "SHEET-10"]) types=Vec::new() /> }
    .to_html();
    for id in [
        "tk-bulk-ends",
        "tk-bulk-end-field",
        "tk-bulk-end-value",
        "tk-bulk-end-apply",
        "tk-bulk-end-revert",
    ] {
        assert!(
            html.contains(&format!("data-testid=\"{id}\"")),
            "{id}: {html}"
        );
    }
    assert!(html.contains(">De<") && html.contains(">\u{c0}<"));
    assert!(html.contains("la valeur de la feuille est conserv\u{e9}e"));
    assert!(!html.contains("tk-bulk-not-sheet"));
    // A traced route ticked too: named, and both actions disabled.
    let html = view! { <BulkBar entries=v.clone() selection=sel(&["SHEET-9", "C-001"])
    ctl=ctl(&["SHEET-9", "SHEET-10"]) types=Vec::new() /> }
    .to_html();
    assert!(html.contains("data-testid=\"tk-bulk-not-sheet\""), "{html}");
    assert!(html.contains("Pas des lignes de la feuille : C-001"));
    let revert = html.find("data-testid=\"tk-bulk-end-revert\"").unwrap();
    let tag_start = html[..revert].rfind('<').unwrap();
    let tag = &html[tag_start..revert + html[revert..].find('>').unwrap()];
    assert!(tag.contains("disabled"), "{tag}");
    // No pull sheet applied: no De/À row.
    let html =
        view! { <BulkBar entries=v selection=sel(&["C-001"]) ctl=ctl(&[]) types=Vec::new() /> }
            .to_html();
    assert!(!html.contains("tk-bulk-ends") && !html.contains("tk-bulk-not-sheet"));
}

#[test]
fn bulk_endpoint_command_arguments() {
    let ids = vec!["SHEET-9".to_string(), "SHEET-10".to_string()];
    assert_eq!(
        api::ws_sheet_edit_many_args(&ids, "to", Some("MON-09")),
        serde_json::json!({ "cableIds": ["SHEET-9", "SHEET-10"], "field": "to", "value": "MON-09" })
    );
    assert_eq!(
        api::ws_sheet_edit_many_args(&ids, "from", None),
        serde_json::json!({ "cableIds": ["SHEET-9", "SHEET-10"], "field": "from", "value": null })
    );
}
