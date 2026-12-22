//! Drawing tabs and the "Plan" column (ADR-0011), on SYNTHETIC values.

use cablepath_app_dto::{CalculationResultDto, DrawingDto, UnrestoredRouteDto};
use cablepath_desktop_ui::components::{
    DrawingRef, ProjectCtl, RouteEntry, TakeoffTable, WorkspaceNotices, untraced_state,
};
use cablepath_desktop_ui::drawing_tabs::{DrawingTabs, is_parked};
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

fn unrestored(id: &str, on: Option<&str>) -> UnrestoredRouteDto {
    UnrestoredRouteDto {
        route_id: id.into(),
        picks: vec!["a".into(), "b".into()],
        cable_type: None,
        reason: format!("raison {id}"),
        drawing_source_id: on.map(Into::into),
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
fn cables_of_a_closed_drawing_are_counted_and_failures_stay_listed() {
    let list = vec![drawing("salle", true, 1), drawing("scene", false, 1)];
    assert!(is_parked(&unrestored("C-001", Some("scene")), &list));
    assert!(!is_parked(&unrestored("C-002", Some("salle")), &list));
    assert!(!is_parked(&unrestored("C-003", None), &list));
    assert!(!is_parked(&unrestored("C-004", Some("inconnu")), &list));
    let ctl = ProjectCtl::inert(true, true);
    ctl.drawings.set(list);
    ctl.unrestored.set(vec![
        unrestored("C-001", Some("scene")),
        unrestored("C-002", Some("salle")),
    ]);
    let html = view! { <WorkspaceNotices ctl=ctl /> }.to_html();
    assert!(html.contains("data-testid=\"parked-cables\"") && html.contains("1 c\u{e2}ble(s)"));
    assert!(html.contains("raison C-002") && !html.contains("raison C-001"));
}

#[test]
fn the_cable_list_names_the_drawing_only_when_there_are_several() {
    let table = |v: Vec<RouteEntry>| {
        view! { <TakeoffTable entries=v units=Signal::stored(UnitMode::FeetInches) on_select=Callback::new(|_: String| {}) /> }
            .to_html()
    };
    assert!(!table(vec![entry("C-001", true, None)]).contains("data-col=\"drawing\""));
    let parked = entry("C-002", false, Some(("scene.dwg", false)));
    assert_eq!(untraced_state(&parked), Some("sur un autre plan"));
    let html = table(vec![
        entry("C-001", true, Some(("salle.dwg", true))),
        parked,
    ]);
    assert_eq!(html.matches("data-col=\"drawing\"").count(), 2);
    assert!(html.contains("salle.dwg") && html.contains("scene.dwg"));
    // The closed drawing's cable shows its state in place of both lengths.
    let row = &html[html.find("data-route-row=\"C-002\"").unwrap()..];
    for col in ["measured", "total"] {
        let cell = &row[row.find(&format!("data-col=\"{col}\"")).unwrap()..];
        let cell = &cell[..cell.find("</td>").unwrap()];
        assert!(cell.contains("sur un autre plan"), "{cell}");
    }
}
