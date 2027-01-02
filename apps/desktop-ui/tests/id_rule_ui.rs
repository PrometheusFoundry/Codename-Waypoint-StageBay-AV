//! Cable ID pattern card (ADR-0022): example and form (SSR).
use cablepath_desktop_ui::id_rule_ui::*;
use leptos::prelude::*;

#[test]
fn the_example_shows_what_an_id_will_look_like() {
    assert_eq!(example_id(""), "C-001");
    assert_eq!(example_id("{DEPT}-{TYPE}-{nnn}"), "AUD-XLR-001");
    assert_eq!(example_id(" {DEPT}-{nnn} "), "AUD-001");
    assert_eq!(PRESETS[0], "");
}

#[test]
fn the_form_shows_the_pattern_presets_example_and_the_core_refusal() {
    Owner::new().with(|| {
        let pattern = RwSignal::new("{DEPT}-{TYPE}-{nnn}".to_string());
        let saved = RwSignal::new(String::new());
        let error = RwSignal::new(Some("règle d'identifiant : refusée".to_string()));
        let html = view! {
            <IdPatternForm pattern=pattern saved=saved error=error busy=false
                on_save=Callback::new(|_: String| {}) />
        }
        .to_html();
        assert_eq!(
            html.matches("data-testid=\"id-rule-preset\"").count(),
            3,
            "{html}"
        );
        assert!(html.contains("AUD-XLR-001"), "{html}");
        assert!(
            html.contains("id-rule-error") && html.contains("refusée"),
            "{html}"
        );
        // Unchanged pattern: nothing to apply.
        pattern.set(String::new());
        let html = view! {
            <IdPatternForm pattern=pattern saved=saved error=RwSignal::new(None) busy=false
                on_save=Callback::new(|_: String| {}) />
        }
        .to_html();
        assert!(
            html.contains("C-001") && !html.contains("id-rule-error"),
            "{html}"
        );
    });
}

#[test]
fn editing_is_off_while_the_card_loads_or_saves() {
    Owner::new().with(|| {
        let html = view! {
            <IdPatternForm pattern=RwSignal::new(String::new()) saved=RwSignal::new(String::new())
                error=RwSignal::new(None) busy=true on_save=Callback::new(|_: String| {}) />
        }
        .to_html();
        // Input, three presets and Apply are all disabled.
        assert_eq!(html.matches("disabled").count(), 5, "{html}");
    });
}
