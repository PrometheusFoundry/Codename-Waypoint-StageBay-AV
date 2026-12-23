//! Validation in the takeoff and before export (spec §12, stage 12b). SSR.
#![recursion_limit = "512"]
use cablepath_app_dto::{CalculationResultDto, SeverityDto, ValidationIssueDto};
use cablepath_desktop_ui::components::{
    BulkBar, ExportBody, ProjectCtl, RouteEntry, TakeoffCtl, TakeoffTable, issues_for, worst,
};
use cablepath_desktop_ui::format::UnitMode;
use leptos::prelude::*;

fn resolved() -> CalculationResultDto {
    serde_json::from_str(include_str!("../fixtures/resolved.json")).unwrap()
}

fn entry(id: &str) -> RouteEntry {
    let mut r = resolved();
    r.route_id = id.into();
    RouteEntry {
        route_id: id.into(),
        label: id.into(),
        from: Some("RACK-01".into()),
        to: Some("SPK".into()),
        cable_type: Some("XLR3".into()),
        connector: None,
        notes: String::new(),
        traced: true,
        sheet_length: None,
        drawing: None,
        result: r,
    }
}

fn issue(sev: SeverityDto, code: &str, id: &str) -> ValidationIssueDto {
    ValidationIssueDto {
        id: format!("{code}:{id}"),
        severity: sev,
        code: code.into(),
        object_kind: "route".into(),
        object_id: Some(id.into()),
        message: format!("{id} : {code}"),
        action: "corriger".into(),
        fix: "open_route".into(),
        disposition: None,
    }
}

fn sample() -> Vec<ValidationIssueDto> {
    vec![
        issue(SeverityDto::Error, "LENGTH_INSUFFICIENT", "C-1"),
        issue(SeverityDto::Warning, "ROUTE_ENDPOINT_MISSING", "C-1"),
        issue(SeverityDto::Info, "ROUTE_NO_SHEET_REF", "C-2"),
    ]
}

#[test]
fn each_cable_shows_its_worst_issue() {
    let v = sample();
    assert_eq!(issues_for(&v, "C-1").len(), 2);
    assert_eq!(worst(&issues_for(&v, "C-1")), Some(SeverityDto::Error));
    assert_eq!(worst(&issues_for(&v, "C-2")), Some(SeverityDto::Info));
    assert_eq!(worst(&issues_for(&v, "C-3")), None);
    let html = view! { <TakeoffTable entries=vec![entry("C-1"), entry("C-2"), entry("C-3")]
    units=Signal::stored(UnitMode::FeetInches) on_select=Callback::new(|_| {})
    issues=Signal::stored(v) /> }
    .to_html();
    assert_eq!(
        html.matches("data-testid=\"tk-row-validation\"").count(),
        2,
        "{html}"
    );
    assert!(html.contains("data-severity=\"error\"") && html.contains("data-severity=\"info\""));
    assert!(html.contains("C-1 : LENGTH_INSUFFICIENT"), "{html}");
    assert!(html.contains("2 probl\u{e8}me(s) de validation"));
    // Without issues (no project): no badge.
    let html =
        view! { <TakeoffTable entries=vec![entry("C-1")] units=Signal::stored(UnitMode::FeetInches)
        on_select=Callback::new(|_| {}) /> }
        .to_html();
    assert!(!html.contains("tk-row-validation"));
}

#[test]
fn the_bulk_bar_offers_to_validate_the_selection() {
    let ctl = TakeoffCtl {
        issues: Signal::stored(sample()),
        ..TakeoffCtl::inert()
    };
    let html = view! { <BulkBar entries=vec![entry("C-1")] selection=RwSignal::new(vec!["C-1".to_string()])
    ctl=ctl types=Vec::new() /> }
    .to_html();
    assert!(html.contains("data-testid=\"tk-validate\""), "{html}");
    assert!(html.contains("Valider la s\u{e9}lection"));
    // Results show only once asked.
    assert!(!html.contains("tk-validate-result"));
}

#[test]
fn the_bulk_bar_is_hidden_until_a_cable_is_ticked() {
    let bar = |ticked: Vec<String>| {
        let html = view! { <BulkBar entries=vec![entry("C-1")] selection=RwSignal::new(ticked)
        ctl=TakeoffCtl::inert() types=Vec::new() /> }
        .to_html();
        html[..html.find('>').unwrap()].to_string()
    };
    assert!(bar(Vec::new()).contains("bulk-bar hidden"));
    assert!(!bar(vec!["C-1".into()]).contains("hidden"));
}

#[test]
fn errors_need_a_go_ahead_before_export_and_warnings_do_not() {
    let ctl = ProjectCtl::inert(true, true);
    ctl.validation.set(sample());
    let html = view! { <ExportBody ctl=ctl /> }.to_html();
    assert!(html.contains("data-testid=\"export-validation\""), "{html}");
    assert!(html.contains("1 erreur(s) \u{b7} 1 avertissement(s)"));
    assert!(html.contains("C-1 : LENGTH_INSUFFICIENT"));
    assert!(html.contains("data-testid=\"export-accept-errors\""));
    let csv = html.find("data-testid=\"export-csv\"").unwrap();
    let tag = &html[html[..csv].rfind('<').unwrap()..csv + html[csv..].find('>').unwrap()];
    assert!(tag.contains("disabled"), "{tag}");
    // Warnings only: noted, never blocking.
    let ctl = ProjectCtl::inert(true, true);
    ctl.validation.set(sample()[1..].to_vec());
    let html = view! { <ExportBody ctl=ctl /> }.to_html();
    assert!(html.contains("ne bloquent pas l'export"), "{html}");
    assert!(!html.contains("export-accept-errors"));
    let csv = html.find("data-testid=\"export-csv\"").unwrap();
    let tag = &html[html[..csv].rfind('<').unwrap()..csv + html[csv..].find('>').unwrap()];
    assert!(!tag.contains("disabled"), "{tag}");
}
