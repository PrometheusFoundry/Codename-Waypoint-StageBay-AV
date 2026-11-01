//! Native tests: components are rendered to HTML strings via Leptos SSR.
use cablepath_app_dto::{CalculationResultDto, FindingDto, SeverityDto};
use cablepath_desktop_ui::components::{Breakdown, FindingsPanel};
use cablepath_desktop_ui::format::format_metres;
use leptos::prelude::*;

fn load(s: &str) -> CalculationResultDto {
    serde_json::from_str(s).unwrap()
}
fn resolved() -> CalculationResultDto {
    load(include_str!("../fixtures/resolved.json"))
}
fn unresolved() -> CalculationResultDto {
    load(include_str!("../fixtures/unresolved.json"))
}

/// Text of the element carrying `data-testid=id` (tags stripped).
fn cell(html: &str, id: &str) -> String {
    let at = html.find(&format!("data-testid=\"{id}\"")).expect(id);
    let rest = &html[at..];
    let start = rest.find('>').unwrap() + 1;
    let end = rest.find("</strong>").unwrap();
    let mut out = String::new();
    let mut in_tag = false;
    for c in rest[start..end].chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    out
}

#[test]
fn format_metres_cases() {
    assert_eq!(format_metres(0), "0.000 m");
    assert_eq!(format_metres(1), "0.000 m");
    assert_eq!(format_metres(25_900_000), "25.900 m");
    assert_eq!(format_metres(999_999), "1.000 m"); // rounds half away from zero
    assert_eq!(format_metres(1_499), "0.001 m");
    assert_eq!(format_metres(1_500), "0.002 m");
    assert_eq!(format_metres(-1_500), "-0.002 m");
    assert_eq!(format_metres(-1), "0.000 m");
    assert_eq!(format_metres(i64::MIN), "-9223372036854.776 m");
}

#[test]
fn breakdown_resolved() {
    let html = view! { <Breakdown result=resolved() /> }.to_html();
    assert_eq!(cell(&html, "required-length"), "25.900 m");
    assert!(cell(&html, "selected-stock").starts_with("30.000 m"));
    assert!(!html.contains("UNRESOLVED"));
    let (s1, s2, v, sl) = (
        html.find("segment S1").unwrap(),
        html.find("segment S2").unwrap(),
        html.find("Vertical rise").unwrap(),
        html.find("Slack").unwrap(),
    );
    assert!(s1 < s2 && s2 < v && v < sl, "core order");
}

#[test]
fn breakdown_unresolved() {
    let html = view! { <Breakdown result=unresolved() /> }.to_html();
    for id in ["measured-path", "required-length", "selected-stock"] {
        let t = cell(&html, id);
        assert_eq!(t, "UNRESOLVED", "{id}");
        assert!(!t.chars().any(|c| c.is_ascii_digit()) && !t.contains(" m"));
    }
    assert!(html.contains("role=\"alert\""));
    assert!(html.contains("SEGMENT_UNRESOLVED"));
    assert!(!html.contains("RULE_NOT_APPROVED"));
}

#[test]
fn findings_order() {
    let mk = |severity, code: &str| FindingDto {
        severity,
        code: code.into(),
        subject: "x".into(),
        message: "m".into(),
    };
    use SeverityDto::*;
    let f = vec![
        mk(Info, "I1"),
        mk(Warning, "W1"),
        mk(Error, "E1"),
        mk(Warning, "W2"),
        mk(Error, "E2"),
        mk(Info, "I2"),
    ];
    let html = view! { <FindingsPanel findings=f /> }.to_html();
    let pos: Vec<usize> = ["E1", "E2", "W1", "W2", "I1", "I2"]
        .iter()
        .map(|c| {
            html.find(&format!("<code>{c}</code>"))
                .unwrap_or_else(|| panic!("{c}"))
        })
        .collect();
    assert!(pos.windows(2).all(|w| w[0] < w[1]), "{pos:?}");
}

// ---- DT-014 additions (append only) ----

use cablepath_desktop_ui::components::{App, AppView, RouteEntry, RouteList};

fn stock_invalid() -> CalculationResultDto {
    load(include_str!("../fixtures/stock-invalid.json"))
}

fn entry(r: CalculationResultDto) -> RouteEntry {
    RouteEntry {
        route_id: r.route_id.clone(),
        label: r.route_id.clone(),
        result: r,
    }
}

#[test]
fn not_resolved_result_with_numbers_still_shows_marker_and_blockers() {
    let r = stock_invalid();
    assert!(!r.resolved && r.required_length_um.is_some());
    let html = view! { <Breakdown result=r /> }.to_html();
    // The numbers are the core's, but they are flagged.
    assert_eq!(cell(&html, "required-length"), "18.400 m");
    assert!(html.contains("data-testid=\"not-resolved\""));
    assert!(html.contains("NOT RESOLVED"));
    assert!(html.contains("role=\"alert\""));
    assert!(html.contains("STOCK_CATALOG_INVALID"));
}

#[test]
fn resolved_result_has_no_not_resolved_marker() {
    let html = view! { <Breakdown result=resolved() /> }.to_html();
    assert!(!html.contains("not-resolved") && !html.contains("NOT RESOLVED"));
    assert!(!html.contains("role=\"alert\""));
}

#[test]
fn inconsistent_resolved_flag_renders_unresolved() {
    let mut r = resolved();
    r.required_length_um = None;
    assert!(r.resolved);
    let html = view! { <Breakdown result=r.clone() /> }.to_html();
    assert_eq!(cell(&html, "required-length"), "UNRESOLVED");
    assert!(html.contains("NOT RESOLVED"));
    assert!(html.contains("role=\"alert\""));
    let list = view! {
        <RouteList
            entries=vec![entry(r)]
            selected=Signal::derive(|| None)
            on_select=Callback::new(|_| {})
        />
    }
    .to_html();
    assert!(list.contains("UNRESOLVED") && !list.contains("Resolved"));
}

#[test]
fn route_badge_follows_resolved_rule() {
    let list = view! {
        <RouteList
            entries=vec![entry(resolved()), entry(stock_invalid())]
            selected=Signal::derive(|| None)
            on_select=Callback::new(|_| {})
        />
    }
    .to_html();
    assert_eq!(list.matches("UNRESOLVED").count(), 1);
    assert_eq!(list.matches(">Resolved<").count(), 1);
}

#[test]
fn unresolved_segment_is_a_row_with_unresolved_instead_of_a_length() {
    let html = view! { <Breakdown result=unresolved() /> }.to_html();
    let at = html
        .find("data-testid=\"unresolved-segment\"")
        .expect("row");
    let row = &html[at..at + html[at..].find("</li>").unwrap()];
    assert!(row.contains("S2") && row.contains("synthetic.dxf#S2"));
    assert!(row.contains("UNRESOLVED") && row.contains("spline not supported"));
    assert!(!row.contains(" m<"));
}

#[test]
fn source_cells_show_ids_and_human_rule_kind() {
    let html = view! { <Breakdown result=resolved() /> }.to_html();
    assert!(html.contains("S1") && html.contains("synthetic.dxf#S1"));
    assert!(html.contains("V1") && html.contains("Vertical transition r1"));
    assert!(html.contains("SL1") && html.contains("Slack r1"));
    assert!(!html.contains("VerticalTransition"));
}

#[test]
fn app_shows_synthetic_banner_and_engine_version() {
    let html = view! { <App /> }.to_html();
    assert!(html.contains("SYNTHETIC SAMPLE DATA"));
    assert!(html.contains("Engine 0.1.0"));
}

#[test]
fn app_view_error_path_shows_alert_and_no_data() {
    let html =
        view! { <AppView entries=Vec::new() synthetic=false error=Some("boom".to_string()) /> }
            .to_html();
    assert!(html.contains("role=\"alert\"") && html.contains("boom"));
    assert!(!html.contains("SYNTHETIC SAMPLE DATA"));
}

#[test]
fn api_parse_rejects_result_missing_a_length_key() {
    use cablepath_desktop_ui::api::parse_result;
    let ok = include_str!("../fixtures/unresolved.json");
    assert!(parse_result(ok).is_ok());
    let bad = ok.replace("required_length_um", "required_length_x");
    assert!(parse_result(&bad).is_err());
}
