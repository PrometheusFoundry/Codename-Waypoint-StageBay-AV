//! The five-lengths fold of the route details (SSR, synthetic fixtures).
use cablepath_app_dto::CalculationResultDto;
use cablepath_desktop_ui::details::{FiveLengths, five_lengths};
use cablepath_desktop_ui::format::UnitMode;
use leptos::prelude::*;

fn resolved() -> CalculationResultDto {
    serde_json::from_str(include_str!("../fixtures/resolved.json")).unwrap()
}
fn unresolved() -> CalculationResultDto {
    serde_json::from_str(include_str!("../fixtures/unresolved.json")).unwrap()
}

#[test]
fn a_resolved_cable_reads_its_lengths_from_the_result_and_they_add_up() {
    let r = resolved();
    let f = five_lengths(&r);
    assert_eq!(f[0], r.measured_path_um);
    assert_eq!(f[3], r.required_length_um);
    let sum = f[0].unwrap() + f[1].unwrap() + f[2].unwrap();
    assert_eq!(Some(sum), f[3], "measured + allowance + slack = required");
}

#[test]
fn an_unresolved_cable_has_no_lengths_and_nothing_is_filled_in() {
    assert_eq!(five_lengths(&unresolved()), [None; 5]);
    let mut r = resolved();
    r.required_length_um = None;
    assert_eq!(five_lengths(&r), [None; 5]);
}

#[test]
fn the_fold_is_closed_by_default_with_five_rows() {
    Owner::new().with(|| {
        let html = view! { <FiveLengths result=resolved() units=UnitMode::Metres /> }.to_html();
        assert!(html.contains("data-testid=\"rd-five\""), "{html}");
        assert!(!html.contains("<details class=\"ins\" open"), "{html}");
        for i in 0..5 {
            assert!(html.contains(&format!("rd-five-{i}\"")), "{i}");
        }
        let html = view! { <FiveLengths result=unresolved() units=UnitMode::Metres /> }.to_html();
        assert_eq!(html.matches("class=\"unresolved\"").count(), 5, "{html}");
    });
}
