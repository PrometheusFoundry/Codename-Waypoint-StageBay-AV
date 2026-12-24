//! Language switch: French default, English by key, saved text, and a scan of
//! the sources so no `tr("...")` text is missing its English entry.
use cablepath_desktop_ui::i18n::{self, Lang, tr};
use cablepath_desktop_ui::i18n_en::ENTRIES;
use std::collections::HashSet;

#[test]
fn english_is_the_default_and_english_is_looked_up_by_the_french_text() {
    // Tests of this file run in separate threads: the language is thread-local.
    // English is the default of the shipped (wasm) app; native test builds start in French.
    assert_eq!(Lang::default(), Lang::En);
    assert_eq!(Lang::ALL[0], Lang::En);
    assert_eq!(
        i18n::STARTUP,
        if cfg!(target_arch = "wasm32") {
            Lang::En
        } else {
            Lang::Fr
        }
    );
    i18n::set(Lang::Fr);
    assert_eq!(tr("Langue"), "Langue");
    i18n::set(Lang::En);
    assert_eq!(tr("Langue"), "Language");
    // Unknown text falls back to the French text itself, never to nothing.
    assert_eq!(tr("pas dans le catalogue"), "pas dans le catalogue");
    i18n::set(Lang::Fr);
    assert_eq!(tr("Langue"), "Langue");
}

#[test]
fn the_saved_text_round_trips_and_garbage_is_ignored() {
    for l in Lang::ALL {
        assert_eq!(Lang::from_text(&l.to_text()), Some(l));
    }
    assert_eq!(Lang::from_text(""), None);
    assert_eq!(Lang::from_text("lang=de"), None);
    assert_eq!(Lang::from_text("# x\nlang=en\n"), Some(Lang::En));
}

#[test]
fn the_revision_changes_only_when_the_language_does() {
    use leptos::prelude::*;
    i18n::set(Lang::Fr);
    let r0 = i18n::revision().get_untracked();
    i18n::set(Lang::Fr);
    assert_eq!(i18n::revision().get_untracked(), r0);
    i18n::set(Lang::En);
    assert_eq!(i18n::revision().get_untracked(), r0 + 1);
    i18n::set(Lang::Fr);
}

/// The text of a Rust string literal body (escapes resolved), for the few
/// escapes the sources use.
fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('n') => out.push('\n'),
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            Some('\'') => out.push('\''),
            Some('u') => {
                assert_eq!(it.next(), Some('{'));
                let hex: String = it.by_ref().take_while(|c| *c != '}').collect();
                out.push(char::from_u32(u32::from_str_radix(&hex, 16).unwrap()).unwrap());
            }
            other => panic!("unsupported escape {other:?} in {s}"),
        }
    }
    out
}

/// Every `tr("...")` literal in `src/`.
fn used_keys() -> Vec<(String, String)> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut keys = Vec::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let path = e.path();
        if path.extension().is_none_or(|x| x != "rs")
            || path.ends_with("i18n_en.rs")
            || path.ends_with("i18n.rs")
        {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        // `tr("..")` shows a text; `fr!("..")` marks one kept in a const.
        // rustfmt may move the literal to the next line.
        for (open, is_marker) in [("tr(", false), ("fr!(", true)] {
            let mut rest = text.as_str();
            while let Some(i) = rest.find(open) {
                // Not the tail of another name (`str(`, `attr(`).
                let before = rest[..i].chars().last();
                let after = &rest[i + open.len()..];
                let trimmed = after.trim_start();
                let body_start = i + open.len() + (after.len() - trimmed.len()) + 1;
                if !trimmed.starts_with('"')
                    || (!is_marker && before.is_some_and(|c| c.is_alphanumeric() || c == '_'))
                {
                    rest = &rest[i + open.len()..];
                    continue;
                }
                let mut end = body_start;
                let bytes = rest.as_bytes();
                while bytes[end] != b'"' {
                    end += if bytes[end] == b'\\' { 2 } else { 1 };
                }
                keys.push((
                    path.file_name().unwrap().to_string_lossy().into_owned(),
                    unescape(&rest[body_start..end]),
                ));
                rest = &rest[end + 1..];
            }
        }
    }
    keys
}

#[test]
fn every_tr_text_has_an_english_entry_and_the_catalog_has_no_orphans() {
    let catalog: HashSet<&str> = ENTRIES.iter().map(|(fr, _)| *fr).collect();
    assert_eq!(
        catalog.len(),
        ENTRIES.len(),
        "duplicate French key in i18n_en.rs"
    );
    let used = used_keys();
    assert!(!used.is_empty());
    let missing: Vec<String> = used
        .iter()
        .filter(|(_, k)| !catalog.contains(k.as_str()))
        .map(|(f, k)| format!("{f}: {k}"))
        .collect();
    assert!(
        missing.is_empty(),
        "no English entry for:\n{}",
        missing.join("\n")
    );
    let used_set: HashSet<&str> = used.iter().map(|(_, k)| k.as_str()).collect();
    let orphans: Vec<&str> = catalog
        .iter()
        .copied()
        .filter(|k| !used_set.contains(k))
        .collect();
    assert!(
        orphans.is_empty(),
        "catalog entries never used by tr(..): {orphans:?}"
    );
    for (fr, en) in ENTRIES {
        assert!(!en.trim().is_empty(), "empty English text for {fr}");
    }
}

#[test]
fn the_language_card_names_both_languages_and_follows_the_choice() {
    use cablepath_desktop_ui::language_ui::LanguageCard;
    use leptos::prelude::*;
    let fr = view! { <LanguageCard /> }.to_html();
    assert!(fr.contains("data-testid=\"lang-fr\"") && fr.contains("data-testid=\"lang-en\""));
    assert!(fr.contains("Fran\u{e7}ais") && fr.contains("English"));
    i18n::set(Lang::En);
    let en = view! { <LanguageCard /> }.to_html();
    assert!(en.contains("Interface language."), "{en}");
    i18n::set(Lang::Fr);
}

#[test]
fn the_typography_card_offers_three_sizes_and_follows_the_choice() {
    use cablepath_desktop_ui::typography::{self, TextSize, TypographyCard};
    use leptos::prelude::*;
    let html = view! { <TypographyCard /> }.to_html();
    for code in ["text-compact", "text-standard", "text-large"] {
        assert!(html.contains(&format!("data-testid=\"{code}\"")), "{html}");
    }
    assert!(
        html.contains("13 px") && html.contains("14 px") && html.contains("12 px"),
        "{html}"
    );
    assert_eq!(typography::current(), TextSize::Standard);
    typography::set(TextSize::Large);
    assert_eq!(typography::signal().get_untracked().code(), "large");
    typography::set(TextSize::Standard);
}

/// One number, one decimal sign per language.
#[test]
fn decimals_follow_the_language() {
    use cablepath_desktop_ui::i18n::{Lang, decimal, set};
    set(Lang::Fr);
    assert_eq!(decimal("142.5 kg".into()), "142,5 kg");
    set(Lang::En);
    assert_eq!(decimal("142,5 kg".into()), "142.5 kg");
    set(Lang::Fr);
}
