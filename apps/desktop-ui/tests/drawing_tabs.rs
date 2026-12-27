//! Drawing tabs and the "Plan" column (ADR-0011), on SYNTHETIC values.

use cablepath_app_dto::{CalculationResultDto, DrawingDto, UnrestoredRouteDto};
use cablepath_desktop_ui::components::{
    DrawingRef, InspectorTab, ProjectCtl, RouteDetails, RouteEntry, TakeoffTable, WorkspaceNotices,
    badges_from, untraced_state,
};
use cablepath_desktop_ui::drawing_tabs::DrawingTabs;
use cablepath_desktop_ui::format::UnitMode;
use leptos::prelude::*;

fn drawing(id: &str, active: bool, cables: u32) -> DrawingDto {
    DrawingDto {
        source_id: id.into(),
        name: format!("{id}.dwg"),
        active,
        route_count: cables,
        run_count: 0,
    }
}

fn unrestored(id: &str, on: &str, unmeasured: bool) -> UnrestoredRouteDto {
    UnrestoredRouteDto {
        route_id: id.into(),
        picks: vec!["a".into(), "b".into()],
        cable_type: None,
        reason: format!("raison {id}"),
        drawing_source_id: Some(on.into()),
        unmeasured,
    }
}

fn entry(id: &str, traced: bool, on: Option<(&str, bool)>) -> RouteEntry {
    let mut r: CalculationResultDto =
        serde_json::from_str(include_str!("../fixtures/resolved.json")).unwrap();
    r.route_id = id.into();
    RouteEntry {
        route_id: id.into(),
        label: String::new(),
        from: None,
        to: None,
        cable_type: None,
        connector: None,
        notes: String::new(),
        traced,
        sheet_length: None,
        drawing: on.map(|(name, open)| DrawingRef {
            source_id: name.into(),
            name: name.into(),
            open,
        }),
        result: r,
    }
}

fn tabs(list: Vec<DrawingDto>) -> String {
    let ctl = ProjectCtl::inert(true, true);
    ctl.drawings.set(list);
    view! { <DrawingTabs ctl=ctl /> }.to_html()
}

#[test]
fn only_a_closed_drawing_without_cables_can_be_removed() {
    assert!(!tabs(vec![]).contains("drawing-tabs"));
    let html = tabs(vec![
        drawing("salle", true, 0),
        drawing("scene", false, 2),
        drawing("vide", false, 0),
    ]);
    assert_eq!(html.matches("data-testid=\"drawing-tab\"").count(), 3);
    assert_eq!(html.matches("aria-pressed=\"true\"").count(), 1);
    assert!(html.contains("data-testid=\"drawing-add\""));
    let x: Vec<&str> = html
        .split("<button")
        .filter(|b| b.contains("data-testid=\"drawing-remove\""))
        .map(|b| &b[..b.find('>').unwrap()])
        .collect();
    assert_eq!(x.len(), 2, "none on the open drawing");
    assert!(x[0].contains("scene.dwg") && x[0].contains(" disabled"));
    assert!(x[1].contains("vide.dwg") && !x[1].contains(" disabled"));
}

#[test]
fn unread_drawings_offer_to_measure_and_failures_stay_listed() {
    let ctl = ProjectCtl::inert(true, true);
    ctl.drawings
        .set(vec![drawing("salle", true, 1), drawing("scene", false, 2)]);
    let html = || view! { <WorkspaceNotices ctl=ctl /> }.to_html();
    assert!(
        !html().contains("parked-cables"),
        "closed cables are measured"
    );
    ctl.unrestored.set(vec![
        unrestored("C-001", "scene", true),
        unrestored("C-002", "salle", false),
        unrestored("C-003", "scene", false),
    ]);
    let html = html();
    assert!(html.contains("data-testid=\"parked-cables\"") && html.contains("1 c\u{e2}ble(s)"));
    assert!(html.contains("data-testid=\"measure-drawings\""));
    assert!(html.contains("raison C-002") && html.contains("raison C-003"));
    assert!(!html.contains("raison C-001"));
}

#[test]
fn the_cable_list_names_the_drawing_only_when_there_are_several() {
    let table = |v: Vec<RouteEntry>| {
        view! { <TakeoffTable entries=v units=Signal::stored(UnitMode::FeetInches) on_select=Callback::new(|_: String| {}) /> }
            .to_html()
    };
    assert!(!table(vec![entry("C-001", true, None)]).contains("data-col=\"drawing\""));
    let unread = entry("C-003", false, Some(("scene.dwg", false)));
    assert_eq!(untraced_state(&unread), Some("sur un autre plan"));
    let html = table(vec![
        entry("C-001", true, Some(("salle.dwg", true))),
        entry("C-002", true, Some(("scene.dwg", false))),
        unread,
    ]);
    assert_eq!(html.matches("data-col=\"drawing\"").count(), 3);
    assert!(html.contains("salle.dwg") && html.contains("scene.dwg"));
    let cell = |id: &str, col: &str| {
        let row = &html[html.find(&format!("data-route-row=\"{id}\"")).unwrap()..];
        let cell = &row[row.find(&format!("data-col=\"{col}\"")).unwrap()..];
        cell[..cell.find("</td>").unwrap()].to_string()
    };
    for col in ["measured", "total"] {
        // Closed or open, the same lengths; none for a drawing not read.
        assert_eq!(cell("C-002", col), cell("C-001", col));
        assert!(cell("C-003", col).contains("sur un autre plan"));
    }
}

#[test]
fn a_cable_of_a_closed_drawing_is_edited_after_opening_it() {
    let here = entry("C-001", true, Some(("salle.dwg", true)));
    let away = entry("C-002", true, Some(("scene.dwg", false)));
    // Its path is not on the canvas, so neither is its length badge.
    let badges = badges_from(&[here.clone(), away.clone()]);
    assert_eq!(badges.len(), 1);
    assert_eq!(badges[0].route_id, "C-001");
    let details = |e: RouteEntry| {
        let ctl = ProjectCtl::inert(true, true);
        view! { <RouteDetails entry=e units=UnitMode::FeetInches margin_um=None tab=RwSignal::new(InspectorTab::Formula) project=Some(ctl) /> }.to_html()
    };
    let html = details(here);
    assert!(html.contains("edit-route") && !html.contains("open-its-drawing"));
    let html = details(away);
    assert!(!html.contains("edit-route") && html.contains("open-its-drawing"));
    assert!(html.contains("scene.dwg"));
}

#[test]
fn next_and_previous_drawing_wrap_round_the_tabs() {
    use cablepath_desktop_ui::drawing_tabs::neighbour;
    let l = vec![
        drawing("a", false, 0),
        drawing("b", true, 0),
        drawing("c", false, 0),
    ];
    assert_eq!(neighbour(&l, 1).as_deref(), Some("c"));
    assert_eq!(neighbour(&l, -1).as_deref(), Some("a"));
    let first = vec![drawing("a", true, 0), drawing("b", false, 0)];
    assert_eq!(neighbour(&first, -1).as_deref(), Some("b"));
    let last = vec![drawing("a", false, 0), drawing("b", true, 0)];
    assert_eq!(neighbour(&last, 1).as_deref(), Some("a"));
    // One drawing, none, or no open one: nothing to switch to.
    assert_eq!(neighbour(&[drawing("a", true, 0)], 1), None);
    assert_eq!(neighbour(&[], 1), None);
    assert_eq!(
        neighbour(&[drawing("a", false, 0), drawing("b", false, 0)], 1),
        None
    );
}
