//! Equipment library page and staged GDTF review (ADR-0013). SSR, synthetic data.
use cablepath_app_dto::equipment::*;
use cablepath_desktop_ui::equipment_ui::{EquipmentView, undecided, weight_label};
use leptos::prelude::*;

fn row(pos: i64, op: &str, decision: &str) -> StagedEquipmentRowDto {
    StagedEquipmentRowDto {
        position: pos,
        op: op.into(),
        type_id: format!("eq-{pos}"),
        manufacturer: "Synthetic Test Co".into(),
        name: format!("Par {pos}"),
        decision: decision.into(),
        weight_g: Some(4200),
        modes: vec![("Mode 1".into(), 8)],
        ..Default::default()
    }
}

fn render(
    open: bool,
    lib: Vec<EquipmentTypeDto>,
    staged: Option<StagedEquipmentImportDto>,
    err: Option<&str>,
) -> String {
    view! {
        <EquipmentView open=Signal::stored(open) library=RwSignal::new(lib)
            staged=RwSignal::new(staged) error=RwSignal::new(err.map(str::to_string))
            busy=RwSignal::new(false) done=RwSignal::new(None)
            on_pick=Callback::new(|_| {}) on_decide=Callback::new(|_| {})
            on_apply=Callback::new(|_| {}) on_discard=Callback::new(|_| {}) />
    }
    .to_html()
}

fn batch(rows: Vec<StagedEquipmentRowDto>) -> StagedEquipmentImportDto {
    StagedEquipmentImportDto {
        batch_id: "imp-1".into(),
        source_name: "par.gdtf".into(),
        source_sha256: "ab".repeat(32),
        status: "staged".into(),
        rows,
        notes: vec![],
    }
}

#[test]
fn weight_is_shown_in_kg_and_a_missing_one_stays_unknown() {
    assert_eq!(weight_label(Some(4200)), "4,2 kg");
    assert_eq!(weight_label(None), "inconnu");
}

#[test]
fn closed_project_and_empty_library_say_so() {
    let h = render(false, vec![], None, None);
    assert!(h.contains("equip-closed"), "{h}");
    let h = render(true, vec![], None, None);
    assert!(
        h.contains("equip-empty") && !h.contains("equip-closed"),
        "{h}"
    );
}

#[test]
fn library_rows_show_revision_and_weight() {
    let t = EquipmentTypeDto {
        id: "eq-1".into(),
        manufacturer: "Synthetic Test Co".into(),
        name: "Par".into(),
        revision: 2,
        weight_g: Some(4200),
        modes: vec![("Mode 1".into(), 8)],
        ..Default::default()
    };
    let h = render(true, vec![t], None, None);
    assert!(
        h.contains("equip-row") && h.contains("r2") && h.contains("4,2 kg"),
        "{h}"
    );
    assert!(h.contains("Mode 1 (8 ch)"), "{h}");
}

#[test]
fn apply_is_disabled_until_every_row_is_decided() {
    let s = batch(vec![row(0, "add", "pending"), row(1, "unchanged", "skip")]);
    assert_eq!(undecided(&s), 1);
    let h = render(true, vec![], Some(s), None);
    assert!(
        h.contains("equip-review") && h.contains("equip-staged-row"),
        "{h}"
    );
    let apply = h.split("data-testid=\"equip-apply\"").next().unwrap();
    // The button's attributes sit before or after the test id: check the whole tag.
    let tag_start = apply.rfind("<button").unwrap();
    let tag_end = h[tag_start..].find('>').unwrap() + tag_start;
    assert!(
        h[tag_start..tag_end].contains("disabled"),
        "{}",
        &h[tag_start..tag_end]
    );
    // Unchanged rows have nothing to accept.
    assert_eq!(h.matches("equip-accept\"").count(), 1, "{h}");

    let s = batch(vec![row(0, "add", "accept")]);
    let h = render(true, vec![], Some(s), None);
    let at = h.find("data-testid=\"equip-apply\"").unwrap();
    let tag_start = h[..at].rfind("<button").unwrap();
    let tag_end = h[at..].find('>').unwrap() + at;
    assert!(
        !h[tag_start..tag_end].contains("disabled"),
        "{}",
        &h[tag_start..tag_end]
    );
}

#[test]
fn changed_rows_list_before_and_after() {
    let mut r = row(0, "changed", "pending");
    r.changed_fields = vec!["weight_g".into()];
    r.before_after = vec![("weight_g".into(), "4000".into(), "4200".into())];
    let h = render(true, vec![], Some(batch(vec![r])), Some("refus\u{e9}"));
    assert!(
        h.contains("weight_g") && h.contains("4000") && h.contains("4200"),
        "{h}"
    );
    assert!(h.contains("equip-error"), "{h}");
}
