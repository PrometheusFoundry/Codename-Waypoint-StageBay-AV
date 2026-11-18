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
    assert!(html.contains("NON RÉSOLU"));
    assert!(html.contains("role=\"alert\""));
    assert!(html.contains("STOCK_CATALOG_INVALID"));
}

#[test]
fn resolved_result_has_no_not_resolved_marker() {
    let html = view! { <Breakdown result=resolved() /> }.to_html();
    assert!(!html.contains("not-resolved") && !html.contains("NON RÉSOLU"));
    assert!(!html.contains("role=\"alert\""));
}

#[test]
fn inconsistent_resolved_flag_renders_unresolved() {
    let mut r = resolved();
    r.required_length_um = None;
    assert!(r.resolved);
    let html = view! { <Breakdown result=r.clone() /> }.to_html();
    assert_eq!(cell(&html, "required-length"), "NON RÉSOLU");
    assert!(html.contains("data-testid=\"not-resolved\""));
    assert!(html.contains("role=\"alert\""));
    let list = view! {
        <RouteList
            entries=vec![entry(r)]
            selected=Signal::derive(|| None)
            on_select=Callback::new(|_| {})
        />
    }
    .to_html();
    assert!(list.contains("NON RÉSOLU") && !list.contains(">Résolu<"));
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
    assert_eq!(list.matches("NON RÉSOLU").count(), 1);
    assert_eq!(list.matches(">Résolu<").count(), 1);
}

#[test]
fn unresolved_segment_is_a_row_with_unresolved_instead_of_a_length() {
    let html = view! { <Breakdown result=unresolved() /> }.to_html();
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
    let html = view! { <Breakdown result=resolved() /> }.to_html();
    assert!(html.contains("S1") && html.contains("synthetic.dxf#S1"));
    assert!(html.contains("V1") && html.contains("Élévation Z r1"));
    assert!(html.contains("SL1") && html.contains("Mou de tirage r1"));
    assert!(!html.contains("VerticalTransition"));
}

#[test]
fn app_shows_synthetic_banner_and_engine_version() {
    let html = view! { <App /> }.to_html();
    assert!(html.contains("SYNTHETIC SAMPLE DATA"));
    assert!(html.contains("Moteur 0.1.0"));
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
    assert!(html.contains("Projet actif : C:/tmp/demo.cablepath"));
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
use cablepath_desktop_ui::format::{UnitMode, format_length, format_um};
use cablepath_desktop_ui::workspace_state::{Section, Selection, Workspace};

fn synthetic_snapshot() -> ProjectSnapshotDto {
    parse_snapshot(include_str!("../fixtures/snapshot.json")).unwrap()
}

/// The shell on the dashboard (the stat strip lives there only), with the
/// first route selected so the inspector is mounted.
fn command_center(summary: TakeoffSummaryDto) -> String {
    section_html(Section::Dashboard, Some(summary))
}

fn section_html(section: Section, summary: Option<TakeoffSummaryDto>) -> String {
    let (entries, _) = entries_from_snapshot(synthetic_snapshot()).unwrap();
    let section = RwSignal::new(section);
    let first = "R-001".to_string();
    match summary {
        Some(s) => view! { <AppView entries=entries synthetic=true error=None summary=s section=section initial_selected=first /> }.to_html(),
        None => view! { <AppView entries=entries synthetic=true error=None section=section /> }.to_html(),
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
    assert!(html.contains("exclus du total"));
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
fn unbuilt_parts_are_labelled_and_exports_are_disabled() {
    let html = command_center(synthetic_snapshot().summary);
    for title in [
        "Plan CAO 2D",
        "Calques CAO (DXF)",
        "Blocs \u{e9}quipements (INSERT)",
    ] {
        assert!(html.contains(title), "{title}");
    }
    assert!(html.matches("data-testid=\"not-built\"").count() >= 3);
    for export in ["XLSX", "PDF A1", "CSV \u{e9}tiquettes"] {
        let at = html.find(&format!(">{export}<")).expect(export);
        let tag = &html[html[..at].rfind("<button").unwrap()..at];
        assert!(tag.contains("disabled"), "{export} must be disabled");
    }
}

#[test]
fn title_bar_never_claims_a_frozen_revision() {
    let html = command_center(synthetic_snapshot().summary);
    assert!(html.contains("Brouillon \u{b7} non fig\u{e9}"));
    assert!(!html.contains("FIG\u{c9}E"));
    assert!(html.contains("Hors-ligne"));
}

#[test]
fn inspector_shows_the_core_margin_for_the_selected_resolved_route() {
    let html = command_center(synthetic_snapshot().summary);
    // R-001 is selected first; 30 m stock minus 25.9 m required, from the core.
    let margin = testid_text(&html, "stock-margin", "</p>");
    assert!(margin.starts_with("+4.100 m"), "{margin}");
}

#[test]
fn blocking_count_names_the_unresolved_routes() {
    let html = command_center(synthetic_snapshot().summary);
    let n = testid_text(&html, "blocking-count", "</span>");
    assert!(n.starts_with('2'), "{n}");
}

#[test]
fn unit_modes_show_the_same_exact_integer() {
    assert_eq!(format_length(25_900_000, UnitMode::Metres), "25.900 m");
    assert_eq!(format_um(25_900_000), "25\u{2009}900\u{2009}000 \u{b5}m");
    assert_eq!(
        format_length(25_000_400, UnitMode::Both),
        "25.000400 m (25\u{2009}000\u{2009}400 \u{b5}m)"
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
fn kpi_ribbon_and_donut_show_the_core_counts() {
    let html = command_center(synthetic_snapshot().summary);
    assert_eq!(testid_text(&html, "kpi-routes", "</span>"), "3");
    assert_eq!(testid_text(&html, "kpi-resolved", "</span>"), "1");
    assert_eq!(testid_text(&html, "donut-resolved", "</span>"), "1");
    assert_eq!(testid_text(&html, "donut-unresolved", "</span>"), "2");
    assert!(html.contains("Distribution des statuts"));
}

#[test]
fn footer_pills_never_invent_a_zoom_or_coordinates() {
    let html = command_center(synthetic_snapshot().summary);
    assert!(testid_text(&html, "pill-units", "</span>").starts_with("Unit\u{e9}s : "));
    for id in ["pill-zoom", "pill-coords"] {
        let t = testid_text(&html, id, "</span>");
        assert!(t.ends_with('\u{2014}'), "{id}: {t}");
        assert!(!t.chars().any(|c| c.is_ascii_digit()), "{id}: {t}");
    }
}

// ---- DXF plan and tracing (append only) ----

use cablepath_desktop_ui::plan::{PlanInventory, PlanView};
use cablepath_desktop_ui::plan_demo;

fn equip_snap(plan: &cablepath_cad::Plan, tag: &str) -> String {
    plan.equipment
        .iter()
        .find(|b| b.tag.as_deref() == Some(tag))
        .unwrap()
        .snap_id()
}

#[test]
fn plan_view_draws_the_drawing_and_offers_tracing() {
    let plan = plan_demo::venue_plan().unwrap();
    let dto = plan_demo::plan_dto(&plan);
    let snaps = dto.snaps.len();
    let html = view! {
        <PlanView plan=dto picks=RwSignal::new(Vec::new()) tracing=RwSignal::new(false)
            traced=Signal::derive(Vec::new) route_layers=vec!["AV-TRAY".to_string()]
            error=Signal::derive(|| None) on_finish=Callback::new(|_| {}) />
    }
    .to_html();
    assert_eq!(html.matches("data-snap=").count(), snaps);
    for tag in ["RACK-01", "SPK-L", "SPK-R", "PJ-01"] {
        assert!(html.contains(&format!(">{tag}<")), "{tag}");
    }
    assert!(html.contains("Unit\u{e9}s : mm (INSUNITS 4)"));
    assert!(html.contains("Chemins suivis : AV-TRAY"));
    assert!(html.contains("data-testid=\"start-trace\""));
    // The plan view shows no lengths of its own.
    assert!(!html.contains(" m<") && !html.contains("\u{b5}m"));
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
    let l = plan_demo::loaded(&done);
    let ids: Vec<_> = l.entries.iter().map(|e| e.route_id.as_str()).collect();
    assert_eq!(ids, ["C-001", "C-002", "C-003"]);
    assert_eq!(l.summary.resolved_count, 3);
    // 40 + 40 + 7 m along the synthetic tray network.
    assert_eq!(l.summary.total_required_resolved_um, Some(87_000_000));
    assert_eq!(l.entries[0].label, "SYNTHETIC: RACK-01 \u{2192} SPK-L");
    assert_eq!(plan_demo::traced_paths(&done)[0].points.len(), 5);
}

#[test]
fn plan_inventory_lists_layers_and_equipment() {
    let dto = plan_demo::plan_dto(&plan_demo::venue_plan().unwrap());
    let html = view! { <PlanInventory plan=dto /> }.to_html();
    assert!(html.contains(">AV-TRAY<") && html.contains(">A-WALL<"));
    assert!(html.contains("RACK-01") && html.contains("AV_RACK"));
}

// ---- Desktop plan toolbar and IPC payloads (append only) ----

use cablepath_desktop_ui::plan::PlanToolbar;

fn plan_toolbar(open: bool, error: Option<&str>) -> String {
    let error = error.map(str::to_string);
    view! {
        <PlanToolbar path=RwSignal::new(String::new()) open=Signal::stored(open)
            can_undo=Signal::stored(false) busy=Signal::stored(false)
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
fn rail_has_six_labelled_sections_and_marks_the_active_one() {
    let html = section_html(Section::Drawings, None);
    for label in [
        "Tableau de bord",
        "Projets",
        "Plans",
        "Takeoff",
        "Rapports",
        "R\u{e9}glages",
    ] {
        assert!(html.contains(&format!("aria-label=\"{label}\"")), "{label}");
        assert!(html.contains(&format!("data-tip=\"{label}\"")), "{label}");
    }
    assert_eq!(html.matches("aria-current=\"page\"").count(), 1);
    let at = html.find("aria-current=\"page\"").unwrap();
    let tag = &html[html[..at].rfind("<button").unwrap()..at];
    assert!(tag.contains("aria-label=\"Plans\""), "{tag}");
}

#[test]
fn stat_strip_is_on_the_dashboard_only() {
    let drawings = section_html(Section::Drawings, Some(synthetic_snapshot().summary));
    assert!(!drawings.contains("data-testid=\"kpi-routes\""));
    let dash = section_html(Section::Dashboard, Some(synthetic_snapshot().summary));
    assert!(dash.contains("data-testid=\"kpi-routes\""));
    assert!(dash.contains("Projets r\u{e9}cents") && dash.contains("Aucun dessin ouvert"));
}

#[test]
fn status_bar_and_top_bar_show_only_what_is_true() {
    let html = section_html(Section::Drawings, Some(synthetic_snapshot().summary));
    assert!(html.contains("Non enregistr\u{e9} \u{b7} en m\u{e9}moire"));
    assert!(!html.contains(">Enregistr\u{e9}<"));
    assert_eq!(
        testid_text(&html, "status-cables", "</span>"),
        "C\u{e2}bles 1 r\u{e9}solus / 3"
    );
    // No drawing is open: no cursor and no zoom are invented.
    assert!(html.contains("X, Y : "));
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
    assert!(obj.contains("Objet du dessin"));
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
    assert!(projects.contains("Concept \u{b7} non construit") && projects.contains("Pull sheets"));
    assert!(projects.contains("Magasin de projets"));
    let takeoff = section_html(Section::Takeoff, s.clone());
    assert!(takeoff.contains("data-testid=\"takeoff-full\""));
    let reports = section_html(Section::Reports, s.clone());
    assert!(reports.contains("data-testid=\"report-preview\"") && reports.contains("R-001"));
    for fmt in ["CSV", "XLSX", "PDF"] {
        let at = reports.find(&format!(">{fmt}<")).expect(fmt);
        let tag = &reports[reports[..at].rfind("<button").unwrap()..at];
        assert!(tag.contains("disabled") && tag.contains("M5"), "{fmt}");
    }
    let settings = section_html(Section::Settings, s);
    for unit in ["ft-in", "m + ft-in", "\u{b5}m"] {
        assert!(settings.contains(&format!(">{unit}<")), "{unit}");
    }
    assert!(settings.contains("d\u{e9}cid\u{e9}, moteur \u{e0} venir"));
}

#[test]
fn dock_height_is_clamped() {
    use cablepath_desktop_ui::takeoff::clamp_dock_height;
    assert_eq!(clamp_dock_height(10.0, 960.0), 120.0);
    assert_eq!(clamp_dock_height(300.0, 960.0), 300.0);
    assert_eq!(clamp_dock_height(900.0, 960.0), 576.0);
    assert_eq!(clamp_dock_height(50.0, 100.0), 120.0);
}
