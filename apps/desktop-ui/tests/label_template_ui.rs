//! Cable label template editor (ADR-0022): helpers and form (SSR).
use cablepath_desktop_ui::label_template_ui::*;
use leptos::prelude::*;

#[test]
fn unknown_fields_are_found_once_and_known_ones_pass() {
    assert!(unknown_fields("{cable}  {from} > {to}").is_empty());
    assert_eq!(unknown_fields("{cabel} {cabel} {length} {x"), vec!["cabel"]);
    assert_eq!(unknown_fields("{a}{b}"), vec!["a", "b"]);
    for f in FIELDS {
        assert!(unknown_fields(&format!("{{{f}}}")).is_empty(), "{f}");
    }
}

#[test]
fn the_preview_shows_field_names_never_a_length() {
    assert_eq!(
        preview_line("{from} > {to}"),
        "\u{2039}from\u{203a} > \u{2039}to\u{203a}"
    );
    assert_eq!(preview_line("plain"), "plain");
    assert_eq!(DEFAULT_LINES[0], "{cable}");
}

fn form(lines: Vec<String>, saved: Vec<String>, busy: bool) -> String {
    view! {
        <LabelTemplateForm lines=RwSignal::new(lines) saved=RwSignal::new(saved)
            error=RwSignal::new(None) busy=busy on_save=Callback::new(|_: Vec<String>| {}) />
    }
    .to_html()
}

#[test]
fn the_form_has_three_lines_ten_fields_and_flags_a_typo() {
    Owner::new().with(|| {
        let d: Vec<String> = DEFAULT_LINES.iter().map(|s| s.to_string()).collect();
        let html = form(d.clone(), d.clone(), false);
        for i in 1..=3 {
            assert!(
                html.contains(&format!("data-testid=\"label-line-{i}\"")),
                "{i}"
            );
        }
        assert_eq!(html.matches("data-testid=\"label-field\"").count(), 10);
        assert!(!html.contains("label-unknown"), "{html}");
        // Unchanged: nothing to apply.
        assert!(html.contains("data-testid=\"label-save\"") && html.contains("disabled"));
        let mut typo = d.clone();
        typo[1] = "{frm} > {to}".into();
        let html = form(typo, d.clone(), false);
        assert!(
            html.contains("label-unknown") && html.contains("frm"),
            "{html}"
        );
        // Busy: lines, ten fields, save and reset are all off.
        let html = form(d.clone(), d, true);
        assert_eq!(html.matches("disabled").count(), 3 + 10 + 2, "{html}");
    });
}
