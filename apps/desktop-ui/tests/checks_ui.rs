//! Equipment checks view (SSR, synthetic data).
use cablepath_app_dto::checks::*;
use cablepath_desktop_ui::checks_ui::*;
use leptos::prelude::*;

fn finding(sev: &str, rule: &str, subject: &str) -> CheckFindingDto {
    CheckFindingDto {
        severity: sev.into(),
        rule_id: rule.into(),
        rule_version: 1,
        subject: subject.into(),
        message: format!("message {subject}"),
        ..Default::default()
    }
}

fn data() -> ChecksDto {
    ChecksDto {
        ruleset: "COMPAT-2027-01-01".into(),
        devices: 2,
        patches: 1,
        findings: vec![
            finding("error", "COMPAT-RACK", "rack:R1"),
            finding("warning", "COMPAT-X", "patch:1"),
            CheckFindingDto {
                accepted_by: Some("vera".into()),
                reason: Some("vu sur place".into()),
                ..finding("accepted", "COMPAT-X", "patch:2")
            },
        ],
        dependencies: vec![DependencyDto {
            device_id: "mic".into(),
            device_name: "Micro".into(),
            downstream: vec!["Cable C-12".into(), "Rack R1".into()],
        }],
    }
}

fn render(d: Option<ChecksDto>, err: Option<&str>) -> String {
    let d = RwSignal::new(d);
    let e = err.map(String::from);
    view! { <ChecksView data=d.into() error=Signal::derive(move || e.clone()) on_reload=Callback::new(|_| {}) /> }
        .to_html()
}

#[test]
fn findings_and_dependencies_are_listed_with_counts() {
    let h = render(Some(data()), None);
    assert_eq!(h.matches("checks-finding").count(), 3, "{h}");
    assert!(
        h.contains("COMPAT-RACK v1") && h.contains("COMPAT-2027-01-01"),
        "{h}"
    );
    assert!(
        h.contains("Cable C-12") && h.contains("Rack R1") && h.contains("Micro"),
        "{h}"
    );
    assert!(
        h.contains("1 erreurs") && h.contains("1 avertissements"),
        "{h}"
    );
    // an accepted finding names who accepted it and why, and is not shown as clean
    assert!(h.contains("vera: vu sur place"), "{h}");
    assert!(h.contains("data-severity=\"accepted\""));
}

#[test]
fn empty_results_say_so_and_loading_shows_before_the_first_answer() {
    let h = render(Some(ChecksDto::default()), None);
    assert!(
        h.contains("checks-none") && h.contains("checks-nodeps"),
        "{h}"
    );
    let h = render(None, None);
    assert!(h.contains("checks-loading"), "{h}");
    let h = render(None, Some("projet illisible"));
    assert!(
        h.contains("checks-error") && h.contains("projet illisible"),
        "{h}"
    );
}

#[test]
fn the_page_says_that_exceptions_are_not_stored_yet() {
    let h = render(Some(data()), None);
    assert!(h.contains("pas encore enregistr"), "{h}");
}

#[test]
fn an_unknown_severity_is_shown_as_it_is() {
    assert_eq!(severity_label("odd"), "odd");
    assert_eq!(severity_label("error"), "Erreur");
}
