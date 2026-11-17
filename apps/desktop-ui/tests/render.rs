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
    // Whole millimetres keep three decimals.
    assert_eq!(format_metres(0), "0.000 m");
    assert_eq!(format_metres(25_900_000), "25.900 m");
    assert_eq!(format_metres(1_000), "0.001 m");
    assert_eq!(format_metres(-1_500_000), "-1.500 m");
    // Anything else shows every micrometre, never rounded.
    assert_eq!(format_metres(25_000_400), "25.000400 m");
    assert_eq!(format_metres(400), "0.000400 m");
    assert_eq!(format_metres(1), "0.000001 m");
    assert_eq!(format_metres(-1), "-0.000001 m");
    assert_eq!(format_metres(999_999), "0.999999 m");
    assert_eq!(format_metres(1_499), "0.001499 m");
    assert_eq!(format_metres(i64::MIN), "-9223372036854.775808 m");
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

// ---- PR #1 review fixes ----

use cablepath_app_dto::{RouteSummary, StockSelectionDto, UnresolvedSegmentDto};
use cablepath_desktop_ui::api::calculate_route_args;
use cablepath_desktop_ui::components::{any_synthetic, shows_resolved};

#[test]
fn shows_resolved_accepts_the_resolved_fixture() {
    assert!(shows_resolved(&resolved()));
}

#[test]
fn shows_resolved_needs_the_resolved_flag() {
    let mut r = resolved();
    r.resolved = false;
    assert!(!shows_resolved(&r));
}

#[test]
fn shows_resolved_needs_required_length() {
    let mut r = resolved();
    r.required_length_um = None;
    assert!(!shows_resolved(&r));
}

#[test]
fn shows_resolved_needs_measured_path() {
    let mut r = resolved();
    r.measured_path_um = None;
    assert!(!shows_resolved(&r));
}

#[test]
fn shows_resolved_needs_selected_stock() {
    let mut r = resolved();
    r.stock = StockSelectionDto::Unresolved;
    assert!(!shows_resolved(&r));
}

#[test]
fn shows_resolved_needs_no_unresolved_segments() {
    let mut r = resolved();
    r.unresolved_segments.push(UnresolvedSegmentDto {
        segment_id: "SX".into(),
        source: "x".into(),
        reason: "r".into(),
    });
    assert!(!shows_resolved(&r));
}

#[test]
fn shows_resolved_needs_no_error_finding() {
    let mut r = resolved();
    r.findings.push(FindingDto {
        severity: SeverityDto::Error,
        code: "E".into(),
        subject: "x".into(),
        message: "m".into(),
    });
    assert!(!shows_resolved(&r));
}

#[test]
fn banner_follows_the_synthetic_flag_not_the_label() {
    let mk = |synthetic| RouteSummary {
        route_id: "R".into(),
        label: "Lobby feed".into(),
        synthetic,
    };
    assert!(!any_synthetic(&[]));
    assert!(!any_synthetic(&[mk(false)]));
    assert!(any_synthetic(&[mk(false), mk(true)]));
}

// shortcut: routeId is pinned on the UI side only, the real IPC is covered by the manual window check; upgrade when a scripted window test exists
#[test]
fn calculate_route_ipc_key_is_route_id_camel_case() {
    assert_eq!(
        calculate_route_args("R-001").to_string(),
        r#"{"routeId":"R-001"}"#
    );
}

#[test]
fn route_summary_requires_the_synthetic_key() {
    use cablepath_desktop_ui::api::parse_route_list;
    assert!(parse_route_list(r#"[{"route_id":"R","label":"L","synthetic":true}]"#).is_ok());
    assert!(parse_route_list(r#"[{"route_id":"R","label":"L"}]"#).is_err());
}

// --- Project toolbar ---

use cablepath_app_dto::ProjectSnapshotDto;
use cablepath_desktop_ui::api::{parse_snapshot, project_path_args};
use cablepath_desktop_ui::components::{ProjectAction, ProjectToolbar, entries_from_snapshot};

fn toolbar_full(
    available: bool,
    path: &str,
    active: Option<&str>,
    error: Option<&str>,
    busy: bool,
) -> String {
    let path = RwSignal::new(path.to_string());
    let active = active.map(str::to_string);
    let error = error.map(str::to_string);
    view! {
        <ProjectToolbar
            available=available
            path=path
            active_path=Signal::derive(move || active.clone())
            error=Signal::derive(move || error.clone())
            busy=Signal::derive(move || busy)
            on_action=Callback::new(|_: (ProjectAction, String)| {})
        />
    }
    .to_html()
}

fn toolbar_html(available: bool, active: Option<&str>, error: Option<&str>) -> String {
    toolbar_full(available, "", active, error, false)
}

#[test]
fn toolbar_is_absent_without_a_backend() {
    let html = toolbar_html(false, None, None);
    assert!(!html.contains("project-toolbar"));
    assert!(!html.contains("New project"));
}

#[test]
fn toolbar_offers_the_three_actions_and_names_the_sample_when_nothing_is_open() {
    let html = toolbar_html(true, None, None);
    for label in ["New project", "Open project", "Save synthetic demo"] {
        assert!(html.contains(label), "{label}");
    }
    assert!(html.contains("built-in synthetic sample"));
    assert!(!html.contains("data-testid=\"project-error\""));
}

#[test]
fn toolbar_shows_the_active_project_path() {
    let html = toolbar_html(true, Some("C:/tmp/demo.cablepath"), None);
    assert!(html.contains("Active project: C:/tmp/demo.cablepath"));
}

#[test]
fn toolbar_shows_errors_as_an_alert() {
    let msg = "not a project path (must end in .cablepath): C:/tmp/x";
    let html = toolbar_html(true, None, Some(msg));
    let at = html
        .find("data-testid=\"project-error\"")
        .expect("error element");
    assert!(html[..at].rfind("role=\"alert\"").is_some());
    assert!(html.contains(msg));
}

#[test]
fn project_actions_map_to_the_tauri_commands_and_path_key() {
    assert_eq!(ProjectAction::New.command(), "create_project");
    assert_eq!(ProjectAction::Open.command(), "open_project");
    assert_eq!(ProjectAction::SaveDemo.command(), "save_synthetic_demo");
    assert_eq!(
        project_path_args("C:/p/a.cablepath"),
        serde_json::json!({ "path": "C:/p/a.cablepath" })
    );
}

#[test]
fn toolbar_keeps_the_typed_path_when_an_error_is_shown() {
    let html = toolbar_full(
        true,
        "C:/tmp/typo.txt",
        None,
        Some("not a project path"),
        false,
    );
    assert!(html.contains("value=\"C:/tmp/typo.txt\""), "{html}");
}

#[test]
fn toolbar_buttons_are_disabled_while_a_call_is_in_flight() {
    let busy = toolbar_full(true, "", None, None, true);
    assert_eq!(busy.matches("disabled").count(), 3, "{busy}");
    let idle = toolbar_full(true, "", None, None, false);
    assert!(!idle.contains("disabled"));
}

fn snap(ids: &[&str], result_ids: &[&str]) -> ProjectSnapshotDto {
    let base = resolved();
    ProjectSnapshotDto {
        routes: ids
            .iter()
            .map(|id| RouteSummary {
                route_id: id.to_string(),
                label: format!("SYNTHETIC: {id}"),
                synthetic: true,
            })
            .collect(),
        results: result_ids
            .iter()
            .map(|id| CalculationResultDto {
                route_id: id.to_string(),
                ..base.clone()
            })
            .collect(),
    }
}

#[test]
fn snapshot_entries_pair_routes_and_results_in_order() {
    let (entries, synthetic) =
        entries_from_snapshot(snap(&["R-1", "R-2"], &["R-1", "R-2"])).unwrap();
    assert!(synthetic);
    let ids: Vec<&str> = entries.iter().map(|e| e.route_id.as_str()).collect();
    assert_eq!(ids, ["R-1", "R-2"]);
    assert_eq!(entries[1].result.route_id, "R-2");
}

#[test]
fn snapshot_with_mismatched_results_is_an_error_not_a_guess() {
    assert!(entries_from_snapshot(snap(&["R-1", "R-2"], &["R-1"])).is_err());
    assert!(entries_from_snapshot(snap(&["R-1", "R-2"], &["R-2", "R-1"])).is_err());
}

#[test]
fn snapshot_parse_requires_both_lists() {
    assert!(parse_snapshot(r#"{"routes": []}"#).is_err());
    assert_eq!(
        parse_snapshot(r#"{"routes": [], "results": []}"#).unwrap(),
        ProjectSnapshotDto {
            routes: vec![],
            results: vec![]
        }
    );
}
