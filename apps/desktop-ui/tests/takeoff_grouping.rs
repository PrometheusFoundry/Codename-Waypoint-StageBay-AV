//! Takeoff manager (spec §10, stage 10b): groups from the core with their
//! totals, collapsing, and inline type and notes on traced rows. Display
//! only: every group total shown is the core's. Native SSR.
#![recursion_limit = "512"]
use cablepath_app_dto::{CalculationResultDto, StockLineDto, TakeoffGroupDto, TakeoffSummaryDto};
use cablepath_desktop_ui::components::{
    GroupBy, ProjectCtl, RouteEntry, RowEdit, TakeoffCtl, TakeoffGrouping, TakeoffTable,
    group_title, groups_for, summary_stock, summary_stock_sources, summary_total,
};
use cablepath_desktop_ui::format::{UnitMode, format_length};
use cablepath_desktop_ui::sections::TakeoffSection;
use leptos::prelude::*;

fn resolved() -> CalculationResultDto {
    serde_json::from_str(include_str!("../fixtures/resolved.json")).unwrap()
}

fn entry(id: &str, ty: Option<&str>, traced: bool) -> RouteEntry {
    let mut r = resolved();
    r.route_id = id.into();
    RouteEntry {
        drawing: None,
        route_id: id.into(),
        label: id.into(),
        from: Some("RACK-01".into()),
        to: Some("SPK".into()),
        cable_type: ty.map(str::to_string),
        connector: None,
        notes: if id == "C-1" {
            "rouge".into()
        } else {
            String::new()
        },
        traced,
        sheet_length: None,
        result: r,
    }
}

fn group(by: &str, key: Option<&str>, ids: &[&str], total: Option<i64>) -> TakeoffGroupDto {
    TakeoffGroupDto {
        by: by.into(),
        key: key.map(str::to_string),
        route_ids: ids.iter().map(|s| s.to_string()).collect(),
        summary: TakeoffSummaryDto {
            route_count: ids.len() as u32,
            resolved_count: u32::from(total.is_some()),
            unresolved_route_ids: Vec::new(),
            total_required_resolved_um: total,
            stock: total
                .map(|_| {
                    vec![StockLineDto {
                        catalog_revision: "inv-1".into(),
                        length_um: 15_240_000,
                        count: 2,
                    }]
                })
                .unwrap_or_default(),
            margins: Vec::new(),
        },
    }
}

fn core_groups() -> Vec<TakeoffGroupDto> {
    vec![
        group("type", Some("XLR3"), &["C-10", "C-1"], Some(20_000_000)),
        group("type", None, &["SHEET-9"], None),
        group("type", Some("Cat6"), &["C-2"], Some(7_000_000)),
        group("status", Some("untraced"), &["SHEET-9"], None),
        group(
            "status",
            Some("resolved"),
            &["C-10", "C-1", "C-2"],
            Some(27_000_000),
        ),
    ]
}

#[test]
fn groups_come_in_natural_order_with_lines_without_a_value_last() {
    let g = core_groups();
    let keys =
        |by| -> Vec<Option<String>> { groups_for(&g, by).into_iter().map(|g| g.key).collect() };
    assert_eq!(
        keys(GroupBy::CableType),
        vec![Some("Cat6".into()), Some("XLR3".into()), None]
    );
    // Status keeps the core's order (problems first).
    assert_eq!(
        keys(GroupBy::Status),
        vec![Some("untraced".into()), Some("resolved".into())]
    );
    assert!(groups_for(&g, GroupBy::None).is_empty());
    assert!(groups_for(&g, GroupBy::From).is_empty());
    for b in GroupBy::ALL {
        assert_eq!(GroupBy::from_attr(b.attr()), b);
    }
    assert_eq!(
        group_title(GroupBy::Status, Some("untraced")),
        "Non trac\u{e9}s"
    );
    assert_eq!(group_title(GroupBy::CableType, None), "Sans type");
    assert_eq!(group_title(GroupBy::To, Some("SPK")), "SPK");
}

#[test]
fn group_rows_show_the_core_totals_and_collapse() {
    let v = vec![
        entry("SHEET-9", None, false),
        entry("C-1", Some("XLR3"), true),
        entry("C-10", Some("XLR3"), true),
        entry("C-2", Some("Cat6"), true),
    ];
    let units = Signal::stored(UnitMode::FeetInches);
    let grouping = TakeoffGrouping {
        by: RwSignal::new(GroupBy::CableType),
        collapsed: RwSignal::new(Vec::new()),
        groups: Signal::stored(core_groups()),
    };
    let html = view! { <TakeoffTable entries=v.clone() units=units on_select=Callback::new(|_| {})
    selection=RwSignal::new(Vec::new()) grouping=grouping /> }
    .to_html();
    assert_eq!(
        html.matches("data-testid=\"tk-group\"").count(),
        3,
        "{html}"
    );
    // Headings in order, each followed by its own rows.
    let at = |s: &str| html.find(s).unwrap_or_else(|| panic!("{s}"));
    assert!(at(">Cat6<") < at("data-route-row=\"C-2\""));
    assert!(at("data-route-row=\"C-2\"") < at(">XLR3<"));
    assert!(at(">XLR3<") < at("data-route-row=\"C-1\""));
    assert!(at("data-route-row=\"C-10\"") < at(">Sans type<"));
    assert!(at(">Sans type<") < at("data-route-row=\"SHEET-9\""));
    // The group total and stock are the core's summary, formatted only.
    let s = core_groups()[0].summary.clone();
    assert!(
        html.contains(&summary_total(&s, UnitMode::FeetInches)),
        "{html}"
    );
    assert!(html.contains(&format_length(20_000_000, UnitMode::FeetInches)));
    assert!(summary_stock(&s, UnitMode::FeetInches).starts_with("2 \u{d7} "));
    assert!(!summary_stock(&s, UnitMode::FeetInches).contains("inv-1"));
    assert_eq!(summary_stock_sources(&s), "Catalogue : inv-1");
    assert!(html.contains("title=\"Catalogue : inv-1\""), "{html}");
    assert!(html.contains("2 c\u{e2}bles"));
    assert!(!html.contains("hidden"), "{html}");
    // Collapsing XLR3 hides its two rows, not the others.
    grouping.collapsed.set(vec!["type\u{1f}XLR3".into()]);
    let html = view! { <TakeoffTable entries=v units=units on_select=Callback::new(|_| {})
    selection=RwSignal::new(Vec::new()) grouping=grouping /> }
    .to_html();
    assert_eq!(html.matches("class=\"hidden\"").count(), 2, "{html}");
    assert!(html.contains("aria-expanded=\"false\""));
}

#[test]
fn traced_rows_edit_type_and_notes_in_place() {
    let v = vec![
        entry("SHEET-9", Some("XLR3"), false),
        entry("C-1", Some("XLR3"), true),
    ];
    let units = Signal::stored(UnitMode::FeetInches);
    let edit = RowEdit {
        ctl: TakeoffCtl::inert(),
        types: StoredValue::new(vec!["SDI".to_string()]),
    };
    let html = view! { <TakeoffTable entries=v.clone() units=units on_select=Callback::new(|_| {}) edit=edit /> }
        .to_html();
    // One select and one notes field: the traced row only.
    assert_eq!(
        html.matches("data-testid=\"tk-row-type\"").count(),
        1,
        "{html}"
    );
    assert_eq!(html.matches("data-testid=\"tk-row-notes\"").count(), 1);
    // The current type is offered even when not in the list, and chosen.
    assert!(html.contains(">XLR3<") && html.contains(">SDI<"), "{html}");
    assert!(html.contains("value=\"rouge\""), "{html}");
    // Without editing: plain text.
    let html =
        view! { <TakeoffTable entries=v units=units on_select=Callback::new(|_| {}) /> }.to_html();
    assert!(!html.contains("tk-row-type") && !html.contains("tk-row-notes"));
}

#[test]
fn the_group_choice_shows_only_with_an_open_project() {
    let v = vec![entry("C-1", Some("XLR3"), true)];
    let html = view! { <TakeoffSection entries=v.clone() units=Signal::stored(UnitMode::FeetInches)
    selected=Signal::stored(None) on_select=Callback::new(|_| {})
    project=Some(ProjectCtl::inert(true, true)) selection=RwSignal::new(Vec::new()) /> }
    .to_html();
    assert!(html.contains("data-testid=\"tk-group-by\""), "{html}");
    assert!(html.contains("Grouper par") && html.contains(">Statut<"));
    assert!(html.contains("data-testid=\"tk-row-type\""));
    let html = view! { <TakeoffSection entries=v units=Signal::stored(UnitMode::FeetInches)
    selected=Signal::stored(None) on_select=Callback::new(|_| {}) /> }
    .to_html();
    assert!(!html.contains("tk-group-by") && !html.contains("tk-row-type"));
}
