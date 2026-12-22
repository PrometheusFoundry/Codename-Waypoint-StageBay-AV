//! Takeoff manager (spec §10, stage 10a): sorting, multi-selection, the bulk
//! bar and the plan framing of a takeoff row. Display only: every length
//! compared or shown is a core value. Native SSR.
#![recursion_limit = "512"]
use cablepath_app_dto::{CableTypeDto, CalculationResultDto};
use cablepath_desktop_ui::api;
use cablepath_desktop_ui::canvas::{MAX_ZOOM, fit_view_box, route_view_box};
use cablepath_desktop_ui::components::{
    BulkBar, ProjectCtl, RouteEntry, SortKey, TakeoffCtl, TakeoffTable, natural_cmp, sort_entries,
    type_choices, visible_ids,
};
use cablepath_desktop_ui::format::UnitMode;
use cablepath_desktop_ui::sections::TakeoffSection;
use cablepath_desktop_ui::workspace_state::TakeoffFilter;
use leptos::prelude::*;

fn resolved() -> CalculationResultDto {
    serde_json::from_str(include_str!("../fixtures/resolved.json")).unwrap()
}
fn unresolved() -> CalculationResultDto {
    serde_json::from_str(include_str!("../fixtures/unresolved.json")).unwrap()
}

fn entry(id: &str, r: CalculationResultDto, ty: Option<&str>, to: Option<&str>) -> RouteEntry {
    RouteEntry {
        route_id: id.into(),
        label: id.into(),
        from: Some("RACK-01".into()),
        to: to.map(str::to_string),
        cable_type: ty.map(str::to_string),
        connector: None,
        notes: String::new(),
        traced: true,
        sheet_length: None,
        drawing: None,
        result: r,
    }
}

fn with_total(id: &str, um: i64) -> RouteEntry {
    let mut r = resolved();
    r.route_id = id.into();
    r.required_length_um = Some(um);
    entry(id, r, Some("XLR3"), Some("SPK"))
}

fn ids(v: &[RouteEntry]) -> Vec<&str> {
    v.iter().map(|e| e.route_id.as_str()).collect()
}

#[test]
fn ids_sort_naturally() {
    use std::cmp::Ordering::*;
    assert_eq!(natural_cmp("C-2", "C-10"), Less);
    assert_eq!(natural_cmp("c-010", "C-10"), Equal);
    assert_eq!(natural_cmp("PJ-01", "MON-09"), Greater);
    assert_eq!(natural_cmp("A", "A1"), Less);
}

#[test]
fn sorting_keeps_missing_values_last_in_both_directions() {
    let mut v = vec![
        entry("C-10", unresolved(), None, None),
        with_total("C-2", 30_000_000),
        with_total("C-1", 10_000_000),
        entry("SHEET-9", unresolved(), Some("SDI"), Some("PJ-01")),
    ];
    v[3].traced = false;
    sort_entries(&mut v, SortKey::Id, false);
    assert_eq!(ids(&v), ["C-1", "C-2", "C-10", "SHEET-9"]);
    sort_entries(&mut v, SortKey::Total, false);
    assert_eq!(ids(&v)[..2], ["C-1", "C-2"]);
    sort_entries(&mut v, SortKey::Total, true);
    assert_eq!(ids(&v)[..2], ["C-2", "C-1"], "unresolved totals stay last");
    sort_entries(&mut v, SortKey::CableType, false);
    assert_eq!(
        ids(&v)[..3],
        ["SHEET-9", "C-2", "C-1"],
        "SDI < XLR3, no type last"
    );
    assert_eq!(ids(&v)[3], "C-10");
    sort_entries(&mut v, SortKey::To, true);
    assert_eq!(ids(&v)[3], "C-10", "no destination last, even descending");
}

#[test]
fn select_all_takes_the_rows_shown() {
    let v = vec![
        with_total("C-1", 10_000_000),
        entry("C-2", unresolved(), None, None),
        entry("PJ-01", unresolved(), Some("SDI"), None),
    ];
    assert_eq!(
        visible_ids(&v, TakeoffFilter::All, ""),
        ["C-1", "C-2", "PJ-01"]
    );
    assert_eq!(
        visible_ids(&v, TakeoffFilter::Unresolved, ""),
        ["C-2", "PJ-01"]
    );
    // The cable type is searched too.
    assert_eq!(visible_ids(&v, TakeoffFilter::All, "sdi"), ["PJ-01"]);
}

#[test]
fn the_table_ticks_rows_and_sorts_from_its_headers() {
    let v = vec![
        with_total("C-1", 10_000_000),
        entry("C-2", unresolved(), None, None),
    ];
    let sel = RwSignal::new(vec!["C-2".to_string()]);
    let html = view! { <TakeoffTable entries=v.clone() units=Signal::stored(UnitMode::FeetInches)
    on_select=Callback::new(|_| {}) selection=sel /> }
    .to_html();
    assert_eq!(html.matches("data-testid=\"tk-row-check\"").count(), 2);
    assert!(!html.contains("disabled"), "{html}");
    assert_eq!(
        html.matches("class=\"ticked\"").count() + html.matches(" ticked\"").count(),
        1,
        "{html}"
    );
    for key in ["id", "cable-type", "from", "to", "measured", "total"] {
        assert!(html.contains(&format!("data-sort=\"{key}\"")), "{key}");
    }
    assert!(html.contains("aria-sort=\"none\""));
    // Without a selection signal (dock under the plan) the boxes stay off.
    let html = view! { <TakeoffTable entries=v units=Signal::stored(UnitMode::FeetInches)
    on_select=Callback::new(|_| {}) /> }
    .to_html();
    assert!(html.contains("disabled"), "{html}");
}

#[test]
fn the_bulk_bar_counts_the_selection_and_names_untraced_cables() {
    let mut sheet = entry("SHEET-9", unresolved(), None, Some("SPK-L"));
    sheet.traced = false;
    let v = vec![with_total("C-1", 10_000_000), sheet];
    let sel = RwSignal::new(vec![
        "C-1".to_string(),
        "SHEET-9".to_string(),
        "GONE".to_string(),
    ]);
    let html = view! { <BulkBar entries=v.clone() selection=sel ctl=TakeoffCtl::inert()
    types=vec!["XLR3".to_string(), "SDI".to_string()] /> }
    .to_html();
    // Ids no longer in the list are not counted.
    assert!(
        html.contains("2 c\u{e2}bles s\u{e9}lectionn\u{e9}s"),
        "{html}"
    );
    assert!(html.contains("data-testid=\"tk-bulk-untraced\""), "{html}");
    assert!(html.contains("SHEET-9"));
    for id in [
        "tk-bulk-type",
        "tk-bulk-assign",
        "tk-clear",
        "tk-export-sel-csv",
        "tk-export-sel-xlsx",
        "tk-export-sel-pdf",
    ] {
        assert!(html.contains(&format!("data-testid=\"{id}\"")), "{id}");
    }
    assert!(html.contains("Retirer le type") && html.contains(">XLR3<") && html.contains(">SDI<"));
    // Nothing ticked: the count says so and no untraced note.
    let html =
        view! { <BulkBar entries=v selection=RwSignal::new(Vec::new()) ctl=TakeoffCtl::inert()
        types=Vec::new() /> }
        .to_html();
    assert!(html.contains("Aucun c\u{e2}ble s\u{e9}lectionn\u{e9}"));
    assert!(!html.contains("tk-bulk-untraced"));
    assert!(html.contains("aucun type (biblioth\u{e8}que ou inventaire)"));
}

#[test]
fn the_takeoff_page_has_search_filter_and_bulk_actions_only_with_a_project() {
    let v = vec![with_total("C-1", 10_000_000)];
    let html = view! { <TakeoffSection entries=v.clone() units=Signal::stored(UnitMode::FeetInches)
    selected=Signal::stored(None) on_select=Callback::new(|_| {})
    project=Some(ProjectCtl::inert(true, true)) selection=RwSignal::new(Vec::new()) /> }
    .to_html();
    assert!(
        html.contains("data-testid=\"tk-search\"") && html.contains("data-testid=\"tk-filter\"")
    );
    assert!(html.contains("data-testid=\"tk-bulk\""), "{html}");
    // No project open: the list, search and filter, but no bulk actions and
    // no ticking.
    let html = view! { <TakeoffSection entries=v units=Signal::stored(UnitMode::FeetInches)
    selected=Signal::stored(None) on_select=Callback::new(|_| {}) /> }
    .to_html();
    assert!(html.contains("data-testid=\"tk-search\""));
    assert!(!html.contains("tk-bulk"));
    assert!(html.contains("disabled"));
}

#[test]
fn type_choices_put_library_types_first_and_skip_shadowed_families() {
    let t = |name: &str, archived: bool| CableTypeDto {
        name: name.into(),
        archived,
        ..Default::default()
    };
    let lib = vec![t("Micro M", false), t("Old", true), t("xlr3", false)];
    let fams = vec!["XLR3".to_string(), "SDI".to_string()];
    assert_eq!(type_choices(&lib, &fams), ["Micro M", "xlr3", "SDI"]);
}

#[test]
fn a_takeoff_row_frames_its_route_on_the_plan() {
    let fit = fit_view_box([0.0, 0.0, 10_000.0, 8_000.0]);
    let vb = route_view_box(&[[1_000.0, 1_000.0], [3_000.0, 2_000.0]], fit).unwrap();
    // 2000 wide route, 30 % margin, square, centred, y flipped.
    assert_eq!(vb, [1_000.0 - 300.0, -1_500.0 - 1_300.0, 2_600.0, 2_600.0]);
    // A single point is not zoomed past the limit.
    let vb = route_view_box(&[[5.0, 5.0]], fit).unwrap();
    assert!((fit[2].max(fit[3]) / vb[2] - MAX_ZOOM).abs() < 1e-9);
    // A route as big as the drawing: fit.
    assert_eq!(
        route_view_box(&[[0.0, 0.0], [10_000.0, 8_000.0]], fit),
        Some(fit)
    );
    assert_eq!(route_view_box(&[], fit), None);
}

#[test]
fn bulk_command_arguments() {
    let v = vec!["C-1".to_string(), "C-2".to_string()];
    assert_eq!(
        api::ws_cable_type_many_args(&v, Some("XLR3")),
        serde_json::json!({ "routeIds": ["C-1", "C-2"], "family": "XLR3" })
    );
    assert_eq!(
        api::ws_cable_type_many_args(&v, None),
        serde_json::json!({ "routeIds": ["C-1", "C-2"], "family": null })
    );
    assert_eq!(
        api::ws_export_selection_args("pdf", &v),
        serde_json::json!({ "format": "pdf", "routeIds": ["C-1", "C-2"] })
    );
}
