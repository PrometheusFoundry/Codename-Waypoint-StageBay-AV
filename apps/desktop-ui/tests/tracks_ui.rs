//! Cable tracks: ruler geometry, and that a track never invents a length.
#![recursion_limit = "512"]
use cablepath_app_dto::CalculationResultDto;
use cablepath_desktop_ui::components::RouteEntry;
use cablepath_desktop_ui::format::UnitMode;
use cablepath_desktop_ui::tracks_ui::*;
use cablepath_desktop_ui::workspace_state::TakeoffFilter;
use leptos::prelude::*;

const FOOT: i64 = 304_800;

fn entry(id: &str, json: &str, traced: bool) -> RouteEntry {
    let mut r: CalculationResultDto = serde_json::from_str(json).unwrap();
    r.route_id = id.into();
    RouteEntry {
        route_id: id.into(),
        label: format!("SYNTHETIC {id}"),
        from: None,
        to: None,
        cable_type: None,
        connector: None,
        notes: String::new(),
        traced,
        sheet_length: None,
        drawing: None,
        result: r,
    }
}

fn html(entries: Vec<RouteEntry>, selected: &str) -> String {
    let selected: RwSignal<Option<String>> = RwSignal::new(Some(selected.to_string()));
    view! {
        <TracksTab entries=entries units=RwSignal::new(UnitMode::Metres).into() selected=selected.into()
            on_select=Callback::new(|_| ()) filter=RwSignal::new(TakeoffFilter::All).into()
            query=RwSignal::new(String::new()).into() />
    }
    .to_html()
}

#[test]
fn ruler_marks_are_round_and_never_crowded() {
    for feet in [1, 7, 10, 11, 25, 99, 154, 1_000, 98_765] {
        let ticks = ruler_ticks((feet * FOOT) as f64, true);
        assert!(ticks.len() <= 11, "{feet} ft gives {} marks", ticks.len());
        assert_eq!(ticks[0], (0, "0 ft".to_string()));
        assert!(ticks.last().unwrap().0 <= feet * FOOT);
    }
    let ticks = ruler_ticks((154 * FOOT) as f64, true);
    assert_eq!(ticks[1], (20 * FOOT, "20 ft".to_string()));
    assert_eq!(
        ruler_ticks(25_000_000.0, false)[1],
        (5_000_000, "5 m".into())
    );
}

#[test]
fn the_ruler_covers_the_longest_cable_and_is_never_zero() {
    assert!(ruler_span(&[]) > 0.0);
    let e = [entry(
        "C-1",
        include_str!("../fixtures/resolved.json"),
        true,
    )];
    let required = e[0].result.required_length_um.unwrap();
    assert!(ruler_span(&e) > required as f64);
}

#[test]
fn a_resolved_track_shows_the_core_length_and_the_playhead() {
    let h = html(
        vec![entry(
            "C-1",
            include_str!("../fixtures/resolved.json"),
            true,
        )],
        "C-1",
    );
    assert_eq!(h.matches("data-testid=\"track\"").count(), 1, "{h}");
    assert!(h.contains("data-testid=\"track-length\""), "{h}");
    assert!(h.contains("data-testid=\"track-playhead\""), "{h}");
}

#[test]
fn an_unresolved_track_says_so_and_has_no_length() {
    let h = html(
        vec![entry(
            "C-2",
            include_str!("../fixtures/unresolved.json"),
            true,
        )],
        "C-2",
    );
    assert!(h.contains("data-testid=\"track-unresolved\""), "{h}");
    assert!(!h.contains("data-testid=\"track-length\""), "{h}");
    assert!(!h.contains("data-testid=\"track-playhead\""), "{h}");
}

#[test]
fn an_untraced_cable_has_no_clip() {
    let h = html(
        vec![entry(
            "C-3",
            include_str!("../fixtures/resolved.json"),
            false,
        )],
        "",
    );
    assert!(!h.contains("class=\"clip"), "{h}");
    assert!(!h.contains("data-testid=\"track-length\""), "{h}");
}
