//! Cable Path bottom tabs and the explorer groups: counts and ids only.
#![recursion_limit = "512"]
use cablepath_app_dto::CalculationResultDto;
use cablepath_desktop_ui::components::RouteEntry;
use cablepath_desktop_ui::schedule_tabs::*;
use leptos::prelude::*;

fn entry(id: &str, ty: Option<&str>, traced: bool, sheet: Option<&str>) -> RouteEntry {
    let mut r: CalculationResultDto =
        serde_json::from_str(include_str!("../fixtures/resolved.json")).unwrap();
    r.route_id = id.into();
    RouteEntry {
        route_id: id.into(),
        label: format!("Libell\u{e9} {id}"),
        from: None,
        to: None,
        cable_type: ty.map(str::to_string),
        connector: None,
        notes: String::new(),
        traced,
        sheet_length: sheet.map(str::to_string),
        drawing: None,
        result: r,
    }
}

fn sample() -> Vec<RouteEntry> {
    vec![
        entry("C-1", Some("XLR"), true, None),
        entry("C-2", None, true, None),
        entry("C-3", Some("Cat6"), false, Some("45'")),
        entry("C-4", Some("XLR"), true, Some("30'")),
    ]
}

#[test]
fn groups_are_alphabetical_with_untyped_last_and_keep_list_order() {
    let g = group_by_type(&sample());
    let names: Vec<&str> = g.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(names, ["Cat6", "XLR", NO_TYPE]);
    let xlr: Vec<&str> = g[1].cables.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(xlr, ["C-1", "C-4"]);
}

#[test]
fn pull_sheet_lines_are_those_with_a_sheet_length_or_not_traced() {
    let e = sample();
    let ids: Vec<&str> = sheet_lines(&e)
        .iter()
        .map(|e| e.route_id.as_str())
        .collect();
    assert_eq!(ids, ["C-3", "C-4"]);
}

#[test]
fn the_tabs_render_counts_and_never_a_length_total() {
    let html = view! { <StatsTab entries=sample() /> }.to_html();
    assert!(html.contains("data-testid=\"tab-stats\""), "{html}");
    assert_eq!(
        html.matches("data-testid=\"stat-row\"").count(),
        3,
        "{html}"
    );
    assert!(html.contains("data-testid=\"stat-total\""));
    let sheets = view! { <PullSheetsTab entries=sample() /> }.to_html();
    assert!(
        sheets.contains("45'") && sheets.contains("Non trac\u{e9}"),
        "{sheets}"
    );
    let none = view! { <PullSheetsTab entries=vec![entry("C-9", None, true, None)] /> }.to_html();
    assert!(none.contains("tab-pullsheets-empty"), "{none}");
    let groups = view! { <GroupsTab entries=sample() /> }.to_html();
    assert!(groups.contains("C-1, C-4"), "{groups}");
}

#[test]
fn the_bottom_tabs_have_stable_codes() {
    let codes: Vec<&str> = BottomTab::ALL.iter().map(|t| t.code()).collect();
    assert_eq!(
        codes,
        ["tracks", "schedule", "pullsheets", "groups", "stats", "needs"]
    );
    assert_eq!(BottomTab::default(), BottomTab::Tracks);
}
