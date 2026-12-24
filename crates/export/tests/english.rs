//! Exports in English: French stays the default, English is explicit, and
//! every text the crate asks for has an English entry. SYNTHETIC data only.

use cablepath_app_core::{SyntheticProject, snapshot};
use cablepath_app_dto::i18n_msg::ExportLang;
use cablepath_app_dto::units::measure::LengthFormat;
use cablepath_export::texts::ENTRIES;
use cablepath_export::{ExportMeta, to_csv, to_pdf, to_xlsx};

fn meta(lang: ExportLang) -> ExportMeta {
    ExportMeta {
        lang,
        project_name: "Synthetic project".into(),
        generated_at: "2026-11-20T09:30:00Z".into(),
        synthetic: true,
        approved: false,
        length_format: LengthFormat::FEET_INCHES_16,
        validation: Vec::new(),
    }
}

fn first_line(bytes: &[u8]) -> String {
    let text = String::from_utf8(bytes.to_vec()).unwrap();
    text.trim_start_matches('\u{feff}')
        .lines()
        .next()
        .unwrap()
        .to_string()
}

#[test]
fn english_is_the_default_language_and_french_stays_selectable() {
    assert_eq!(ExportLang::default(), ExportLang::En);
    let snap = snapshot(&SyntheticProject::new()).unwrap();
    let csv = to_csv(&snap, &meta(ExportLang::Fr)).unwrap();
    assert!(first_line(&csv).starts_with("Câble,De,À,Type de câble"));
}

#[test]
fn english_csv_has_english_headers_and_status() {
    let snap = snapshot(&SyntheticProject::new()).unwrap();
    let csv = to_csv(&snap, &meta(ExportLang::En)).unwrap();
    let head = first_line(&csv);
    assert!(
        head.starts_with("Cable,From,To,Cable type,Connector,Measured route (ft-in)"),
        "{head}"
    );
    assert!(head.contains("Catalog revision,Status"), "{head}");
    let text = String::from_utf8(csv).unwrap();
    assert!(text.contains("RESOLVED") || text.contains("UNRESOLVED"));
    assert!(!text.contains("RÉSOLU"));
}

#[test]
fn english_pdf_and_xlsx_are_written() {
    let snap = snapshot(&SyntheticProject::new()).unwrap();
    let pdf = to_pdf(&snap, &meta(ExportLang::En)).unwrap();
    let text = String::from_utf8_lossy(&pdf);
    assert!(text.contains("Cable list"));
    assert!(text.contains("SYNTHETIC"));
    assert!(text.contains("DRAFT"));
    assert!(!text.contains("Liste de c"));
    assert!(
        to_xlsx(&snap, &meta(ExportLang::En))
            .unwrap()
            .starts_with(b"PK")
    );
}

#[test]
fn language_codes_round_trip() {
    for l in [ExportLang::Fr, ExportLang::En] {
        assert_eq!(ExportLang::from_code(l.code()), Some(l));
    }
    assert_eq!(ExportLang::from_code("de"), None);
}

#[test]
fn every_text_the_crate_asks_for_has_an_english_entry() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut asked = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.file_name().is_some_and(|n| n == "texts.rs") {
            continue;
        }
        let src = std::fs::read_to_string(&path).unwrap();
        let mut rest = src.as_str();
        while let Some(i) = rest.find("t(") {
            let before = rest[..i].chars().last();
            rest = &rest[i + 2..];
            if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            // t(<lang expr>, "literal")
            if let Some(comma) = rest.find(',') {
                let after = rest[comma + 1..].trim_start();
                if let Some(lit) = after.strip_prefix('"')
                    && let Some(end) = lit.find('"')
                    && rest[..comma]
                        .chars()
                        .all(|c| c.is_alphanumeric() || c == '.' || c == '_')
                {
                    asked.push(lit[..end].to_string());
                }
            }
        }
    }
    assert!(asked.len() > 80, "scan found only {}", asked.len());
    let have: std::collections::HashSet<&str> = ENTRIES.iter().map(|(k, _)| *k).collect();
    let missing: Vec<&String> = asked
        .iter()
        .filter(|k| !have.contains(k.as_str()))
        .collect();
    assert!(missing.is_empty(), "no English entry for {missing:?}");
    let used: std::collections::HashSet<&str> = asked.iter().map(String::as_str).collect();
    let orphans: Vec<&str> = ENTRIES
        .iter()
        .map(|(k, _)| *k)
        .filter(|k| !used.contains(k))
        .collect();
    assert!(
        orphans.is_empty(),
        "catalog entries never used: {orphans:?}"
    );
    let mut seen = std::collections::HashSet::new();
    for (k, _) in ENTRIES {
        assert!(seen.insert(*k), "duplicate {k}");
    }
}
