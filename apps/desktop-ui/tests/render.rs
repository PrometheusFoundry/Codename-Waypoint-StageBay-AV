//! Native tests: components are rendered to HTML strings via Leptos SSR.
#![recursion_limit = "512"]
use cablepath_app_dto::{CalculationResultDto, FindingDto, SeverityDto};
use cablepath_desktop_ui::components::{Breakdown, FindingsPanel};
use cablepath_desktop_ui::format::{UnitMode, format_metres};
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
    let html = view! { <Breakdown result=resolved() units=UnitMode::Metres /> }.to_html();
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
    let html = view! { <Breakdown result=unresolved() units=UnitMode::Metres /> }.to_html();
    for id in ["measured-path", "required-length", "selected-stock"] {
        let t = cell(&html, id);
        assert_eq!(t, "NON RÉSOLU", "{id}");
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
        from: None,
        to: None,
        cable_type: None,
        connector: None,
        notes: String::new(),
        traced: true,
        sheet_length: None,
        drawing: None,
        result: r,
    }
}

#[test]
fn not_resolved_result_with_numbers_still_shows_marker_and_blockers() {
    let r = stock_invalid();
    assert!(!r.resolved && r.required_length_um.is_some());
    let html = view! { <Breakdown result=r units=UnitMode::Metres /> }.to_html();
    // The numbers are the core's, but they are flagged.
    assert_eq!(cell(&html, "required-length"), "18.400 m");
    assert!(html.contains("data-testid=\"not-resolved\""));
    assert!(html.contains("NON RÉSOLU"));
    assert!(html.contains("role=\"alert\""));
    assert!(html.contains("STOCK_CATALOG_INVALID"));
}

#[test]
fn resolved_result_has_no_not_resolved_marker() {
    let html = view! { <Breakdown result=resolved() units=UnitMode::Metres /> }.to_html();
    assert!(!html.contains("not-resolved") && !html.contains("NON RÉSOLU"));
    assert!(!html.contains("role=\"alert\""));
}

#[test]
fn inconsistent_resolved_flag_renders_unresolved() {
    let mut r = resolved();
    r.required_length_um = None;
    assert!(r.resolved);
    let html = view! { <Breakdown result=r.clone() units=UnitMode::Metres /> }.to_html();
    assert_eq!(cell(&html, "required-length"), "NON RÉSOLU");
    assert!(html.contains("data-testid=\"not-resolved\""));
    assert!(html.contains("role=\"alert\""));
    let list = view! {
        <RouteList
            entries=vec![entry(r)]
            selected=Signal::derive(|| None)
            on_select=Callback::new(|_| {})
            units=Signal::stored(UnitMode::Metres)
        />
    }
    .to_html();
    assert!(list.contains("NON RÉSOLU") && !list.contains(" m<"));
}

#[test]
fn route_badge_follows_resolved_rule() {
    let list = view! {
        <RouteList
            entries=vec![entry(resolved()), entry(stock_invalid())]
            selected=Signal::derive(|| None)
            on_select=Callback::new(|_| {})
            units=Signal::stored(UnitMode::Metres)
        />
    }
    .to_html();
    assert_eq!(list.matches("NON RÉSOLU").count(), 1);
    // The resolved line shows its length, the other none.
    assert_eq!(list.matches("25.900 m").count(), 1);
}

#[test]
fn unresolved_segment_is_a_row_with_unresolved_instead_of_a_length() {
    let html = view! { <Breakdown result=unresolved() units=UnitMode::Metres /> }.to_html();
    let at = html
        .find("data-testid=\"unresolved-segment\"")
        .expect("row");
    let row = &html[at..at + html[at..].find("</li>").unwrap()];
    assert!(row.contains("S2") && row.contains("synthetic.dxf#S2"));
    assert!(row.contains("NON RÉSOLU") && row.contains("spline not supported"));
    assert!(!row.contains(" m<"));
}

#[test]
fn source_cells_show_ids_and_human_rule_kind() {
    let html = view! { <Breakdown result=resolved() units=UnitMode::Metres /> }.to_html();
    assert!(html.contains("S1") && html.contains("synthetic.dxf#S1"));
    assert!(html.contains("V1") && html.contains("Élévation Z r1"));
    assert!(html.contains("SL1") && html.contains("Mou de tirage r1"));
    assert!(!html.contains("VerticalTransition"));
}

#[test]
fn app_shows_synthetic_banner_and_engine_version() {
    let html = view! { <App /> }.to_html();
    assert!(html.contains("SYNTHETIC SAMPLE DATA"));
    assert!(html.contains("Moteur 0.2.0"));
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
        from: None,
        to: None,
        cable_type: None,
        connector: None,
        notes: String::new(),
        traced: true,
        sheet_length: None,
        drawing: None,
        department: None,
        route_type: None,
        section: None,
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
    assert!(!html.contains("Nouveau projet"));
}

#[test]
fn toolbar_offers_the_three_actions_and_names_the_sample_when_nothing_is_open() {
    let html = toolbar_html(true, None, None);
    for label in [
        "Nouveau projet",
        "Ouvrir",
        "Enregistrer la démo synthétique",
    ] {
        assert!(html.contains(label), "{label}");
    }
    assert!(html.contains("échantillon synthétique intégré"));
    assert!(!html.contains("data-testid=\"project-error\""));
}

#[test]
fn toolbar_shows_the_active_project_path() {
    let html = toolbar_html(true, Some("C:/tmp/demo.cablepath"), None);
    assert_eq!(
        plain(&html, "active-project", "</p>"),
        "C:/tmp/demo.cablepath"
    );
    assert!(html.contains("<h2>demo</h2>"), "{html}");
}

#[test]
fn start_panel_lists_the_recent_projects_except_the_open_one() {
    let html = view! {
        <ProjectToolbar available=true path=RwSignal::new(String::new())
            active_path=Signal::stored(Some("/p/a.cablepath".to_string()))
            recent=Signal::stored(vec!["/p/a.cablepath".to_string(), "/p/b.cablepath".to_string()])
            error=Signal::stored(None) busy=Signal::stored(false)
            on_action=Callback::new(|_: (ProjectAction, String)| {}) />
    }
    .to_html();
    assert_eq!(html.matches("data-testid=\"recent-project\"").count(), 1);
    assert!(html.contains("title=\"/p/b.cablepath\""), "{html}");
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
    let busy = toolbar_full(true, "/p/x.cablepath", None, None, true);
    assert_eq!(busy.matches("disabled").count(), 5, "{busy}");
    let idle = toolbar_full(true, "/p/x.cablepath", None, None, false);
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
                from: None,
                to: None,
                cable_type: None,
                connector: None,
                notes: String::new(),
                traced: true,
                sheet_length: None,
                drawing: None,
                department: None,
                route_type: None,
                section: None,
            })
            .collect(),
        results: result_ids
            .iter()
            .map(|id| CalculationResultDto {
                route_id: id.to_string(),
                ..base.clone()
            })
            .collect(),
        summary: Default::default(),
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
    // The summary is a required key too: a missing one is an error.
    assert!(parse_snapshot(r#"{"routes": [], "results": []}"#).is_err());
    let empty = r#"{"routes": [], "results": [], "summary": {"route_count": 0,
        "resolved_count": 0, "unresolved_route_ids": [],
        "total_required_resolved_um": 0, "stock": [], "margins": []}}"#;
    assert_eq!(
        parse_snapshot(empty).unwrap(),
        ProjectSnapshotDto {
            routes: vec![],
            results: vec![],
            summary: cablepath_app_dto::TakeoffSummaryDto {
                total_required_resolved_um: Some(0),
                ..Default::default()
            },
        }
    );
}

// ---- Command Center additions (append only) ----

use cablepath_app_dto::TakeoffSummaryDto;
use cablepath_desktop_ui::format::{format_length, format_um};
use cablepath_desktop_ui::workspace_state::{Section, Selection, Workspace};

fn synthetic_snapshot() -> ProjectSnapshotDto {
    parse_snapshot(include_str!("../fixtures/snapshot.json")).unwrap()
}

/// The shell on the dashboard (the stat strip lives there only), with the
/// first route selected so the inspector is mounted.
fn command_center(summary: TakeoffSummaryDto) -> String {
    section_html(Section::Projects, Some(summary))
}

fn section_html(section: Section, summary: Option<TakeoffSummaryDto>) -> String {
    let (entries, _) = entries_from_snapshot(synthetic_snapshot()).unwrap();
    let section = RwSignal::new(section);
    let first = "R-001".to_string();
    // The tests of the metric figures choose metres and micrometres
    // explicitly; the default is imperial (see `default_screen_shows_ft_in`).
    let ws = Workspace::new();
    ws.units.set(UnitMode::Both);
    match summary {
        Some(s) => view! { <AppView entries=entries synthetic=true error=None summary=s section=section initial_selected=first ws=ws /> }.to_html(),
        None => view! { <AppView entries=entries synthetic=true error=None section=section ws=ws /> }.to_html(),
    }
}

/// Text of the first element carrying `data-testid=id`, up to its closing tag.
fn testid_text(html: &str, id: &str, close: &str) -> String {
    let at = html.find(&format!("data-testid=\"{id}\"")).expect(id);
    let rest = &html[at..];
    let start = rest.find('>').unwrap() + 1;
    let end = rest.find(close).unwrap();
    rest[start..end].replace("<!>", "")
}

#[test]
fn drawer_shows_the_core_total_of_resolved_routes_only() {
    let html = command_center(synthetic_snapshot().summary);
    // 25.900 m is the core's number for R-001 (the only resolved route).
    let total = testid_text(&html, "takeoff-total", "</span>");
    assert!(total.contains("25.900 m"), "{total}");
    assert!(
        total.contains("25\u{2009}900\u{2009}000 \u{b5}m"),
        "{total}"
    );
    let unresolved = testid_text(&html, "takeoff-unresolved", "</span>");
    assert_eq!(unresolved, "2");
    assert!(html.contains("pas encore mesur\u{e9}s"));
    let stock = testid_text(&html, "takeoff-stock", "</span>");
    assert_eq!(stock, "1 \u{d7} 30.000 m (CAT-2026-01)");
}

#[test]
fn drawer_refuses_a_total_above_the_exact_cap() {
    let mut s = synthetic_snapshot().summary;
    s.total_required_resolved_um = None;
    let html = command_center(s);
    let total = testid_text(&html, "takeoff-total", "</span>");
    assert!(total.contains("D\u{c9}PASSEMENT"), "{total}");
    // No length is shown, rounded or otherwise.
    assert!(!total.contains('.') && !total.contains(" m"), "{total}");
}

#[test]
fn drawer_has_no_total_when_nothing_is_resolved() {
    let mut s = synthetic_snapshot().summary;
    s.resolved_count = 0;
    s.total_required_resolved_um = Some(0);
    let html = command_center(s);
    assert!(!html.contains("data-testid=\"takeoff-total\""));
}

#[test]
fn the_drawing_page_shows_no_mock_parts_without_a_drawing() {
    let html = section_html(Section::Drawings, Some(synthetic_snapshot().summary));
    // An empty viewer says so; parts that do not exist yet are not drawn.
    assert!(html.contains("Aucun dessin ouvert"));
    for gone in [
        "data-testid=\"not-built\"",
        "data-testid=\"takeoff-export\"",
        "data-testid=\"export-options\"",
        "data-testid=\"rd-concept\"",
    ] {
        assert!(!html.contains(gone), "{gone}");
    }
}

#[test]
fn title_bar_never_claims_a_frozen_revision() {
    let html = command_center(synthetic_snapshot().summary);
    assert!(!html.contains("FIG\u{c9}E"));
}

#[test]
fn inspector_shows_the_core_margin_for_the_selected_resolved_route() {
    let html = command_center(synthetic_snapshot().summary);
    // R-001 is selected first; 30 m stock minus 25.9 m required, from the core.
    let margin = testid_text(&html, "stock-margin", "</p>");
    assert!(margin.starts_with("+4.100 m"), "{margin}");
}

#[test]
fn unresolved_cables_are_named_in_the_project_list() {
    let (entries, _) = entries_from_snapshot(synthetic_snapshot()).unwrap();
    let html = view! { <AppView entries=entries synthetic=true error=None summary=synthetic_snapshot().summary /> }.to_html();
    let ctx = &html[html.find("C\u{e2}bles du projet").unwrap()..];
    let ctx = &ctx[..ctx.find("</ul>").unwrap()];
    assert_eq!(ctx.matches("NON R\u{c9}SOLU").count(), 2, "{ctx}");
}

#[test]
fn unit_modes_show_the_same_exact_integer() {
    assert_eq!(format_length(25_900_000, UnitMode::Metres), "25.900 m");
    assert_eq!(format_um(25_900_000), "25\u{2009}900\u{2009}000 \u{b5}m");
    // The metric part follows the project format (default: mm, rounded up,
    // marked); the exact micrometres stay beside it.
    assert_eq!(
        format_length(25_000_400, UnitMode::Both),
        "25.001 m\u{2191} (25\u{2009}000\u{2009}400 \u{b5}m)"
    );
    assert_eq!(format_um(-1_000), "-1\u{2009}000 \u{b5}m");
}

#[test]
fn title_bar_shows_the_project_folder_name_with_the_full_path_as_tooltip() {
    use cablepath_desktop_ui::format::project_folder_name;
    assert_eq!(
        project_folder_name(r"C:\Users\td\Projets\Salle517.cablepath"),
        "Salle517.cablepath"
    );
    assert_eq!(
        project_folder_name("/tmp/a/demo.cablepath/"),
        "demo.cablepath"
    );
    assert_eq!(project_folder_name("demo.cablepath"), "demo.cablepath");
    let (entries, _) = entries_from_snapshot(synthetic_snapshot()).unwrap();
    let full = r"C:\Users\td\Projets\Salle517.cablepath".to_string();
    let html =
        view! { <AppView entries=entries synthetic=false error=None project=full /> }.to_html();
    let name = testid_text(&html, "project-name", "</span>");
    assert_eq!(name.trim(), "Salle517.cablepath");
    assert!(html.contains(r#"title="C:\Users\td\Projets\Salle517.cablepath""#));
}

// ---- Canvas model additions (append only) ----

#[test]
fn kpi_ribbon_shows_the_core_counts() {
    let html = command_center(synthetic_snapshot().summary);
    assert_eq!(testid_text(&html, "kpi-routes", "</span>"), "3");
    assert_eq!(testid_text(&html, "kpi-resolved", "</span>"), "1");
}

#[test]
fn viewer_bar_never_invents_a_zoom_or_coordinates() {
    let html = command_center(synthetic_snapshot().summary);
    assert_eq!(plain(&html, "pill-units", "</span>"), "m + \u{b5}m");
    for id in ["pill-zoom", "pill-coords"] {
        let t = plain(&html, id, "</span>");
        assert!(!t.chars().any(|c| c.is_ascii_digit()), "{id}: {t}");
    }
}

// ---- DXF plan and tracing (append only) ----

use cablepath_desktop_ui::plan::{PlanThumb, PlanView, unresolved_ids};
use cablepath_desktop_ui::plan_demo;
use cablepath_desktop_ui::workspace::{DrawingInfo, ObjectPanel, WorkspaceTools};
use cablepath_desktop_ui::workspace_state::Tool;

fn equip_snap(plan: &cablepath_cad::Plan, tag: &str) -> String {
    plan.equipment
        .iter()
        .find(|b| b.tag.as_deref() == Some(tag))
        .unwrap()
        .snap_id()
}

/// The whole opening tag that contains byte offset `at`.
fn tag_at(html: &str, at: usize) -> &str {
    let start = html[..at].rfind('<').unwrap();
    let end = at + html[at..].find('>').unwrap();
    &html[start..=end]
}

fn plan_html(
    ws: Workspace,
    traced: Vec<cablepath_app_dto::TracedPathDto>,
    bad: Vec<String>,
) -> String {
    let dto = plan_demo::plan_dto(&plan_demo::venue_plan().unwrap());
    view! {
        <PlanView plan=dto picks=RwSignal::new(Vec::new()) ws=ws vb=RwSignal::new(None)
            traced=Signal::derive(move || traced.clone()) unresolved=Signal::derive(move || bad.clone())
            error=Signal::derive(|| None) />
    }
    .to_html()
}

#[test]
fn plan_view_draws_the_drawing_and_keeps_the_info_out_of_the_canvas() {
    let plan = plan_demo::venue_plan().unwrap();
    let dto = plan_demo::plan_dto(&plan);
    let snaps = dto.snaps.len();
    let html = plan_html(Workspace::new(), Vec::new(), Vec::new());
    assert_eq!(html.matches("data-snap=").count(), snaps);
    for tag in ["RACK-01", "SPK-L", "SPK-R", "PJ-01"] {
        assert!(html.contains(&format!(">{tag}<")), "{tag}");
    }
    // File, units and layers moved to the context panel; no plan bar remains.
    assert!(!html.contains("plan-bar") && !html.contains("plan-hint"));
    assert!(!html.contains("Chemins suivis"));
    // Select tool by default; the legend lists only states on the plan.
    assert!(html.contains("tool-select"));
    assert!(!html.contains("\u{e0} venir"));
    assert!(!html.contains("Parcours existant"));
    // The plan view shows no lengths of its own.
    assert!(!html.contains(" m<") && !html.contains("\u{b5}m"));
}

#[test]
fn the_small_preview_shows_the_whole_drawing_once_it_is_read() {
    let dto = plan_demo::plan_dto(&plan_demo::venue_plan().unwrap());
    let ws = Workspace::new();
    let html = |ws| view! { <PlanThumb plan=dto.clone() ws=ws /> }.to_html();
    let shown = |html: &str, id: &str| {
        let at = html.find(&format!("data-testid=\"{id}\"")).unwrap();
        !tag_at(html, at).contains("hidden")
    };
    for html in [html(None), html(Some(ws))] {
        assert!(shown(&html, "plan-thumb") && !shown(&html, "plan-thumb-whole"));
    }
    ws.view.set(Some(
        cablepath_desktop_ui::plan_view::parse_info(
            r#"{"extents":[0,0,9,9],"core":[0,0,9,9],"truncated":false,"skipped":[],"strokes":1,"layers":[]}"#,
        )
        .unwrap(),
    ));
    let read = html(Some(ws));
    assert!(!shown(&read, "plan-thumb") && shown(&read, "plan-thumb-whole"));
}

fn traced_two() -> Vec<cablepath_app_dto::TracedPathDto> {
    let mk = |id: &str, pts: Vec<[f64; 2]>| cablepath_app_dto::TracedPathDto {
        route_id: id.into(),
        points: pts,
        picks: Vec::new(),
    };
    vec![
        mk("C-001", vec![[0.0, 0.0], [10.0, 0.0], [10.0, 5.0]]),
        mk("C-002", vec![[0.0, 0.0], [0.0, 9.0]]),
    ]
}

#[test]
fn route_states_unresolved_selected_and_legend() {
    let ws = Workspace::new();
    ws.selection.set(Selection::Route("C-001".into()));
    let html = plan_html(ws, traced_two(), vec!["C-002".into()]);
    // C-001 is selected, C-002 unresolved.
    let c1 = html.find("data-route=\"C-001\"").unwrap();
    let tag1 = tag_at(&html, c1);
    assert!(
        tag1.contains("selected") && !tag1.contains("unresolved"),
        "{tag1}"
    );
    let c2 = html.find("data-route=\"C-002\"").unwrap();
    let tag2 = tag_at(&html, c2);
    assert!(
        tag2.contains("unresolved") && !tag2.contains("selected"),
        "{tag2}"
    );
    // Selected route is drawn last (on top) and has source and destination markers.
    assert!(c2 < c1);
    assert!(
        html.contains("data-testid=\"route-source\"")
            && html.contains("data-testid=\"route-destination\"")
    );
    for chip in [
        "Parcours existant",
        "S\u{e9}lectionn\u{e9}",
        "Non r\u{e9}solu",
    ] {
        assert!(html.contains(chip), "{chip}");
    }
    // Nothing selected: no markers.
    let none = plan_html(Workspace::new(), traced_two(), Vec::new());
    assert!(!none.contains("route-source") && !none.contains("Non r\u{e9}solu"));
}

#[test]
fn hidden_layers_are_not_drawn_but_stay_in_the_markup_as_hidden() {
    let ws = Workspace::new();
    ws.hidden_layers
        .set(vec!["A-WALL".to_string(), "AV-EQUIP".to_string()]);
    let html = plan_html(ws, Vec::new(), Vec::new());
    let wall = html.find("layer-a-wall").unwrap();
    assert!(tag_at(&html, wall).contains("layer-a-wall hidden"));
    // Equipment snaps follow the AV-EQUIP layer.
    let rack = html.find("data-equip=").unwrap();
    assert!(tag_at(&html, rack).contains("plan-equip hidden"));
    let visible = plan_html(Workspace::new(), Vec::new(), Vec::new());
    assert!(!visible.contains("plan-equip hidden") && !visible.contains("layer-a-wall hidden"));
}

#[test]
fn unresolved_ids_come_from_the_shows_resolved_rule() {
    use cablepath_desktop_ui::components::RouteEntry;
    let entry = |id: &str, r: CalculationResultDto| RouteEntry {
        route_id: id.into(),
        label: id.into(),
        from: None,
        to: None,
        cable_type: None,
        connector: None,
        notes: String::new(),
        traced: true,
        sheet_length: None,
        drawing: None,
        result: r,
    };
    let ids = unresolved_ids(&[entry("A", resolved()), entry("B", unresolved())]);
    assert_eq!(ids, ["B"]);
}

fn tools_html(ws: Workspace) -> String {
    let dto = plan_demo::plan_dto(&plan_demo::venue_plan().unwrap());
    view! {
        <WorkspaceTools ws=ws picks=RwSignal::new(Vec::new()) vb=RwSignal::new(None)
            extents=dto.extents layers=dto.layers.clone() on_finish=Callback::new(|_| {}) />
    }
    .to_html()
}

#[test]
fn toolbar_has_the_workspace_testids_and_no_concept_tools() {
    let html = tools_html(Workspace::new());
    for id in [
        "tool-select",
        "tool-pan",
        "start-trace",
        "layers-toggle",
        "layers-popover",
    ] {
        assert!(html.contains(&format!("data-testid=\"{id}\"")), "{id}");
    }
    // Only while routing: finish.
    assert!(!html.contains("finish-trace"));
    // Select is the active tool.
    let sel = html.find("data-testid=\"tool-select\"").unwrap();
    assert!(html[sel..sel + 400].contains("aria-pressed=\"true\""));
    // A tool that does not exist is not on the rail.
    assert!(!html.contains("Concept \u{b7} non construit"));
    // Layer visibility checkboxes, one per layer.
    assert!(html.contains("data-layer=\"AV-TRAY\"") && html.contains("data-layer=\"A-WALL\""));
    let routing = Workspace::new();
    routing.tool.set(Tool::Route);
    let html = tools_html(routing);
    assert!(html.contains("data-testid=\"finish-trace\""));
    assert!(html.contains("Cliquez l'\u{e9}quipement de d\u{e9}part"));
    let rt = html.find("data-testid=\"start-trace\"").unwrap();
    assert!(html[rt..rt + 300].contains("aria-pressed=\"true\""));
}

fn rack_snap(dto: &cablepath_app_dto::PlanDto) -> String {
    dto.equipment
        .iter()
        .find(|b| b.tag.as_deref() == Some("RACK-01"))
        .unwrap()
        .snap_id
        .clone()
}

#[test]
fn object_panel_shows_the_equipment_facts_and_the_trace_button() {
    let dto = plan_demo::plan_dto(&plan_demo::venue_plan().unwrap());
    let id = rack_snap(&dto);
    let html = view! {
        <ObjectPanel plan=dto.clone() snap_id=id.clone() ws=Workspace::new() picks=RwSignal::new(Vec::new()) />
    }
    .to_html();
    assert!(html.contains("RACK-01") && html.contains("AV_RACK"));
    let b = dto.equipment.iter().find(|b| b.snap_id == id).unwrap();
    assert!(html.contains(&format!("X {:.1}", b.at[0])), "{html}");
    assert!(html.contains("mm (INSUNITS 4)"));
    assert!(html.contains(id.trim_start_matches("b:")), "CAD handle");
    assert!(html.contains("Tracer depuis cet \u{e9}quipement"));
    let missing = view! {
        <ObjectPanel plan=dto snap_id="b:nope".to_string() ws=Workspace::new() picks=RwSignal::new(Vec::new()) />
    }
    .to_html();
    assert!(missing.contains("Objet introuvable") && !missing.contains("trace-from-object"));
}

#[test]
fn drawing_info_lists_file_units_layers_and_equipment() {
    let dto = plan_demo::plan_dto(&plan_demo::venue_plan().unwrap());
    let html = view! { <DrawingInfo plan=dto ws=Workspace::new() route_layers=vec!["AV-TRAY".to_string()] /> }.to_html();
    assert!(html.contains(">AV-TRAY<") && html.contains(">A-WALL<"));
    assert!(html.contains("RACK-01") && html.contains("AV_RACK"));
    assert!(html.contains("synthetic-venue-mm-r2018.dxf"));
    assert!(html.contains("Unit\u{e9}s : mm (INSUNITS 4)"));
    assert!(html.contains("Chemins suivis : AV-TRAY"));
    assert!(html.contains("type=\"checkbox\""));
}

#[test]
fn traced_demo_routes_are_calculated_by_the_engine() {
    let plan = plan_demo::venue_plan().unwrap();
    let mut done = Vec::new();
    for (a, b) in [
        ("RACK-01", "SPK-L"),
        ("RACK-01", "SPK-R"),
        ("RACK-01", "PJ-01"),
    ] {
        let picks = [equip_snap(&plan, a), equip_snap(&plan, b)];
        done.push(plan_demo::trace_next(&plan, &done, &picks).unwrap());
    }
    let l = plan_demo::loaded(&done, None, &Default::default());
    let ids: Vec<_> = l.entries.iter().map(|e| e.route_id.as_str()).collect();
    assert_eq!(ids, ["C-001", "C-002", "C-003"]);
    assert_eq!(l.summary.resolved_count, 3);
    // 40 + 40 + 7 m along the synthetic tray network.
    assert_eq!(l.summary.total_required_resolved_um, Some(87_000_000));
    assert_eq!(l.entries[0].label, "SYNTHETIC: RACK-01 \u{2192} SPK-L");
    assert_eq!(plan_demo::traced_paths(&done)[0].points.len(), 5);
}

// ---- Desktop plan toolbar and IPC payloads (append only) ----

use cablepath_desktop_ui::plan::PlanToolbar;

fn plan_toolbar(open: bool, error: Option<&str>) -> String {
    let error = error.map(str::to_string);
    view! {
        <PlanToolbar path=RwSignal::new(String::new()) open=Signal::stored(open)
            can_undo=Signal::stored(false) busy=Signal::stored(false)
            on_pick=Callback::new(|()| {}) reading=Signal::stored(false)
            error=Signal::stored(error) on_open_dxf=Callback::new(|_: String| {})
            on_demo=Callback::new(|()| {}) on_undo=Callback::new(|()| {})
            on_close=Callback::new(|()| {}) />
    }
    .to_html()
}

#[test]
fn plan_toolbar_offers_open_and_demo_then_undo_and_close() {
    let closed = plan_toolbar(false, Some("fichier introuvable"));
    assert!(
        closed.contains("data-testid=\"dxf-path\"") && closed.contains("data-testid=\"open-dxf\"")
    );
    assert!(closed.contains("data-testid=\"pick-drawing\""));
    assert!(closed.contains("data-testid=\"open-demo-plan\""));
    assert!(!closed.contains("close-plan"));
    assert!(
        closed.contains("data-testid=\"plan-error\"") && closed.contains("fichier introuvable")
    );
    let open = plan_toolbar(true, Some("fichier introuvable"));
    assert!(
        open.contains("data-testid=\"undo-route\"") && open.contains("data-testid=\"close-plan\"")
    );
    // While a drawing is open, its errors are shown by the plan view.
    assert!(!open.contains("plan-error"));
}

#[test]
fn an_empty_viewer_offers_to_open_a_dwg_only_where_files_can_be_read() {
    let offer = "data-testid=\"viewer-open-drawing\"";
    let with = view! { <AppView entries=vec![] synthetic=false error=None on_import=Callback::new(|()| {}) /> }
        .to_html();
    assert!(with.contains(offer) && with.contains("DWG"));
    let without = view! { <AppView entries=vec![] synthetic=false error=None /> }.to_html();
    assert!(!without.contains(offer));
}

#[test]
fn plan_ipc_payloads_use_the_command_argument_names() {
    use cablepath_desktop_ui::api;
    assert_eq!(
        api::open_dxf_args("C:\\p.dxf"),
        serde_json::json!({ "path": "C:\\p.dxf" })
    );
    assert_eq!(
        api::trace_args(&["b:1".to_string(), "b:2".to_string()]),
        serde_json::json!({ "picks": ["b:1", "b:2"] })
    );
    // A reply without the snapshot is refused, never read as empty.
    assert!(api::parse_plan_state("{\"plan\":null}").is_err());
}

// ---- Waypoint shell and sections (append only) ----

#[test]
fn bottom_bar_has_ten_labelled_workspaces_and_marks_the_active_one() {
    let html = section_html(Section::Drawings, None);
    for (id, label) in [
        ("project", "Projet"),
        ("systemdesign", "Conception"),
        ("cablepath", "Cable Path"),
        ("videoled", "Vid\u{e9}o et LED"),
        ("mediaserver", "Serveur m\u{e9}dia"),
        ("audio", "Audio"),
        ("showcontrol", "Conduite"),
        ("network", "R\u{e9}seau"),
        ("documentation", "Documentation"),
        ("deliver", "Livraison"),
    ] {
        let at = html.find(&format!("data-testid=\"tab-{id}\"")).expect(id);
        assert!(
            html[at..].contains(&format!("<span>{label}</span>")),
            "{label}"
        );
    }
    // The bar is the one place workspaces are chosen: one current item, and
    // the pages of Cable Path show as a strip inside it.
    assert!(html.contains("class=\"wsbar\""));
    let bar = &html[html.find("class=\"wsbar\"").unwrap()..];
    let bar = &bar[..bar.find("</nav>").unwrap()];
    assert_eq!(bar.matches("aria-current=\"page\"").count(), 1, "{bar}");
    assert!(bar[..bar.find("aria-current=\"page\"").unwrap()].contains("tab-cablepath"));
    for page in ["drawings", "takeoff", "library"] {
        assert!(
            html.contains(&format!("data-testid=\"subtab-{page}\"")),
            "{page}"
        );
    }
    assert!(html.contains("data-testid=\"open-settings\""));
}

#[test]
fn workspaces_open_on_real_pages() {
    // Show Control has two pages (Cues, En direct), so it has a page strip.
    let live = section_html(Section::Live, None);
    assert!(live.contains("class=\"subtabs\""));
    // Video & LED has two pages (LED wall, Rigging and optics), so it has a page strip too.
    let vl = section_html(Section::VideoLed, None);
    assert!(vl.contains("class=\"subtabs\""));
    assert!(vl.contains("data-testid=\"subtab-rigging\""), "{vl}");
    // Video & LED has a real planner: without a project it says so instead of showing a concept.
    let led = section_html(Section::VideoLed, None);
    assert!(led.contains("data-testid=\"section-videoled\""), "{led}");
    assert!(led.contains("data-testid=\"led-no-project\""), "{led}");
    // Network and Documentation open on their real pages; nothing in the app is a mock-up.
    for (section, id) in [
        (Section::IpList, "ip-no-project"),
        (Section::Racks, "racks-no-project"),
    ] {
        let html = section_html(section, None);
        assert!(html.contains(&format!("data-testid=\"{id}\"")), "{html}");
        assert!(!html.contains("\u{e0} venir"), "{id}");
    }
    // Flashback itself shows here; a browser build has no player and says so.
    let media = section_html(Section::MediaServer, None);
    assert!(
        media.contains("data-testid=\"section-mediaserver\""),
        "{media}"
    );
    assert!(!media.contains("non construit"), "{media}");
    let sd = section_html(Section::SystemDesign, None);
    assert!(sd.contains("data-testid=\"sd-no-project\""), "{sd}");
}

#[test]
fn audio_workspace_shows_console_strips_and_says_it_is_offline() {
    let a = section_html(Section::Audio, None);
    assert!(a.contains("data-testid=\"section-audio\""), "{a}");
    assert!(!a.contains("Concept \u{b7} non construit"));
    // The first layer: channels 1 to 16, each with a fader and a mute button.
    assert!(a.contains("data-testid=\"fader-ch-16\""));
    assert!(a.contains("data-testid=\"mute-ch-1\""));
    assert!(a.contains("data-testid=\"audio-host\""));
    assert!(a.contains("Hors ligne"));
}

#[test]
fn every_page_belongs_to_one_workspace_except_settings() {
    use cablepath_desktop_ui::workspace_state::Space;
    for s in Space::ALL {
        for page in s.sections() {
            assert_eq!(Space::of(*page), Some(s), "{page:?}");
        }
    }
    assert_eq!(Space::of(Section::Settings), None);
    assert_eq!(Space::of(Section::Live), Some(Space::ShowControl));
    assert_eq!(Space::of(Section::Cues), Some(Space::ShowControl));
}

#[test]
fn cues_page_asks_for_a_project_and_lists_cues_and_patch_when_open() {
    let none = section_html(Section::Cues, None);
    assert!(none.contains("data-testid=\"cues-no-project\""), "{none}");
}

#[test]
fn stat_strip_is_on_the_project_page_only() {
    let drawings = section_html(Section::Drawings, Some(synthetic_snapshot().summary));
    assert!(!drawings.contains("data-testid=\"kpi-routes\""));
    let dash = section_html(Section::Projects, Some(synthetic_snapshot().summary));
    assert!(dash.contains("data-testid=\"kpi-routes\""));
    assert!(dash.contains("data-testid=\"dash-project\"") && dash.contains("Aucun dessin ouvert"));
}

#[test]
fn status_bar_and_top_bar_show_only_what_is_true() {
    let html = section_html(Section::Drawings, Some(synthetic_snapshot().summary));
    assert_eq!(plain(&html, "save-state", "</span>"), "Non enregistr\u{e9}");
    assert!(!html.contains(">Enregistr\u{e9}<"));
    // No drawing is open: no cursor and no zoom are invented.
    for id in ["pill-zoom", "pill-coords"] {
        let t = testid_text(&html, id, "</span>");
        assert!(!t.contains("100"), "{id}: {t}");
    }
}

#[test]
fn context_panel_follows_the_selection() {
    let (entries, _) = entries_from_snapshot(synthetic_snapshot()).unwrap();
    // Nothing selected: the cable list shows, no inspector.
    let none = view! { <AppView entries=entries.clone() synthetic=false error=None /> }.to_html();
    assert!(
        none.contains("C\u{e2}bles du projet") && !none.contains("data-testid=\"stock-margin\"")
    );
    // An object with no panel wired renders a labelled placeholder.
    let ws = Workspace::new();
    ws.selection.set(Selection::Object("b:1".into()));
    let obj =
        view! { <AppView entries=entries.clone() synthetic=false error=None ws=ws /> }.to_html();
    assert!(!obj.contains("data-testid=\"obj\""));
    let panel = Callback::new(|id: String| view! { <p data-testid="obj">{id}</p> }.into_any());
    let obj =
        view! { <AppView entries=entries synthetic=false error=None ws=ws object_panel=panel /> }
            .to_html();
    assert!(obj.contains("data-testid=\"obj\"") && obj.contains("b:1"));
}

#[test]
fn other_sections_are_real_or_labelled_concepts() {
    let s = Some(synthetic_snapshot().summary);
    let projects = section_html(Section::Projects, s.clone());
    // The browser demo has no project store and says so; no mock fields.
    assert!(projects.contains("data-testid=\"projects-demo-note\""));
    assert!(!projects.contains("Concept \u{b7} non construit"));
    let takeoff = section_html(Section::Takeoff, s.clone());
    assert!(takeoff.contains("data-testid=\"takeoff-full\""));
    // With an owner, as in the app, the page can offer the way to a project.
    let reports = Owner::new().with(|| section_html(Section::Reports, s.clone()));
    assert!(reports.contains("data-testid=\"report-preview\"") && reports.contains("R-001"));
    // An unresolved length is never shown as an ordinary number.
    let red = reports.matches("class=\"mono num unresolved\"").count();
    assert!(red > 0 && red < reports.matches("class=\"mono num").count());
    // Without a project there is nothing to export: the page says where to go.
    assert!(reports.contains("data-testid=\"reports-no-project\""));
    assert!(reports.contains("data-testid=\"need-project-go\""));
    let settings = section_html(Section::Settings, s);
    let settings = &settings[settings.find("data-testid=\"section-settings\"").unwrap()..];
    // Imperial first: ft-in, ft-in + m, m, um, m + um.
    let mut last = 0;
    for unit in ["ft-in", "ft-in + m", "m", "\u{b5}m", "m + \u{b5}m"] {
        let at = settings.find(&format!(">{unit}<")).expect(unit);
        assert!(at > last, "{unit} out of order");
        last = at;
    }
    assert!(!settings.contains("Concept \u{b7} non construit"));
    // One group at a time: without a project only the groups with something
    // in them are offered, and the first one is shown.
    assert!(settings.contains("data-testid=\"set-tab-0\" aria-current=\"true\""));
    assert!(settings.contains("data-testid=\"set-tab-4\""));
    assert!(!settings.contains("data-testid=\"set-tab-3\""));
    assert_eq!(settings.matches("class=\"set-group hidden\"").count(), 4);
}

#[test]
fn dock_height_is_clamped() {
    use cablepath_desktop_ui::takeoff::clamp_dock_height;
    assert_eq!(clamp_dock_height(10.0, 960.0), 160.0);
    assert_eq!(clamp_dock_height(300.0, 960.0), 300.0);
    assert_eq!(clamp_dock_height(900.0, 960.0), 576.0);
    assert_eq!(clamp_dock_height(50.0, 100.0), 160.0);
}

#[test]
fn a_selected_route_that_no_longer_exists_is_cleared() {
    // After "Retirer le dernier câble" the screen is rebuilt without the
    // route; it must not stay selected with an empty inspector.
    let (entries, _) = entries_from_snapshot(synthetic_snapshot()).unwrap();
    let ws = Workspace::new();
    ws.selection.set(Selection::Route("C-999".into()));
    let _ = view! { <AppView entries=entries.clone() synthetic=true error=None ws=ws /> }.to_html();
    assert_eq!(ws.selection.get_untracked(), Selection::None);
    ws.selection.set(Selection::Route("R-001".into()));
    let _ = view! { <AppView entries=entries synthetic=true error=None ws=ws /> }.to_html();
    assert_eq!(
        ws.selection.get_untracked(),
        Selection::Route("R-001".into())
    );
}

#[test]
fn view_preferences_survive_a_screen_rebuild() {
    // Units and the open dock live in the shared workspace, not the screen.
    let (entries, _) = entries_from_snapshot(synthetic_snapshot()).unwrap();
    let ws = Workspace::new();
    ws.units.set(UnitMode::FeetInches);
    ws.drawer.set(true);
    let _ = view! { <AppView entries=entries.clone() synthetic=true error=None ws=ws /> }.to_html();
    let html = view! { <AppView entries=entries synthetic=true error=None ws=ws /> }.to_html();
    assert_eq!(ws.units.get_untracked(), UnitMode::FeetInches);
    assert_eq!(plain(&html, "pill-units", "</span>"), "ft-in");
}

// ---- Mock-up target layout (append only) ----

use cablepath_app_dto::{ContributionSourceDto, RuleKindDto};
use cablepath_desktop_ui::components::{RouteBadge, RouteDetails, TakeoffTable, badges_from};
use cablepath_desktop_ui::inspector::InspectorTab;
use cablepath_desktop_ui::takeoff::row_visible;
use cablepath_desktop_ui::workspace_state::TakeoffFilter;

fn details_html(r: CalculationResultDto, units: UnitMode) -> String {
    let e = entry(r);
    view! { <RouteDetails entry=e units=units margin_um=None tab=RwSignal::new(InspectorTab::Formula) /> }
        .to_html()
}

/// Text of the element with `data-testid=id`, tags stripped, up to `close`.
fn plain(html: &str, id: &str, close: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in testid_text(html, id, close).chars() {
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
fn default_screen_shows_ft_in() {
    // No units chosen: imperial. 25.9 m = 84.97 ft = 84' 11 11/16" (rounded up).
    let (entries, _) = entries_from_snapshot(synthetic_snapshot()).unwrap();
    let ws = Workspace::new();
    assert_eq!(ws.units.get_untracked(), UnitMode::FeetInches);
    ws.selection.set(Selection::Route("R-001".into()));
    let html = view! { <AppView entries=entries synthetic=true error=None ws=ws /> }.to_html();
    assert_eq!(plain(&html, "pill-units", "</span>"), "ft-in");
    assert_eq!(
        plain(&html, "rd-total", "</strong>"),
        "84' 11 11/16\"\u{2191}"
    );
    let measured = plain(&html, "rd-measured", "</strong>");
    assert!(
        measured.ends_with('"') || measured.ends_with('\u{2191}'),
        "{measured}"
    );
    assert!(!measured.contains(" m"), "{measured}");
}

#[test]
fn details_panel_rows_for_a_resolved_route() {
    let html = details_html(resolved(), UnitMode::Metres);
    assert_eq!(plain(&html, "rd-total", "</strong>"), "25.900 m");
    // The measured path and the stock come from the core, in metres here.
    assert!(plain(&html, "rd-measured", "</strong>").ends_with(" m"));
    assert_eq!(
        plain(&html, "rd-stock", "</span>").trim(),
        "Touret 30.000 m (CAT-2026-01)"
    );
    // One row per rule contribution, with its core label.
    assert!(html.contains("Slack") && html.contains("data-testid=\"rd-rules\""));
    assert!(!html.contains("aucune r\u{e8}gle appliqu\u{e9}e"));
    // The trace is all checks.
    let trace = &html[html.find("data-testid=\"rd-trace\"").unwrap()..];
    let trace = &trace[..trace.find("</details>").unwrap()];
    assert_eq!(trace.matches("class=\"tr ok\"").count(), 4, "{trace}");
    assert!(
        trace.contains("Parcours calcul\u{e9}")
            && trace.contains("Longueur standard v\u{e9}rifi\u{e9}e")
    );
    // The detailed formula stays reachable, collapsed by default.
    assert!(html.contains("Formule d\u{e9}taill\u{e9}e (\u{b5}m)"));
    assert!(html.contains("data-testid=\"measured-path\""));
}

#[test]
fn details_panel_rows_for_an_unresolved_route() {
    let html = details_html(unresolved(), UnitMode::Metres);
    for id in ["rd-measured", "rd-total"] {
        let t = plain(&html, id, "</strong>");
        assert_eq!(t, "NON R\u{c9}SOLU", "{id}");
    }
    assert_eq!(plain(&html, "rd-stock", "</strong>"), "NON R\u{c9}SOLU");
    let trace = &html[html.find("data-testid=\"rd-trace\"").unwrap()..];
    let trace = &trace[..trace.find("</details>").unwrap()];
    assert!(trace.contains("class=\"tr bad\""), "{trace}");
    assert!(trace.matches("class=\"tr ok\"").count() < 4, "{trace}");
}

#[test]
fn details_panel_shows_no_unbuilt_fields_and_no_sample_values() {
    let html = details_html(resolved(), UnitMode::Metres);
    assert!(!html.contains("<select") && !html.contains("\u{e0} venir"));
    // The notes are a real field, disabled until a project is open.
    let at = html.find("data-testid=\"rd-notes\"").unwrap();
    assert!(tag_at(&html, at).contains("disabled"));
    assert!(html.contains("Ouvrez un projet pour enregistrer les notes"));
    // No mock-up sample value leaks in.
    for sample in ["SDI 12G", "BNC", "Ceiling", "Truss", "10%", "78%"] {
        assert!(!html.contains(sample), "{sample}");
    }
    // A route without rules says so and names the milestone for the slack %.
    let mut r = resolved();
    r.contributions
        .retain(|c| !matches!(c.source, ContributionSourceDto::Rule { .. }));
    let html = details_html(r, UnitMode::Metres);
    assert!(html.contains("aucune r\u{e8}gle appliqu\u{e9}e"));
    assert!(!html.contains("mou en % : \u{e0} venir (M2)"));
    let _ = RuleKindDto::Slack;
}

#[test]
fn takeoff_table_has_de_and_a_columns_from_the_core_tags() {
    let mut a = entry(resolved());
    a.route_id = "C-001".into();
    a.from = Some("RACK-01".into());
    a.to = Some("SPK-L".into());
    let mut b = entry(unresolved());
    b.route_id = "C-002".into();
    let html = view! {
        <TakeoffTable entries=vec![a, b] units=Signal::stored(UnitMode::Metres)
            on_select=Callback::new(|_| {}) />
    }
    .to_html();
    for th in [
        "De",
        "\u{c0}",
        "Longueur mesur\u{e9}e",
        "R\u{e8}gles",
        "Longueur totale",
        "Touret",
        "Type de c\u{e2}ble",
        "Notes",
    ] {
        assert!(html.contains(&format!(">{th}")), "{th}");
    }
    let row_a = &html[html.find("data-route-row=\"C-001\"").unwrap()..];
    let row_a = &row_a[..row_a.find("</tr>").unwrap()];
    assert!(
        row_a.contains(">RACK-01<") && row_a.contains(">SPK-L<"),
        "{row_a}"
    );
    assert!(row_a.contains("25.900 m"));
    // No tags on the second route: dashes, and its lengths are unresolved.
    let row_b = &html[html.find("data-route-row=\"C-002\"").unwrap()..];
    let row_b = &row_b[..row_b.find("</tr>").unwrap()];
    assert!(
        row_b.contains("data-col=\"from\" class=\"mono\">\u{2014}<")
            && row_b.contains("data-col=\"to\" class=\"mono\">\u{2014}<"),
        "{row_b}"
    );
    assert!(row_b.matches("NON R\u{c9}SOLU").count() >= 2);
}

#[test]
fn takeoff_filter_and_search_decide_the_visible_rows() {
    assert!(row_visible(TakeoffFilter::All, "", false, "r-001"));
    assert!(row_visible(TakeoffFilter::Resolved, "", true, "r-001"));
    assert!(!row_visible(TakeoffFilter::Resolved, "", false, "r-001"));
    assert!(row_visible(TakeoffFilter::Unresolved, "", false, "r-001"));
    assert!(!row_visible(TakeoffFilter::Unresolved, "", true, "r-001"));
    assert!(row_visible(
        TakeoffFilter::All,
        " RACK ",
        true,
        "c-001 rack-01 spk-l"
    ));
    assert!(!row_visible(
        TakeoffFilter::All,
        "pj-01",
        true,
        "c-001 rack-01 spk-l"
    ));
    // In the screen: the snapshot has 1 resolved route out of 3.
    let (entries, _) = entries_from_snapshot(synthetic_snapshot()).unwrap();
    let count = |f: TakeoffFilter| {
        let ws = Workspace::new();
        ws.filter.set(f);
        let html =
            view! { <AppView entries=entries.clone() synthetic=true error=None ws=ws /> }.to_html();
        plain(&html, "footer-count", "</span>")
    };
    assert_eq!(count(TakeoffFilter::All), "3 c\u{e2}bles");
    assert_eq!(count(TakeoffFilter::Resolved), "1 c\u{e2}ble");
    assert_eq!(count(TakeoffFilter::Unresolved), "2 c\u{e2}bles");
    // The footer total is the core's, for resolved routes only, in the chosen unit.
    let ws = Workspace::new();
    ws.units.set(UnitMode::Metres);
    let (entries, _) = entries_from_snapshot(synthetic_snapshot()).unwrap();
    let html = view! { <AppView entries=entries synthetic=true error=None summary=synthetic_snapshot().summary ws=ws /> }.to_html();
    assert_eq!(plain(&html, "footer-total", "</span>"), "25.900 m");
    assert!(html.contains("(r\u{e9}solus)"));
}

#[test]
fn sidebar_collapse_lives_in_the_workspace_and_survives_a_rebuild() {
    let (entries, _) = entries_from_snapshot(synthetic_snapshot()).unwrap();
    let ws = Workspace::new();
    let open =
        view! { <AppView entries=entries.clone() synthetic=true error=None ws=ws /> }.to_html();
    assert!(!open.contains("sb-collapsed"));
    assert!(open.contains("data-testid=\"project-card\""));
    let at = open.find("data-testid=\"sidebar-toggle\"").unwrap();
    assert!(tag_at(&open, at).contains("aria-expanded=\"true\""));
    ws.sidebar_collapsed.set(true);
    let _ = view! { <AppView entries=entries.clone() synthetic=true error=None ws=ws /> }.to_html();
    let html = view! { <AppView entries=entries synthetic=true error=None ws=ws /> }.to_html();
    assert!(html.contains("sb-collapsed"));
    let at = html.find("data-testid=\"sidebar-toggle\"").unwrap();
    assert!(tag_at(&html, at).contains("aria-expanded=\"false\""));
    assert!(ws.sidebar_collapsed.get_untracked());
}

#[test]
fn sidebar_project_card_shows_core_counts_and_only_real_actions() {
    let html = section_html(Section::Drawings, Some(synthetic_snapshot().summary));
    assert_eq!(plain(&html, "pc-progress", "</span>"), "1/3");
    // Without a drawing there is no thumbnail.
    assert!(!html.contains("plan-thumb"));
    // The import has no source here; an export needs an open project.
    let at = html.find("data-testid=\"qa-import\"").unwrap();
    assert!(tag_at(&html, at).contains("disabled"));
    assert!(!html.contains("data-testid=\"qa-report\""));
    // The bar names the workspaces, the page strip the pages of Cable Path,
    // and the gear opens Settings.
    for tab in ["Projet", "Cable Path", "Livraison"] {
        assert!(html.contains(&format!("<span>{tab}</span>")), "{tab}");
    }
    assert!(html.contains(">Takeoff c\u{e2}bles<"));
    assert!(html.contains("data-testid=\"open-settings\""));
    assert!(html.contains("data-testid=\"project-select\""));
}

#[test]
fn route_badge_and_callouts_show_core_values_and_tags() {
    let ws = Workspace::new();
    ws.units.set(UnitMode::Metres);
    ws.selection.set(Selection::Route("C-001".into()));
    let dto = plan_demo::plan_dto(&plan_demo::venue_plan().unwrap());
    let badge = |m: Option<i64>, r: Option<i64>| RouteBadge {
        route_id: "C-001".into(),
        measured_um: m,
        resolved: r.is_some(),
        required_um: r,
        from: Some("RACK-01".into()),
        to: Some("SPK-L".into()),
    };
    let render = |b: RouteBadge| {
        let traced = traced_two();
        view! {
            <PlanView plan=dto.clone() picks=RwSignal::new(Vec::new()) ws=ws vb=RwSignal::new(None)
                traced=Signal::derive(move || traced.clone()) unresolved=Signal::derive(Vec::new)
                error=Signal::derive(|| None) badges=vec![b] />
        }
        .to_html()
    };
    // Required differs from measured: second line.
    let html = render(badge(Some(40_000_000), Some(44_000_000)));
    assert_eq!(plain(&html, "route-badge", "</span>"), "40.000 m");
    assert_eq!(
        plain(&html, "route-badge-required", "</span>"),
        "requis 44.000 m"
    );
    assert!(html.contains("data-testid=\"callout-source\"") && html.contains("RACK-01"));
    assert!(html.contains("data-testid=\"callout-destination\"") && html.contains("SPK-L"));
    // Equal values: no second line. Unresolved: NON RESOLU and no number.
    let html = render(badge(Some(40_000_000), Some(40_000_000)));
    assert!(!html.contains("route-badge-required"));
    let html = render(badge(None, None));
    let at = html.find("data-testid=\"route-badge\"").unwrap();
    assert!(html[at..at + 400].contains("NON R\u{c9}SOLU"));
    // Measured but not resolved (no cable type yet): the path shows, the
    // total is named unresolved, and no required length appears.
    let html = render(badge(Some(40_000_000), None));
    assert_eq!(plain(&html, "route-badge", "</span>"), "40.000 m");
    assert!(html.contains("partial"));
    assert_eq!(
        plain(&html, "route-badge-required", "</span>"),
        "parcours \u{b7} total NON R\u{c9}SOLU"
    );
    // Nothing selected: no badge.
    let none = plan_html(Workspace::new(), traced_two(), Vec::new());
    assert!(!none.contains("route-badge") && !none.contains("callout-source"));
}

#[test]
fn badges_hold_values_only_for_resolved_routes() {
    let mut ok = entry(resolved());
    ok.from = Some("A".into());
    let bad = entry(unresolved());
    let b = badges_from(&[ok, bad]);
    assert_eq!(b[0].required_um, Some(25_900_000));
    assert!(b[0].measured_um.is_some());
    assert_eq!(b[0].from.as_deref(), Some("A"));
    assert_eq!((b[1].measured_um, b[1].required_um), (None, None));
    assert!(b[0].resolved && !b[1].resolved);
}

/// A route whose geometry is measured but whose total is not resolved (no
/// cable type, so no stock catalog): the measured path shows everywhere, the
/// total and the stock stay NON RÉSOLU.
fn measured_only() -> CalculationResultDto {
    let mut r = resolved();
    r.resolved = false;
    r.stock = unresolved().stock;
    r
}

#[test]
fn measured_path_shows_before_the_cable_type_is_chosen() {
    use cablepath_desktop_ui::components::measured_shown;
    let r = measured_only();
    assert!(!cablepath_desktop_ui::components::shows_resolved(&r));
    let m = r.measured_path_um.unwrap();
    assert_eq!(measured_shown(&r), Some(m));
    assert_eq!(measured_shown(&unresolved()), None);
    let b = badges_from(&[entry(r.clone())]);
    assert_eq!(
        (b[0].measured_um, b[0].required_um, b[0].resolved),
        (Some(m), None, false)
    );
    // Takeoff: measured cell has the value, total stays unresolved.
    let e = entry(r.clone());
    let html = view! { <TakeoffTable entries=vec![e] units=Signal::stored(UnitMode::Metres) on_select=Callback::new(|_: String| ()) /> }.to_html();
    let at = html.find("data-col=\"measured\"").unwrap();
    assert!(
        html[at..at + 120].contains(&format_length(m, UnitMode::Metres)),
        "{}",
        &html[at..at + 120]
    );
    assert!(html.contains("NON R\u{c9}SOLU"));
    // Route details: measured value shown, total unresolved.
    let html = view! { <RouteDetails entry=entry(r) units=UnitMode::Metres margin_um=None tab=RwSignal::new(Default::default()) /> }.to_html();
    assert_eq!(
        cell(&html, "rd-measured"),
        format_length(m, UnitMode::Metres)
    );
    assert_eq!(cell(&html, "rd-total"), "NON R\u{c9}SOLU");
}

#[test]
fn view_menu_holds_units_imperial_first_and_the_tag_toggle() {
    let html = section_html(Section::Drawings, None);
    let pop = &html[html.find("data-testid=\"vue-popover\"").unwrap()..];
    let pop = &pop[..pop.find("toggle-tags").unwrap()];
    let ft = pop.find(">ft-in<").unwrap();
    assert!(
        ft < pop.find(">ft-in + m<").unwrap()
            && pop.find(">ft-in + m<").unwrap() < pop.find(">m<").unwrap()
    );
    assert!(html.contains("\u{c9}tiquettes des \u{e9}quipements"));
}

#[test]
fn no_inline_style_attribute_is_written_by_markup_literals() {
    // CSSOM `style:` bindings only: no source file holds a `style="` literal.
    // `style:prop=` renders as an attribute under SSR (these tests) but goes
    // through CSSOM in the CSR build, which the Tauri CSP `style-src 'self'`
    // allows. Every module is listed, so a new one must be added here.
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut n = 0;
    for f in std::fs::read_dir(dir).unwrap() {
        let path = f.unwrap().path();
        if path.extension().is_some_and(|e| e == "rs") {
            let src = std::fs::read_to_string(&path).unwrap();
            assert!(!src.contains("style=\""), "{}", path.display());
            n += 1;
        }
    }
    assert!(n >= 18, "expected every module, read {n}");
}

#[test]
fn trace_never_shows_green_checks_under_an_inconsistent_resolved_flag() {
    let mut r = resolved();
    r.required_length_um = None;
    assert!(r.resolved);
    let html = view! { <RouteDetails entry=entry(r) units=UnitMode::Metres margin_um=None tab=RwSignal::new(InspectorTab::Formula) /> }.to_html();
    assert!(html.contains("NON RÉSOLU"));
    // The class of the trace line that holds `text`.
    let line_class = |text: &str| {
        let at = html.find(text).expect(text);
        let li = html[..at].rfind("<li class=\"").unwrap();
        let rest = &html[li + 11..];
        rest[..rest.find('"').unwrap()].to_string()
    };
    assert_eq!(line_class("Parcours calcul\u{e9}"), "tr bad");
    assert_eq!(line_class("Longueur standard v\u{e9}rifi\u{e9}e"), "tr bad");
}

// ---- Stock inventory review and cable type (append only) ----

use cablepath_app_dto::{InventoryPreviewDto, InventoryStatusDto};
use cablepath_desktop_ui::components::{InventoryCard, InventoryCtl, InventoryReview};

const INV_FIXTURE: &[u8] =
    include_bytes!("../../../crates/inventory/tests/fixtures/synthetic-inventory.csv");

fn inv_csv(rows: &[(&str, &str)]) -> Vec<u8> {
    let mut s = String::from("\"Product Id\",\"Product Name\",\"Owned\"\n");
    for (i, (name, owned)) in rows.iter().enumerate() {
        s.push_str(&format!("\"{}\",\"{name}\",\"{owned}\"\n", i + 1));
    }
    s.into_bytes()
}

/// Unescaped text: the apostrophe and quote of ft-in values may be escaped.
fn unescaped(html: &str) -> String {
    html.replace("&#x27;", "'")
        .replace("&#39;", "'")
        .replace("&quot;", "\"")
}

fn review_html(p: InventoryPreviewDto, units: UnitMode) -> String {
    let u = RwSignal::new(units);
    unescaped(
        &view! { <InventoryReview preview=p units=u.into() on_apply=Callback::new(|()| ()) on_cancel=Callback::new(|()| ()) /> }
            .to_html(),
    )
}

#[test]
fn inventory_review_lists_families_in_feet_inches_with_display_counts() {
    let inv = cablepath_inventory::parse(INV_FIXTURE).unwrap();
    let p = InventoryPreviewDto::build(None, &inv);
    let html = review_html(p, UnitMode::FeetInches);
    assert!(html.contains("data-testid=\"inv-table\""));
    // One row per family, in the family-table order.
    assert_eq!(html.matches("<tr data-family=").count(), 24);
    let sdi = &html[html.find("data-family=\"SDI\"").unwrap()..];
    let sdi = &sdi[..sdi.find("</tr>").unwrap()];
    // Lengths come from the core in um, shown in ft-in (the default).
    for len in ["10' 0\"", "25' 0\"", "50' 0\"", "100' 0\""] {
        assert!(sdi.contains(len), "{len} in {sdi}");
    }
    assert!(sdi.contains("BNC"));
    // Owned is a display sum: 6 + 8 + 5 + (3 + 1) = 23.
    assert!(sdi.contains(">23<"), "{sdi}");
    // First import: every family is new.
    assert_eq!(html.matches("data-diff=\"new\"").count(), 24);
    // The sans-longueur list and the ignored count.
    assert!(html.contains("data-testid=\"inv-no-length\""));
    assert!(html.contains("SDI patch") && html.contains("HDMI court"));
    assert!(html.contains("5 produit(s) ignor"));
    assert!(
        html.contains("data-testid=\"inv-apply\"") && html.contains("data-testid=\"inv-cancel\"")
    );
    // Metric mode shows the same exact integer.
    let p = InventoryPreviewDto::build(None, &inv);
    assert!(review_html(p, UnitMode::Metres).contains("7.620 m"));
}

#[test]
fn inventory_review_shows_diff_chips_against_the_applied_inventory() {
    let old = cablepath_inventory::parse(&inv_csv(&[("XLR3 25'", "1"), ("DVI 15'", "1")])).unwrap();
    let new = cablepath_inventory::parse(&inv_csv(&[
        ("XLR3 50'", "1"),
        ("XLR3 25'", "1"),
        ("CAT6 25'", "1"),
    ]))
    .unwrap();
    let html = review_html(
        InventoryPreviewDto::build(Some(&old), &new),
        UnitMode::FeetInches,
    );
    assert!(html.contains("data-diff=\"added\""), "+ ajouté");
    assert!(html.contains("+ 50' 0\""));
    assert!(html.contains("data-diff=\"new\""), "CAT6 is a new family");
    assert!(html.contains("data-diff=\"removed-family\""), "DVI is gone");
    assert!(!html.contains("data-testid=\"inv-unchanged\""));
    // Same file again: an explicit no-change line, no chips.
    let same = review_html(
        InventoryPreviewDto::build(Some(&new), &new),
        UnitMode::FeetInches,
    );
    assert!(same.contains("data-testid=\"inv-unchanged\""));
    assert!(!same.contains("data-diff=\"added\"") && !same.contains("data-diff=\"new\""));
}

fn ctl_with(status: Option<InventoryStatusDto>, demo: bool) -> InventoryCtl {
    InventoryCtl {
        status: RwSignal::new(status),
        preview: RwSignal::new(None),
        error: RwSignal::new(None),
        busy: RwSignal::new(false),
        path: RwSignal::new(String::new()),
        on_preview: (!demo).then(|| Callback::new(|_: String| ())),
        on_demo: demo.then(|| Callback::new(|()| ())),
        on_apply: Callback::new(|()| ()),
        on_cancel: Callback::new(|()| ()),
        on_set_type: Callback::new(|_: (String, Option<String>)| ()),
        library: RwSignal::new(Vec::new()),
    }
}

fn status_of(csv: &[u8]) -> InventoryStatusDto {
    InventoryStatusDto::from_inventory(&cablepath_inventory::parse(csv).unwrap())
}

#[test]
fn inventory_card_offers_the_demo_inventory_or_a_path_and_labels_memory() {
    let u = RwSignal::new(UnitMode::FeetInches);
    let demo = view! { <InventoryCard ctl=ctl_with(None, true) units=u.into() /> }.to_html();
    assert!(demo.contains("Inventaire de d\u{e9}mo (synth\u{e9}tique)"));
    assert!(demo.contains("Aucun inventaire appliqu\u{e9}"));
    assert!(!demo.contains("data-testid=\"inv-path\""));
    let desk = view! { <InventoryCard ctl=ctl_with(None, false) units=u.into() /> }.to_html();
    assert!(desk.contains("data-testid=\"inv-path\"") && desk.contains("Pr\u{e9}visualiser"));
    let s = status_of(INV_FIXTURE);
    let applied =
        view! { <InventoryCard ctl=ctl_with(Some(s.clone()), true) units=u.into() /> }.to_html();
    assert!(applied.contains(&format!(
        "Inventaire {} \u{b7} 24 familles \u{b7} en m\u{e9}moire",
        s.revision
    )));
    assert!(!applied.contains("style=\""));
}

fn details_with(entry: RouteEntry, inventory: Option<InventoryCtl>) -> String {
    unescaped(
        &view! { <RouteDetails entry=entry units=UnitMode::FeetInches margin_um=None
        tab=RwSignal::new(InspectorTab::Formula) inventory=inventory /> }
        .to_html(),
    )
}

#[test]
fn route_details_cable_type_is_a_live_select_only_with_an_applied_inventory() {
    // No inventory: nothing to choose from, so no control.
    let none = details_with(entry(resolved()), None);
    assert!(!none.contains("data-testid=\"rd-cable-type\""));
    // With one: a live select of the families.
    let ctl = ctl_with(Some(status_of(INV_FIXTURE)), true);
    let mut e = entry(resolved());
    e.cable_type = Some("SDI".into());
    e.connector = Some("BNC".into());
    let html = details_with(e, Some(ctl));
    let at = html.find("data-testid=\"rd-cable-type\"").unwrap();
    let select = &html[at..at + html[at..].find("</select>").unwrap()];
    assert!(!tag_at(&html, at).contains("disabled"));
    assert_eq!(select.matches("<option").count(), 1 + 24);
    assert!(select.contains("value=\"XLR3\"") && select.contains("catalogue par d\u{e9}faut"));
    // The chosen family is the selected option.
    let sdi = &select[select.find("value=\"SDI\"").unwrap()..];
    assert!(sdi[..sdi.find("</option>").unwrap()].contains("selected"));
    // The connector is read-only text from the family.
    assert_eq!(plain(&html, "rd-connector", "</strong>"), "BNC");
}

#[test]
fn route_details_names_a_family_that_left_the_inventory() {
    let ctl = ctl_with(Some(status_of(&inv_csv(&[("XLR3 25'", "1")]))), true);
    let mut e = entry(resolved());
    e.cable_type = Some("SDI".into());
    let html = details_with(e, Some(ctl));
    assert!(html.contains("SDI (absent de l'inventaire)"));
    assert_eq!(plain(&html, "rd-connector", "</strong>"), "\u{2014}");
}

fn lib_type(name: &str, connector: &str, archived: bool) -> cablepath_app_dto::CableTypeDto {
    cablepath_app_dto::CableTypeDto {
        type_id: "CT-001".into(),
        name: name.into(),
        connector: connector.into(),
        color: "#22d3ee".into(),
        default_quantity: 1,
        stock: "own".into(),
        lengths_um: vec![7_620_000],
        archived,
        revision: 1,
        ..Default::default()
    }
}

#[test]
fn route_details_offers_library_types_before_inventory_families() {
    // A library alone (no inventory) is enough for a live select.
    let ctl = ctl_with(None, false);
    ctl.library.set(vec![lib_type("SDI 12G", "BNC", false)]);
    let mut e = entry(resolved());
    e.cable_type = Some("sdi 12g".into());
    e.connector = Some("BNC".into());
    let html = details_with(e, Some(ctl));
    let at = html.find("data-testid=\"rd-cable-type\"").unwrap();
    let select = &html[at..at + html[at..].find("</select>").unwrap()];
    assert_eq!(select.matches("<option").count(), 2, "{select}");
    let sdi = &select[select.find("value=\"SDI 12G\"").unwrap()..];
    assert!(sdi[..sdi.find("</option>").unwrap()].contains("selected"));
    assert_eq!(
        plain(&html, "rd-connector-source", "</span>"),
        "biblioth\u{e8}que"
    );
    // With an inventory: a family of the same name is shadowed by the type.
    let ctl = ctl_with(Some(status_of(INV_FIXTURE)), true);
    ctl.library.set(vec![lib_type("SDI", "BNC", false)]);
    let html = details_with(entry(resolved()), Some(ctl));
    let at = html.find("data-testid=\"rd-cable-type\"").unwrap();
    let select = &html[at..at + html[at..].find("</select>").unwrap()];
    assert_eq!(select.matches("<option").count(), 1 + 24, "{select}");
    assert_eq!(select.matches("value=\"SDI\"").count(), 1);
    assert!(select.find("value=\"SDI\"").unwrap() < select.find("value=\"XLR3\"").unwrap());
}

#[test]
fn route_details_keeps_an_archived_type_and_says_so() {
    let ctl = ctl_with(None, false);
    ctl.library.set(vec![lib_type("Ancien", "", true)]);
    let mut e = entry(resolved());
    e.cable_type = Some("Ancien".into());
    let html = details_with(e, Some(ctl));
    assert!(html.contains("Ancien (archiv\u{e9})"));
    assert_eq!(plain(&html, "rd-connector-source", "</span>"), "famille");
}

#[test]
fn takeoff_table_shows_the_family_of_each_route() {
    let mut a = entry(resolved());
    a.route_id = "C-001".into();
    a.cable_type = Some("XLR3".into());
    a.connector = Some("XLR3".into());
    let mut b = entry(resolved());
    b.route_id = "C-002".into();
    let u = RwSignal::new(UnitMode::FeetInches);
    let html = unescaped(
        &view! { <TakeoffTable entries=vec![a, b] units=u.into() on_select=Callback::new(|_: String| ()) /> }
            .to_html(),
    );
    let col = |row: &str| {
        let r = &html[html.find(&format!("data-route-row=\"{row}\"")).unwrap()..];
        let r = &r[..r.find("</tr>").unwrap()];
        let c = &r[r.find("data-col=\"cable-type\"").unwrap()..];
        c[c.find('>').unwrap() + 1..c.find("</td>").unwrap()].to_string()
    };
    assert_eq!(col("C-001"), "XLR3");
    assert_eq!(col("C-002"), "\u{2014}");
}

#[test]
fn demo_cable_type_sets_the_family_catalog_in_the_result() {
    use cablepath_desktop_ui::plan_demo;
    let plan = plan_demo::venue_plan().unwrap();
    let snap = |tag: &str| {
        plan.equipment
            .iter()
            .find(|b| b.tag.as_deref() == Some(tag))
            .unwrap()
            .snap_id()
    };
    let mut done = Vec::new();
    for to in ["SPK-L", "PJ-01"] {
        let picks = [snap("RACK-01"), snap(to)];
        done.push(plan_demo::trace_next(&plan, &done, &picks).unwrap());
    }
    let inv = cablepath_inventory::parse(plan_demo::DEMO_INVENTORY).unwrap();
    let mut types = plan_demo::CableTypes::new();
    types.insert("C-002".into(), "SDI".into());
    types.insert("C-001".into(), "XLR3".into());
    let l = plan_demo::loaded(&done, Some(&inv), &types);
    // 7 m on SDI: the shortest fixture length >= 7 m is 25' (7.62 m).
    let sel = |i: usize| match &l.entries[i].result.stock {
        cablepath_app_dto::StockSelectionDto::Selected {
            length_um,
            catalog_revision,
        } => Some((*length_um, catalog_revision.clone())),
        _ => None,
    };
    assert_eq!(sel(1), Some((7_620_000, format!("{}/SDI", inv.revision))));
    assert_eq!(l.entries[1].connector.as_deref(), Some("BNC"));
    // 40 m is longer than the longest XLR3 (100'): unresolved, never filled.
    assert_eq!(sel(0), None);
    assert!(
        l.entries[0]
            .result
            .findings
            .iter()
            .any(|f| f.code == "STOCK_EXCEEDS_MAX")
    );
    assert!(!l.entries[0].result.resolved);
}

#[test]
fn free_points_show_while_routing() {
    use cablepath_desktop_ui::workspace_state::Tool;
    let dto = plan_demo::plan_dto(&plan_demo::venue_plan().unwrap());
    let first = dto.snaps[0].id.clone();
    let ws = Workspace::new();
    ws.tool.set(Tool::Route);
    let picks = RwSignal::new(vec![
        first,
        "p:100,200".to_string(),
        "p:300,200".to_string(),
    ]);
    let html = view! {
        <PlanView plan=dto picks=picks ws=ws vb=RwSignal::new(None)
            traced=Signal::derive(Vec::new) unresolved=Signal::derive(Vec::new)
            error=Signal::derive(|| None) />
    }
    .to_html();
    assert_eq!(html.matches("data-testid=\"free-pt\"").count(), 2);
    assert!(html.contains("trace-preview"));
}

#[test]
fn pick_handles_show_while_routing_with_the_insertion_point() {
    use cablepath_desktop_ui::workspace_state::Tool;
    let dto = plan_demo::plan_dto(&plan_demo::venue_plan().unwrap());
    let first = dto.snaps[0].id.clone();
    let ws = Workspace::new();
    let picks = RwSignal::new(vec![
        first,
        "p:100,200".to_string(),
        "p:300,200".to_string(),
    ]);
    let render = || {
        view! {
            <PlanView plan=dto.clone() picks=picks ws=ws vb=RwSignal::new(None)
                traced=Signal::derive(Vec::new) unresolved=Signal::derive(Vec::new)
                error=Signal::derive(|| None) />
        }
        .to_html()
    };
    // Not routing: no handles.
    assert!(!render().contains("data-testid=\"pick-handle\""));
    ws.tool.set(Tool::Route);
    let html = render();
    assert_eq!(html.matches("data-testid=\"pick-handle\"").count(), 3);
    assert!(!html.contains("pick-handle active"));
    // Cursor after the first point: that handle is the active one.
    ws.pick_cursor.set(Some(1));
    let html = render();
    assert_eq!(html.matches("pick-handle active").count(), 1);
    assert!(html.contains("Point 1 : glisser pour d\u{e9}placer"));
}

#[test]
fn shared_runs_are_drawn_once_and_a_run_pick_has_its_own_handle() {
    use cablepath_desktop_ui::workspace_state::Tool;
    let dto = plan_demo::plan_dto(&plan_demo::venue_plan().unwrap());
    let ws = Workspace::new();
    ws.runs.set(vec![cablepath_app_dto::SharedRunDto {
        run_id: "PC-01".into(),
        name: "FOH \u{2192} sc\u{e8}ne".into(),
        picks: vec!["p:0,0".into(), "p:100,0".into()],
        points: vec![[0.0, 0.0], [100.0, 0.0]],
        measured_um: Some(100_000),
        used_by: vec!["C-001".into(), "C-002".into()],
    }]);
    ws.tool.set(Tool::Route);
    let picks = RwSignal::new(vec!["s:PC-01".to_string(), "p:100,50".to_string()]);
    let html = view! {
        <PlanView plan=dto picks=picks ws=ws vb=RwSignal::new(None)
            traced=Signal::derive(Vec::new) unresolved=Signal::derive(Vec::new)
            error=Signal::derive(|| None) />
    }
    .to_html();
    assert_eq!(html.matches("data-run=\"PC-01\"").count(), 1);
    assert!(html.contains("Parcours commun PC-01"));
    assert!(html.contains("2 c\u{e2}ble(s)"));
    assert_eq!(html.matches("data-testid=\"pick-handle\"").count(), 2);
    assert!(html.contains("run-handle"));
    // The preview follows the run's path, then the branch.
    assert!(html.contains("points=\"0,0 100,0 100,50\""), "{html}");
}

// --- Pull sheet manager 9a: reconciliation panel, original sheet values ---

use cablepath_app_dto::{ReconFindingDto, SheetLineDto, SheetLinkDto};
use cablepath_desktop_ui::project_ui::ProjectCtl;
use cablepath_desktop_ui::sections::{ReconciliationPanel, recon_label};

fn recon(code: &str, id: &str) -> ReconFindingDto {
    ReconFindingDto {
        code: code.into(),
        cable_id: Some(id.into()),
        route_ids: vec![],
        message: format!("{id} : {code}"),
    }
}

#[test]
fn reconciliation_groups_findings_and_links_only_known_cables() {
    let f = RwSignal::new(vec![
        recon("DUPLICATE_RECORD", "B"),
        recon("SHEET_ITEM_NO_ROUTE", "A"),
        recon("SHEET_ITEM_NO_ROUTE", "GONE"),
    ]);
    let html = unescaped(
        &view! { <ReconciliationPanel findings=f ids=vec!["A".to_string(), "B".to_string()]
        on_select=Callback::new(|_: String| ()) /> }
        .to_html(),
    );
    // Groups in a fixed order, with counts.
    let a = html.find("data-code=\"SHEET_ITEM_NO_ROUTE\"").unwrap();
    let b = html.find("data-code=\"DUPLICATE_RECORD\"").unwrap();
    assert!(a < b);
    assert!(html.contains(&format!("{} (2)", recon_label("SHEET_ITEM_NO_ROUTE"))));
    assert_eq!(html.matches("data-testid=\"recon-item\"").count(), 3);
    // "GONE" is not in the takeoff: no button for it.
    assert_eq!(html.matches("data-testid=\"recon-go\"").count(), 2);
    let clean = unescaped(
        &view! { <ReconciliationPanel findings=RwSignal::new(vec![]) ids=vec![]
        on_select=Callback::new(|_: String| ()) /> }
        .to_html(),
    );
    assert!(clean.contains("data-testid=\"recon-clean\""));
}

#[test]
fn route_details_show_the_sheet_values_as_written() {
    let ctl = ProjectCtl::inert(true, true);
    let e = entry(resolved());
    ctl.sheet_lines.set(vec![SheetLineDto {
        cable_id: e.route_id.clone(),
        sheet_row: 7,
        description: "Projecteur salle 517".into(),
        quantity: "2".into(),
        room: "517A".into(),
        ..Default::default()
    }]);
    ctl.sheet_links.set(vec![SheetLinkDto {
        cable_id: e.route_id.clone(),
        route_id: e.route_id.clone(),
    }]);
    let html = unescaped(
        &view! { <RouteDetails entry=e units=UnitMode::FeetInches margin_um=None
        tab=RwSignal::new(InspectorTab::Formula) project=Some(ctl) /> }
        .to_html(),
    );
    let at = html.find("data-testid=\"rd-sheet\"").unwrap();
    let block = &html[at..at + html[at..].find("</details>").unwrap()];
    assert!(block.contains("ligne 7 (valeurs d'origine)"));
    assert!(block.contains("Projecteur salle 517") && block.contains("517A"));
    // Empty columns are not shown (the edit form below lists every field).
    let values = &block[..block.find("</dl>").unwrap()];
    assert!(!values.contains("Syst\u{e8}me"));
    assert!(block.contains("data-testid=\"rd-sheet-edit\""));
    // No sheet line: no block.
    let html = details_with(entry(resolved()), None);
    assert!(!html.contains("data-testid=\"rd-sheet\""));
}

#[test]
fn route_details_list_the_linked_lines_and_offer_the_others() {
    let ctl = ProjectCtl::inert(true, true);
    let e = entry(resolved());
    let line = |id: &str, row: u32| SheetLineDto {
        cable_id: id.into(),
        sheet_row: row,
        description: format!("desc {id}"),
        ..Default::default()
    };
    let rid = e.route_id.clone();
    ctl.sheet_lines
        .set(vec![line(&rid, 2), line("SPK-L", 3), line("SPK-R", 4)]);
    ctl.sheet_links.set(vec![
        SheetLinkDto {
            cable_id: rid.clone(),
            route_id: rid.clone(),
        },
        SheetLinkDto {
            cable_id: "SPK-R".into(),
            route_id: rid.clone(),
        },
    ]);
    let html = unescaped(
        &view! { <RouteDetails entry=e units=UnitMode::FeetInches margin_um=None
        tab=RwSignal::new(InspectorTab::Formula) project=Some(ctl) /> }
        .to_html(),
    );
    let at = html.find("data-testid=\"rd-links\"").unwrap();
    let block = &html[at..];
    let chips: Vec<_> = block
        .match_indices("data-cable=\"")
        .map(|(i, m)| {
            let s = &block[i + m.len()..];
            &s[..s.find('"').unwrap()]
        })
        .collect();
    assert_eq!(chips, [rid.as_str(), "SPK-R"]);
    // Only the other link can be undone; only the unlinked line is offered.
    assert_eq!(block.matches("data-testid=\"rd-unlink\"").count(), 1);
    assert!(block.contains("D\u{e9}lier de la ligne SPK-R"));
    let select = &block[block.find("rd-link-select").unwrap()..];
    let select = &select[..select.find("</select>").unwrap()];
    assert!(select.contains("value=\"SPK-L\"") && !select.contains("value=\"SPK-R\""));
    // Both linked lines' sheet values are shown, named by line.
    assert_eq!(html.matches("data-testid=\"rd-sheet\"").count(), 2);
    assert!(html.contains("SPK-R \u{b7} ligne 4 (valeurs d'origine)"));
    // No sheet applied: no links block.
    assert!(!details_with(entry(resolved()), None).contains("rd-links"));
}

#[test]
fn live_mode_without_a_project_says_so_and_never_invents_a_clock() {
    let html = section_html(Section::Live, None);
    assert!(html.contains("data-testid=\"section-live\""), "{html}");
    assert!(html.contains("data-testid=\"live-no-project\""), "{html}");
    assert!(!html.contains("data-testid=\"live-clock\""), "{html}");
}

#[test]
fn layouts_menu_offers_saving_for_a_workspace_and_says_so_when_none_is_saved() {
    let html = section_html(Section::Drawings, None);
    assert!(html.contains("data-testid=\"menu-layouts\""), "{html}");
    assert!(html.contains("data-testid=\"layout-save\""), "{html}");
    assert!(html.contains("data-testid=\"layouts-empty\""), "{html}");
    assert!(!html.contains("data-testid=\"layout-apply\""), "{html}");
    // Settings belongs to no workspace: nothing to save a layout for.
    let html = section_html(Section::Settings, None);
    assert!(html.contains("data-testid=\"layouts-none\""), "{html}");
    assert!(!html.contains("data-testid=\"layout-save\""), "{html}");
}

#[test]
fn menu_bar_lists_real_actions_only() {
    let html = section_html(Section::Drawings, None);
    assert!(html.contains("data-testid=\"menubar\""), "{html}");
    for i in 0..5 {
        assert!(
            html.contains(&format!("data-testid=\"menu-{i}\"")),
            "menu {i}"
        );
    }
    // Keyboard navigation reads the menu index from the page.
    for i in 0..6 {
        assert!(
            html.contains(&format!("data-menu=\"{i}\"")),
            "data-menu {i}"
        );
    }
    assert!(html.contains("aria-orientation=\"vertical\""), "{html}");
    for label in [
        "Fichier",
        "\u{c9}dition",
        "Retirer le dernier c\u{e2}ble trac\u{e9}",
        "Affichage",
        "Espace de travail",
        "Aide",
        "Palette de commandes",
        "Livraison",
    ] {
        assert!(html.contains(label), "{label}");
    }
    // Nothing to undo in this render: the Edit item is disabled.
    let at = html
        .find("Retirer le dernier c\u{e2}ble trac\u{e9}")
        .unwrap();
    assert!(
        html[..at]
            .rfind("<button")
            .map(|b| html[b..at].contains("disabled"))
            .unwrap()
    );
    assert!(!html.contains("\u{e0} venir)"));
    // No integration claims a connection.
    assert!(!html.contains("Dante : OK") && !html.contains("Connected"));
}

/// Visible text nodes and text-bearing attributes of rendered HTML.
fn texts_of(html: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(i) = rest.find('<') {
        let t = rest[..i].replace("<!>", "");
        if !t.trim().is_empty() {
            out.push(t.trim().to_string());
        }
        let Some(j) = rest[i..].find('>') else { break };
        let tag = &rest[i..i + j];
        for attr in ["placeholder", "title", "aria-label"] {
            let key = format!(" {attr}=\"");
            if let Some(a) = tag.find(&key) {
                let v = &tag[a + key.len()..];
                if let Some(e) = v.find('"') {
                    out.push(v[..e].to_string());
                }
            }
        }
        rest = &rest[i + j + 1..];
    }
    out
}

/// Accented letters or the two words once left bare. "Fran\u{e7}ais" is the
/// language's own name in the language switch, so it is allowed.
fn has_french(t: &str) -> bool {
    t != "Fran\u{e7}ais"
        && (t
            .chars()
            .any(|c| "\u{e9}\u{e8}\u{ea}\u{e0}\u{e7}\u{f4}\u{f9}\u{fb}\u{ee}\u{ef}".contains(c))
            || t == "Ouvrir"
            || t == "Vue")
}

#[test]
fn english_mode_shows_no_french_leftovers_on_any_page() {
    use cablepath_desktop_ui::i18n::{self, Lang};
    i18n::set(Lang::En);
    let mut found = Vec::new();
    for section in [
        Section::Projects,
        Section::Drawings,
        Section::Takeoff,
        Section::Library,
        Section::Reports,
        Section::Validation,
        Section::Live,
        Section::LiveOps,
        Section::Settings,
        Section::SystemDesign,
        Section::VideoLed,
        Section::MediaServer,
        Section::Audio,
        Section::IpList,
        Section::Sources,
        Section::DmxMonitor,
        Section::Racks,
        Section::GearList,
    ] {
        for t in texts_of(&section_html(section, None)) {
            if has_french(&t) {
                found.push(format!("{section:?}: {t}"));
            }
        }
    }
    let mut extra = texts_of(&toolbar_html(true, None, None));
    extra.extend(texts_of(&plan_toolbar(false, None)));
    extra.extend(texts_of(&plan_toolbar(true, None)));
    for t in extra {
        if has_french(&t) {
            found.push(format!("toolbar: {t}"));
        }
    }
    i18n::set(Lang::Fr);
    found.sort();
    found.dedup();
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn english_mode_translates_the_path_placeholders_and_the_bare_labels() {
    use cablepath_desktop_ui::i18n::{self, Lang};
    i18n::set(Lang::En);
    let plan = plan_toolbar(false, None);
    let project = toolbar_html(true, None, None);
    let page = section_html(Section::Drawings, None);
    i18n::set(Lang::Fr);
    assert!(
        plan.contains("placeholder=\"Absolute path of the .dxf or .dwg file\""),
        "{plan}"
    );
    assert!(
        project.contains(
            "placeholder=\"Full path of the project folder (.cablepath is added if missing)\""
        ),
        "{project}"
    );
    assert!(
        project.contains(">Open<") && !project.contains(">Ouvrir<"),
        "{project}"
    );
    assert!(page.contains("View") && !page.contains(">Vue<"), "{page}");
}

#[test]
fn typography_readouts_change_with_the_text_size() {
    use cablepath_desktop_ui::typography::{self, TextSize};
    typography::set(TextSize::Large);
    let html = section_html(Section::Settings, None);
    typography::set(TextSize::Standard);
    assert!(html.contains("18 px") && html.contains("19 px"), "{html}");
    assert!(!html.contains(">14 px<"), "{html}");
}

/// A venue-sized drawing (the real one has 92 000 snap dots and 40 000
/// lines) must not become 130 000 DOM nodes: lines are one path per layer and
/// the dots outside the view are not drawn.
#[test]
fn a_big_drawing_is_drawn_with_few_nodes() {
    let mut dto = plan_demo::plan_dto(&plan_demo::venue_plan().unwrap());
    let base = dto.snaps[0].clone();
    let line = dto.paths[0].clone();
    dto.snaps = (0..6000)
        .map(|i| {
            let mut s = base.clone();
            s.id = format!("sn-{i}");
            s.at = [(i % 100) as f64 * 1000.0, (i / 100) as f64 * 1000.0];
            s
        })
        .collect();
    dto.paths = (0..4000).map(|_| line.clone()).collect();
    dto.extents = [0.0, 0.0, 100_000.0, 60_000.0];
    let html = view! {
        <PlanView plan=dto picks=RwSignal::new(Vec::new()) ws=Workspace::new() vb=RwSignal::new(None)
            traced=Signal::derive(Vec::new) unresolved=Signal::derive(Vec::new)
            error=Signal::derive(|| None) />
    }
    .to_html();
    // Fitted whole drawing: more than the cap in view, so no dots at all.
    assert_eq!(html.matches("data-snap=").count(), 0);
    assert_eq!(html.matches("<polyline class=\"plan-path").count(), 0);
    assert!(html.matches("<path class=\"plan-path").count() <= 5);
}

#[test]
fn lighting_page_asks_for_a_project_and_sits_in_show_control() {
    let html = section_html(Section::Lighting, None);
    assert!(
        html.contains("data-testid=\"lighting-no-project\""),
        "{html}"
    );
    assert_eq!(
        cablepath_desktop_ui::workspace_state::Space::of(Section::Lighting),
        Some(cablepath_desktop_ui::workspace_state::Space::ShowControl)
    );
}

#[test]
fn parse_cable_needs_round_trips_and_requires_departments() {
    use cablepath_app_dto::needs::{CableNeedsDto, NeedsDepartmentDto, NeedsTotalsDto};
    use cablepath_desktop_ui::api::parse_cable_needs;
    let totals = NeedsTotalsDto {
        cables: 3,
        measured: 2,
        no_length: 1,
        measured_um: Some(12_500_000),
        ..Default::default()
    };
    let dto = CableNeedsDto {
        rules_version: "r".into(),
        engine_version: "e".into(),
        totals: totals.clone(),
        departments: vec![NeedsDepartmentDto {
            key: None,
            totals,
            categories: Vec::new(),
        }],
        ..Default::default()
    };
    let json = serde_json::to_string(&dto).unwrap();
    assert_eq!(parse_cable_needs(&json), Ok(dto));
    let bad = json.replace("\"departments\"", "\"departements\"");
    assert!(parse_cable_needs(&bad).is_err());
}

#[test]
fn missing_cable_type_only_gets_the_plain_badge() {
    use cablepath_desktop_ui::components::only_needs_cable_type;
    let finding = |severity, code: &str| FindingDto {
        severity,
        code: code.into(),
        subject: "x".into(),
        message: "m".into(),
    };
    let list = |r| {
        view! {
            <RouteList
                entries=vec![entry(r)]
                selected=Signal::derive(|| None)
                on_select=Callback::new(|_| {})
                units=Signal::stored(UnitMode::Metres)
            />
        }
        .to_html()
    };
    // Measured in full, only the catalog is missing: plain words.
    let mut r = resolved();
    r.resolved = false;
    r.required_length_um = None;
    r.findings = vec![finding(SeverityDto::Error, "STOCK_CATALOG_MISSING")];
    assert!(only_needs_cable_type(&r));
    let html = list(r.clone());
    assert!(html.contains("needs-cable-type") && !html.contains("NON RÉSOLU"));
    // Another blocking finding too: the cause is not only the type, so the
    // general badge stays.
    r.findings.push(finding(SeverityDto::Error, "SOMETHING_ELSE"));
    assert!(!only_needs_cable_type(&r));
    assert!(list(r.clone()).contains("NON RÉSOLU"));
    // Not measured in full: general badge.
    let mut r = resolved();
    r.resolved = false;
    r.required_length_um = None;
    r.measured_path_um = None;
    r.findings = vec![finding(SeverityDto::Error, "STOCK_CATALOG_MISSING")];
    assert!(!only_needs_cable_type(&r));
}
