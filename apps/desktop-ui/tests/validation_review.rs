//! Accepting validation warnings (stage 12c, implementation plan §7):
//! reviewer and reason in the panel, the history, accepted warnings in the
//! chip, the takeoff badges and the export summary. SSR.
#![recursion_limit = "512"]
use cablepath_app_dto::{
    CalculationResultDto, SeverityDto, ValidationDispositionDto, ValidationHistoryDto,
    ValidationIssueDto,
};
use cablepath_desktop_ui::components::{ExportBody, ProjectCtl, RouteEntry, TakeoffTable};
use cablepath_desktop_ui::format::UnitMode;
use cablepath_desktop_ui::validation_ui::{
    ValidationReview, ValidationSection, accepted_count, open_counts, status_text, warnings_text,
};
use leptos::prelude::*;

fn issue(sev: SeverityDto, code: &str, id: &str, accepted: bool) -> ValidationIssueDto {
    ValidationIssueDto {
        id: format!("{code}:{id}"),
        severity: sev,
        code: code.into(),
        object_kind: "route".into(),
        object_id: Some(id.into()),
        message: format!("message {code} {id}"),
        action: format!("action {code}"),
        fix: "open_route".into(),
        disposition: accepted.then(|| ValidationDispositionDto {
            reviewer: "Revue A".into(),
            reason: "Type confirm\u{e9} sur place".into(),
            accepted_at: "2026-12-01T04:00:00Z".into(),
        }),
    }
}

fn sample() -> Vec<ValidationIssueDto> {
    vec![
        issue(SeverityDto::Warning, "CABLE_TYPE_MISSING", "C-1", true),
        issue(SeverityDto::Warning, "CABLE_TYPE_MISSING", "C-2", false),
        issue(SeverityDto::Info, "STOCK_JOINED", "C-3", false),
    ]
}

fn history() -> Vec<ValidationHistoryDto> {
    vec![ValidationHistoryDto {
        issue_id: "CABLE_TYPE_MISSING:C-1".into(),
        code: "CABLE_TYPE_MISSING".into(),
        message: "message CABLE_TYPE_MISSING C-1".into(),
        action: "accepted".into(),
        reviewer: "Revue A".into(),
        reason: "Type confirm\u{e9} sur place".into(),
        recorded_at: "2026-12-01T04:00:00Z".into(),
    }]
}

fn review(open: Option<&str>, reviewer: &str) -> ValidationReview {
    let r = ValidationReview::inert();
    r.open.set(open.map(str::to_string));
    r.reviewer.set(reviewer.into());
    ValidationReview {
        history: Signal::stored(history()),
        ..r
    }
}

#[test]
fn accepted_warnings_count_apart_and_the_chip_turns_green() {
    let v = sample();
    assert_eq!(accepted_count(&v), 1);
    assert_eq!(open_counts(&v), (0, 1, 1));
    assert_eq!(
        warnings_text(&v),
        "2 avertissement(s) dont 1 accept\u{e9}(s)"
    );
    assert_eq!(status_text(&v).1, "warn");
    // All warnings accepted: OK.
    assert_eq!(
        status_text(&[v[0].clone(), v[2].clone()]),
        ("Validation OK".to_string(), "ok")
    );
}

#[test]
fn the_panel_accepts_a_warning_with_reviewer_and_reason() {
    let html = view! { <ValidationSection issues=Some(Signal::stored(sample())) on_fix=Callback::new(|_| {})
        review=review(Some("CABLE_TYPE_MISSING:C-2"), "") /> }
    .to_html();
    // Accepted warning: who, when, why, a withdraw button, a green card.
    assert!(
        html.contains("data-testid=\"validation-accepted\""),
        "{html}"
    );
    assert!(
        html.contains(
            "Accept\u{e9} par Revue A le 2026-12-01 04:00:00 : Type confirm\u{e9} sur place"
        ),
        "{html}"
    );
    assert!(html.contains("data-testid=\"validation-withdraw\""));
    assert!(html.contains("class=\"v-issue accepted\""));
    assert!(html.contains("data-accepted=\"true\""));
    // Open warning: its form is open; accept disabled without a reviewer.
    assert_eq!(html.matches("data-testid=\"validation-accept\"").count(), 1);
    assert!(html.contains("data-testid=\"validation-reviewer\""));
    assert!(html.contains("data-testid=\"validation-reason\""));
    let confirm = html
        .split("data-testid=\"validation-accept-confirm\"")
        .nth(1)
        .unwrap();
    assert!(
        confirm[..confirm.find('>').unwrap()].contains("disabled"),
        "{html}"
    );
    // Info: nothing to accept.
    assert_eq!(
        html.matches("data-testid=\"validation-accept\"").count()
            + html.matches("data-testid=\"validation-withdraw\"").count(),
        2
    );
    // Summary and history.
    assert!(
        html.contains(
            "0 erreur(s) \u{b7} 2 avertissement(s) dont 1 accept\u{e9}(s) \u{b7} 1 info(s)"
        )
    );
    assert!(html.contains("Historique des acceptations (1)"));
    assert_eq!(
        html.matches("data-testid=\"validation-history-row\"")
            .count(),
        1
    );

    // Withdraw form: reviewer only.
    let html = view! { <ValidationSection issues=Some(Signal::stored(sample())) on_fix=Callback::new(|_| {})
        review=review(Some("CABLE_TYPE_MISSING:C-1"), "Revue B") /> }
    .to_html();
    assert!(html.contains("data-testid=\"validation-withdraw-confirm\""));
    assert!(!html.contains("data-testid=\"validation-reason\""));
    // Read-only panel (no review handles): no accept buttons.
    let html = view! { <ValidationSection issues=Some(Signal::stored(sample())) on_fix=Callback::new(|_| {}) /> }
        .to_html();
    assert!(!html.contains("validation-accept") && !html.contains("validation-history"));
}

fn entry(id: &str) -> RouteEntry {
    let mut r: CalculationResultDto =
        serde_json::from_str(include_str!("../fixtures/resolved.json")).unwrap();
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

#[test]
fn takeoff_badges_and_export_summary_show_accepted_warnings() {
    let html = view! { <TakeoffTable entries=vec![entry("C-1"), entry("C-2")]
    units=Signal::stored(UnitMode::FeetInches) on_select=Callback::new(|_| {})
    issues=Signal::stored(sample()) /> }
    .to_html();
    assert!(html.contains("data-severity=\"accepted\""), "{html}");
    assert!(html.contains("data-severity=\"warning\""));
    assert!(html.contains("accept\u{e9} par Revue A"));

    let ctl = ProjectCtl::inert(true, true);
    ctl.validation.set(sample());
    let html = view! { <ExportBody ctl=ctl /> }.to_html();
    assert!(
        html.contains("0 erreur(s) \u{b7} 2 avertissement(s) dont 1 accept\u{e9}(s)"),
        "{html}"
    );
    assert!(html.contains("ne bloquent pas"));
    // Only accepted warnings: nothing open, green.
    ctl.validation.set(vec![sample()[0].clone()]);
    let html = view! { <ExportBody ctl=ctl /> }.to_html();
    assert!(
        html.contains("data-testid=\"export-validation\" class=\"chip ok\""),
        "{html}"
    );
}
