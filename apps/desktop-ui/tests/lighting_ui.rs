use cablepath_app_dto::{CueListDto, FixtureDto};
use cablepath_desktop_ui::lighting_ui::LightingSection;
use cablepath_desktop_ui::project_ui::ProjectCtl;
use leptos::prelude::*;

fn fx(id: &str, name: &str, universe: i64, address: i64, n: usize) -> FixtureDto {
    FixtureDto {
        id: id.into(),
        name: name.into(),
        protocol: "sacn".into(),
        universe,
        address,
        attrs: (0..n).map(|i| format!("A{i}")).collect(),
        ..FixtureDto::default()
    }
}

fn page(fixtures: Vec<FixtureDto>) -> String {
    let ctl = ProjectCtl::inert(true, true);
    ctl.cue_list.set(CueListDto {
        fixtures,
        ..CueListDto::default()
    });
    view! { <LightingSection ctl=Some(ctl) /> }.to_html()
}

#[test]
fn an_empty_patch_says_so_and_draws_no_universe() {
    let html = page(vec![]);
    assert!(html.contains("data-testid=\"lt-empty\""), "{html}");
    assert!(!html.contains("data-testid=\"lt-universe\""));
}

#[test]
fn overlapping_fixtures_are_flagged_with_their_channels() {
    let html = page(vec![
        fx("a", "Wash", 1, 1, 3),
        fx("b", "Spot", 1, 3, 2),
        fx("c", "Bar", 2, 10, 4),
    ]);
    assert_eq!(html.matches("data-testid=\"lt-universe\"").count(), 2);
    assert_eq!(html.matches("data-testid=\"lt-clashes\"").count(), 1);
    assert!(html.contains("conflit aux canaux"), "{html}");
    assert_eq!(html.matches("data-testid=\"lt-fixture\"").count(), 3);
    // The first fixture is chosen by default and its span shown.
    assert!(html.contains("1 \u{2192} 3"), "{html}");
}
