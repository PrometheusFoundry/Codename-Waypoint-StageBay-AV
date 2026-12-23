use cablepath_app_dto::mvr::{MvrPreviewDto, MvrRowDto};
use cablepath_app_dto::{CueListDto, FixtureDto};
use cablepath_desktop_ui::lighting_mvr::{Decisions, MvrReview, accepted, undecided};
use leptos::prelude::*;

fn row(uuid: &str, name: &str, slot: u16, n: usize) -> MvrRowDto {
    MvrRowDto {
        uuid: uuid.into(),
        name: name.into(),
        gdtf_mode: "Mode".into(),
        universe: Some(1),
        slot: Some(slot),
        slot_names: (1..=n).map(|i| format!("A{i}")).collect(),
        ..Default::default()
    }
}

fn preview() -> MvrPreviewDto {
    MvrPreviewDto {
        source_name: "rig.mvr".into(),
        source_sha256: "ab".repeat(32),
        rows: vec![
            row("u1", "Par 1", 1, 3),
            row("u2", "Par 2", 3, 3),
            MvrRowDto {
                slot_names: vec![],
                ..row("u3", "Ghost", 50, 0)
            },
        ],
        other_items: 2,
        ..Default::default()
    }
}

fn existing() -> CueListDto {
    // Occupies slot 5 of universe 1: Par 2 (3..=5) clashes, Par 1 (1..=3) does not.
    CueListDto {
        fixtures: vec![FixtureDto {
            id: "x".into(),
            name: "Old".into(),
            protocol: "sacn".into(),
            universe: 1,
            address: 5,
            attrs: vec!["D".into()],
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn render(d: Decisions) -> String {
    let p = RwSignal::new(Some(preview()));
    let decisions = RwSignal::new(d);
    let list = RwSignal::new(existing());
    let error = RwSignal::new(None);
    let busy = RwSignal::new(false);
    view! { <MvrReview preview=p decisions=decisions list=list error=error busy=busy
    on_apply=Callback::new(|()| {}) on_discard=Callback::new(|()| {}) /> }
    .to_html()
}

#[test]
fn rows_show_their_verdict_and_why_a_row_is_refused() {
    let h = render(vec![None; 3]);
    assert!(h.contains("data-testid=\"mvr-review\""), "{h}");
    assert_eq!(h.matches("data-testid=\"mvr-row\"").count(), 3);
    assert!(h.contains("data-verdict=\"new\""), "{h}");
    assert_eq!(h.matches("data-verdict=\"refused\"").count(), 2, "{h}");
    assert!(h.contains("chevauche un autre projecteur"), "{h}");
    assert!(h.contains("canaux inconnus"), "{h}");
    assert!(h.contains("mvr-other"), "{h}");
    // Only the importable row can be accepted or skipped.
    assert_eq!(h.matches("data-testid=\"mvr-accept\"").count(), 1);
}

fn apply_tag(h: &str) -> &str {
    let at = h.find("data-testid=\"mvr-apply\"").unwrap();
    let start = h[..at].rfind("<button").unwrap();
    let end = h[at..].find('>').unwrap() + at;
    &h[start..end]
}

#[test]
fn apply_waits_for_a_decision_and_for_something_to_accept() {
    assert!(apply_tag(&render(vec![None; 3])).contains("disabled"));
    // Skipping the only importable row leaves nothing to apply.
    assert!(apply_tag(&render(vec![Some(false), None, None])).contains("disabled"));
    assert!(!apply_tag(&render(vec![Some(true), None, None])).contains("disabled"));
}

#[test]
fn decisions_become_the_accepted_flags() {
    let (p, l) = (preview(), existing());
    let d = vec![Some(true), Some(true), None];
    assert_eq!(undecided(&p, &l, &vec![None; 3]), 1);
    assert_eq!(undecided(&p, &l, &d), 0);
    // A refused row is never accepted, whatever was stored for it.
    assert_eq!(accepted(&l, &p, &d), [true, false, false]);
}
