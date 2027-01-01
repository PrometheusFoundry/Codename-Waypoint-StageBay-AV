//! Command ledger table (SSR, synthetic data): sent is never shown as confirmed.
use cablepath_app_dto::showcontrol::CommandRecordDto;
use cablepath_desktop_ui::servers_ui::*;
use leptos::prelude::*;

fn row(id: u32, state: &str, can: bool, reason: Option<&str>) -> CommandRecordDto {
    CommandRecordDto {
        id,
        cue_id: if id == 1 { 7 } else { 0 },
        adapter: "r".into(),
        state: state.into(),
        confirmed: state == "acknowledged",
        can_acknowledge: can,
        reason: reason.map(String::from),
        at_ms: 0,
    }
}

fn render(rows: Vec<CommandRecordDto>) -> String {
    let rows = RwSignal::new(rows);
    view! { <CommandLedgerView rows=rows.into() on_reload=Callback::new(|_| {}) /> }.to_html()
}

#[test]
fn sent_is_not_confirmed_and_only_an_answer_is() {
    let h = render(vec![
        row(3, "acknowledged", true, None),
        row(2, "sent", false, None),
        row(1, "failed", true, Some("serveur coup\u{e9}")),
    ]);
    assert_eq!(h.matches("ledger-row").count(), 3, "{h}");
    assert!(
        h.contains("Confirm\u{e9}") && h.contains("non confirm\u{e9}"),
        "{h}"
    );
    assert!(
        h.contains("serveur coup\u{e9}") && h.contains("\u{c9}chec"),
        "{h}"
    );
    assert!(h.contains(">7<"), "the cue id shows when there is one: {h}");
}

#[test]
fn waiting_for_an_answer_is_told_apart_from_never_confirmable_and_empty_says_so() {
    assert_ne!(
        command_state_label("sent", true),
        command_state_label("sent", false)
    );
    assert_eq!(command_state_label("odd", false), "odd");
    let h = render(vec![]);
    assert!(
        h.contains("ledger-empty") && !h.contains("ledger-row"),
        "{h}"
    );
}
