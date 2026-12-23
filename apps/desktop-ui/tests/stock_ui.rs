//! Stock catalogue page and staged import review. SSR, synthetic data.
use cablepath_app_dto::stock::*;
use cablepath_desktop_ui::stock_ui::{StockView, matches};
use leptos::prelude::*;

fn item(id: &str, name: &str, owned: i64) -> StockItemDto {
    StockItemDto {
        id: format!("inv-{id}"),
        product_id: id.into(),
        name: name.into(),
        manufacturer: Some("Synthetic Test Co".into()),
        part_no: Some(format!("PN-{id}")),
        owned,
        ..Default::default()
    }
}

fn render(open: bool, items: Vec<StockItemDto>, staged: Option<StagedStockImportDto>) -> String {
    view! {
        <StockView open=Signal::stored(open) items=RwSignal::new(items) staged=RwSignal::new(staged)
            error=RwSignal::new(None) busy=RwSignal::new(false) done=RwSignal::new(None)
            on_pick=Callback::new(|_| {}) on_decide=Callback::new(|_| {})
            on_apply=Callback::new(|_| {}) on_discard=Callback::new(|_| {}) />
    }
    .to_html()
}

fn batch(pending: usize) -> StagedStockImportDto {
    StagedStockImportDto {
        batch_id: "stk-1".into(),
        source_name: "list.csv".into(),
        status: "staged".into(),
        added: 1,
        changed: 0,
        unchanged: 5,
        pending,
        rows: vec![StagedStockRowDto {
            position: 0,
            op: "add".into(),
            product_id: "9".into(),
            name: "New thing".into(),
            owned: 2,
            decision: if pending > 0 { "pending" } else { "accept" }.into(),
            changed_fields: vec![],
        }],
        rows_shown: 1,
        notes: vec![],
        ..Default::default()
    }
}

#[test]
fn search_matches_name_maker_part_and_id() {
    let i = item("42", "Synthetic Par", 1);
    assert!(
        matches(&i, "par") && matches(&i, "TEST CO") && matches(&i, "pn-42") && matches(&i, "42")
    );
    assert!(matches(&i, "  ") && !matches(&i, "zzz"));
}

#[test]
fn closed_and_empty_say_so_and_rows_flag_negatives() {
    assert!(render(false, vec![], None).contains("stock-closed"));
    assert!(render(true, vec![], None).contains("stock-empty"));
    let h = render(true, vec![item("1", "Par", -3)], None);
    assert!(
        h.contains("stock-row") && h.contains("-3") && h.contains("inconnu"),
        "{h}"
    );
}

#[test]
fn apply_waits_for_every_decision_and_counts_are_shown() {
    let h = render(true, vec![], Some(batch(1)));
    assert!(
        h.contains("stock-counts") && h.contains("stock-staged-row"),
        "{h}"
    );
    let at = h.find("data-testid=\"stock-apply\"").unwrap();
    let start = h[..at].rfind("<button").unwrap();
    let end = h[at..].find('>').unwrap() + at;
    assert!(h[start..end].contains("disabled"), "{}", &h[start..end]);
    let h = render(true, vec![], Some(batch(0)));
    let at = h.find("data-testid=\"stock-apply\"").unwrap();
    let start = h[..at].rfind("<button").unwrap();
    let end = h[at..].find('>').unwrap() + at;
    assert!(!h[start..end].contains("disabled"), "{}", &h[start..end]);
}
