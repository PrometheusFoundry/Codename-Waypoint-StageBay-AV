//! The shortcut reference (Shift+?): rows, grouping, search, scope and
//! availability. Pure, no browser.
use cablepath_desktop_ui::keymap::Keymap;
use cablepath_desktop_ui::palette::PaletteContext;
use cablepath_desktop_ui::shortcut_help::{HelpContext, ShortcutHelp, reference};
use leptos::prelude::*;

fn cx(on_plan: bool, project: bool) -> HelpContext {
    HelpContext {
        on_plan,
        palette: PaletteContext {
            project_open: project,
            drawing_open: project,
            ..PaletteContext::default()
        },
    }
}

#[test]
fn every_bound_action_is_listed_with_its_platform_keys() {
    let pc = reference(&Keymap::default(), &cx(true, true), "");
    let row = |rows: &[cablepath_desktop_ui::shortcut_help::RefRow], needle: &str| {
        rows.iter().find(|r| r.label.contains(needle)).cloned()
    };
    let palette = row(&pc, "Palette de commandes").expect("palette row");
    assert!(palette.keys.contains(&"Ctrl+K".to_string()) && palette.global);
    let mac = reference(&Keymap::default_for(true), &cx(true, true), "");
    let palette = row(&mac, "Palette de commandes").unwrap();
    assert!(palette.keys.contains(&"\u{2318}K".to_string()));
    // Commands that are not built have no row.
    assert!(row(&pc, "Mesurer").is_none() && row(&pc, "Dupliquer").is_none());
    // Fixed keys are listed and marked.
    assert!(pc.iter().any(|r| r.fixed && r.keys == ["\u{c9}chap"]));
    assert!(pc.iter().any(|r| r.fixed && r.label.contains("GO")));
}

#[test]
fn plan_keys_say_so_and_are_unavailable_elsewhere() {
    let km = Keymap::default();
    let on = reference(&km, &cx(true, true), "Zoom avant");
    assert_eq!(on.len(), 1);
    assert!(!on[0].global && on[0].unavailable.is_none());
    let off = reference(&km, &cx(false, true), "Zoom avant");
    assert!(off[0].unavailable.is_some());
    // A global command that needs a project says why.
    let none = reference(&km, &cx(false, false), "Exporter");
    assert!(none[0].global && none[0].unavailable.is_some());
}

#[test]
fn search_matches_label_key_and_group_and_ranks() {
    let km = Keymap::default();
    let by_key = reference(&km, &cx(true, true), "Ctrl+Maj+E");
    assert!(by_key[0].label.contains("Exporter"), "{:?}", by_key[0]);
    assert!(reference(&km, &cx(true, true), "zzzzqq").is_empty());
    let all = reference(&km, &cx(true, true), "");
    let nav = reference(&km, &cx(true, true), "Alt");
    assert!(nav.len() >= 8 && nav.len() < all.len());
}

#[test]
fn a_rebound_key_shows_up() {
    use cablepath_desktop_ui::keymap::{Action, Chord};
    let mut km = Keymap::default();
    km.bind(
        Action::Select,
        Chord::from_event("q", false, false, false).unwrap(),
    )
    .unwrap();
    let rows = reference(&km, &cx(true, true), "S\u{e9}lection");
    assert_eq!(rows[0].keys, ["Q"]);
}

#[test]
fn the_overlay_is_a_labelled_dialog_with_a_search_box() {
    let html = view! {
        <ShortcutHelp open=RwSignal::new(true) keymap=Signal::stored(Keymap::default())
            cx=Signal::stored(cx(true, true)) />
    }
    .to_html();
    assert!(html.contains("role=\"dialog\"") && html.contains("aria-modal=\"true\""));
    assert!(html.contains("data-testid=\"help-input\""));
    assert!(html.contains("data-testid=\"help-row\"") && html.contains("Ctrl+K"));
    assert!(html.contains("help-group"));
    let closed = view! {
        <ShortcutHelp open=RwSignal::new(false) keymap=Signal::stored(Keymap::default())
            cx=Signal::stored(cx(true, true)) />
    }
    .to_html();
    assert!(closed.contains("hidden"));
}
