//! Validation panel (spec §12, stage 12a): the core's issues shown with
//! severity, object, correction and a fix button; top bar status. SSR.
#![recursion_limit = "512"]
use cablepath_app_dto::{SeverityDto, ValidationIssueDto};
use cablepath_desktop_ui::validation_ui::{
    SeverityFilter, ValidationSection, counts, fix_label, status_text,
};
use leptos::prelude::*;

fn issue(
    sev: SeverityDto,
    code: &str,
    kind: &str,
    id: Option<&str>,
    fix: &str,
) -> ValidationIssueDto {
    ValidationIssueDto {
        id: format!("{code}:{}", id.unwrap_or(kind)),
        severity: sev,
        code: code.into(),
        object_kind: kind.into(),
        object_id: id.map(str::to_string),
        message: format!("message {code}"),
        action: format!("action {code}"),
        fix: fix.into(),
        disposition: None,
    }
}

fn sample() -> Vec<ValidationIssueDto> {
    vec![
        issue(
            SeverityDto::Error,
            "DRAWING_UNCALIBRATED",
            "drawing",
            Some("venue.dxf"),
            "open_drawing",
        ),
        issue(
            SeverityDto::Warning,
            "CABLE_TYPE_MISSING",
            "route",
            Some("C-001"),
            "open_route",
        ),
        issue(
            SeverityDto::Warning,
            "SHEET_ITEM_NO_ROUTE",
            "sheet_line",
            Some("SHEET-9"),
            "trace_line",
        ),
        issue(SeverityDto::Error, "PROJECT_FILE", "project", None, "none"),
        issue(
            SeverityDto::Info,
            "ROUTE_NO_SHEET_REF",
            "route",
            Some("C-002"),
            "open_route",
        ),
    ]
}

#[test]
fn counts_and_the_status_chip_follow_the_issues() {
    let v = sample();
    assert_eq!(counts(&v), (2, 2, 1));
    assert_eq!(
        status_text(&v),
        (
            "Validation \u{b7} 2 err. \u{b7} 2 avert.".to_string(),
            "bad"
        )
    );
    assert_eq!(
        status_text(&v[1..3]),
        ("Validation \u{b7} 2 avert.".to_string(), "warn")
    );
    assert_eq!(status_text(&v[4..]), ("Validation OK".to_string(), "ok"));
    assert_eq!(status_text(&[]).1, "ok");
    assert!(SeverityFilter::Errors.matches(SeverityDto::Error));
    assert!(!SeverityFilter::Errors.matches(SeverityDto::Info));
    assert_eq!(fix_label("trace_line"), Some("Tracer"));
    assert_eq!(fix_label("none"), None);
}

#[test]
fn the_panel_lists_each_issue_with_object_correction_and_fix() {
    let html = view! { <ValidationSection issues=Some(Signal::stored(sample())) on_fix=Callback::new(|_| {}) /> }
        .to_html();
    assert_eq!(
        html.matches("data-testid=\"validation-issue\"").count(),
        5,
        "{html}"
    );
    assert!(html.contains("2 erreur(s) \u{b7} 2 avertissement(s) \u{b7} 1 info(s)"));
    for t in [
        "Plan venue.dxf",
        "C\u{e2}ble C-001",
        "Ligne de feuille SHEET-9",
        ">Projet<",
        "action CABLE_TYPE_MISSING",
        "message PROJECT_FILE",
    ] {
        assert!(html.contains(t), "{t}: {html}");
    }
    // One fix button per issue that has one (PROJECT_FILE has none).
    assert_eq!(html.matches("data-testid=\"validation-fix\"").count(), 4);
    assert!(html.contains("data-fix=\"trace_line\"") && html.contains(">Tracer<"));
    assert!(html.contains("class=\"v-issue error\"") && html.contains("class=\"v-issue info\""));
    // Clean project and no project.
    let html = view! { <ValidationSection issues=Some(Signal::stored(Vec::new())) on_fix=Callback::new(|_| {}) /> }
        .to_html();
    assert!(html.contains("data-testid=\"validation-clean\""));
    let html = view! { <ValidationSection issues=None on_fix=Callback::new(|_| {}) /> }.to_html();
    assert!(html.contains("Ouvrez un projet") && !html.contains("validation-list"));
}
