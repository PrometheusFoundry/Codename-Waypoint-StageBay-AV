//! Cable needs CSV exports (ADR-0015). SYNTHETIC data only.

use cablepath_app_dto::CableDepartmentDto;
use cablepath_app_dto::i18n_msg::ExportLang;
use cablepath_app_dto::needs::*;
use cablepath_app_dto::units::measure::LengthFormat;
use cablepath_export::{ExportError, ExportMeta, cable_needs_cables_csv, cable_needs_csv};

const FT: i64 = 304_800;

fn meta(lang: ExportLang) -> ExportMeta {
    ExportMeta {
        lang,
        project_name: "Projet synthétique".into(),
        generated_at: "2026-12-26T09:30:00Z".into(),
        synthetic: true,
        approved: false,
        length_format: LengthFormat::FEET_INCHES_16,
        validation: Vec::new(),
    }
}

fn departments() -> Vec<CableDepartmentDto> {
    [("audio", "Audio", "Audio"), ("video", "Vidéo", "Video")]
        .map(|(key, fr, en)| CableDepartmentDto {
            key: key.into(),
            name_fr: fr.into(),
            name_en: en.into(),
            color: "#ffffff".into(),
            visible: true,
        })
        .to_vec()
}

fn cable(id: &str) -> NeedsCableDto {
    NeedsCableDto {
        id: id.into(),
        from: Some("RACK-01".into()),
        to: Some("PJ-01".into()),
        cable_type: Some("Cat6".into()),
        category: "network".into(),
        department: Some("video".into()),
        department_from: "devices".into(),
        length_from: "none".into(),
        length_um: None,
        pieces_um: Vec::new(),
        catalog_revision: None,
        route_id: None,
        path_of: None,
        sheet_id: None,
        sheet_length: None,
        links: Vec::new(),
        rack: None,
        led: None,
    }
}

/// Two network cables for video: one traced, one from the sheet.
fn needs() -> CableNeedsDto {
    let totals = NeedsTotalsDto {
        cables: 2,
        measured: 1,
        sheet: 1,
        measured_um: Some(120 * FT),
        provisional_um: Some(60 * FT),
        ..Default::default()
    };
    let stock = |ft: i64, measured, provisional| NeedsStockDto {
        catalog_revision: "INV-x/Cat6".into(),
        length_um: ft * FT,
        measured,
        provisional,
    };
    CableNeedsDto {
        rules_version: "NEEDS-2026-12-26".into(),
        engine_version: "0.2.0".into(),
        totals: totals.clone(),
        departments: vec![NeedsDepartmentDto {
            key: Some("video".into()),
            totals: totals.clone(),
            categories: vec![NeedsCategoryDto {
                key: "network".into(),
                name_fr: "Réseau (Cat)".into(),
                name_en: "Network (Cat)".into(),
                totals: totals.clone(),
                types: vec![NeedsTypeDto {
                    cable_type: Some("Cat6".into()),
                    totals,
                    stock: vec![stock(50, 1, 0), stock(100, 1, 1)],
                }],
            }],
        }],
        cables: vec![
            NeedsCableDto {
                length_from: "measured".into(),
                length_um: Some(120 * FT),
                pieces_um: vec![100 * FT, 50 * FT],
                catalog_revision: Some("INV-x/Cat6".into()),
                route_id: Some("C-001".into()),
                links: vec!["P1".into(), "P2".into()],
                ..cable("C-001")
            },
            NeedsCableDto {
                length_from: "sheet".into(),
                length_um: Some(60 * FT),
                pieces_um: vec![100 * FT],
                sheet_id: Some("N-1".into()),
                sheet_length: Some("=60'".into()),
                ..cable("N-1")
            },
        ],
        findings: vec![NeedsFindingDto {
            code: "TYPE_CONFLICT".into(),
            cable_id: Some("N-1".into()),
            message: "N-1 : Réseau (Cat) sur le câble, SDI / BNC sur le schéma".into(),
        }],
    }
}

/// The records as cells (quotes resolved).
fn rows(bytes: Vec<u8>) -> Vec<Vec<String>> {
    let s = String::from_utf8(bytes).unwrap();
    let s = s.strip_prefix('\u{feff}').expect("BOM");
    s.split_terminator("\r\n")
        .map(|line| {
            let (mut out, mut quoted) = (vec![String::new()], false);
            let mut it = line.chars().peekable();
            while let Some(c) = it.next() {
                match c {
                    '"' if quoted && it.peek() == Some(&'"') => {
                        it.next();
                        out.last_mut().unwrap().push('"');
                    }
                    '"' => quoted = !quoted,
                    ',' if !quoted => out.push(String::new()),
                    c => out.last_mut().unwrap().push(c),
                }
            }
            out
        })
        .collect()
}

/// The cell of `row` under the column `name`.
fn at<'a>(rows: &'a [Vec<String>], row: usize, name: &str) -> &'a str {
    let col = rows[0].iter().position(|h| h == name);
    &rows[row][col.unwrap_or_else(|| panic!("{name} in {:?}", rows[0]))]
}

/// The blocks of the summary: blank records separate them.
fn blocks(bytes: Vec<u8>) -> Vec<Vec<Vec<String>>> {
    rows(bytes)
        .split(|r| r.iter().all(String::is_empty))
        .map(<[_]>::to_vec)
        .collect()
}

#[test]
fn the_summary_keeps_types_totals_and_checks_in_blocks_of_their_own() {
    let b = blocks(cable_needs_csv(&needs(), &departments(), &meta(ExportLang::En)).unwrap());
    let [types, totals, checks] = &b[..] else {
        panic!("{b:?}")
    };
    // Summing a column of the first block counts each cable once.
    assert_eq!(types.len(), 2);
    assert_eq!(at(types, 1, "Department"), "Video");
    assert_eq!(at(types, 1, "Category"), "Network (Cat)");
    assert_eq!(at(types, 1, "Cable type"), "Cat6");
    assert_eq!(at(types, 1, "Cables"), "2");
    assert_eq!(
        at(types, 1, "Measured pieces"),
        "1 × 50' 0\" | 1 × 100' 0\""
    );
    assert_eq!(at(types, 1, "Provisional pieces"), "1 × 100' 0\"");
    assert_eq!(at(types, 1, "Rules"), "NEEDS-2026-12-26");
    // The totals have no piece column: pieces of two types do not add up.
    assert!(!totals[0].iter().any(|h| h.contains("pieces")));
    let level: Vec<&str> = (1..totals.len()).map(|i| at(totals, i, "Total")).collect();
    assert_eq!(level, ["Category", "Department", "Project"]);
    for (t, i) in [(types, 1), (totals, 1), (totals, 2), (totals, 3)] {
        assert_eq!(at(t, i, "Measured length (ft-in)"), "120' 0\"");
        assert_eq!(at(t, i, "Provisional length (ft-in)"), "60' 0\"");
        assert_eq!(at(t, i, "Measured length (µm)"), (120 * FT).to_string());
    }
    assert_eq!(checks[0], ["To check", "Code"]);
    assert_eq!(
        checks[1],
        [
            "N-1: Network (Cat) on the cable, SDI / BNC on the diagram",
            "TYPE_CONFLICT"
        ]
    );
}

#[test]
fn a_cable_without_a_piece_is_said_whatever_the_reason() {
    let mut n = needs();
    let t = &mut n.departments[0].categories[0].types[0].totals;
    (t.without_stock, t.in_rack, t.no_length) = (1, 2, 4);
    let b = blocks(cable_needs_csv(&n, &departments(), &meta(ExportLang::En)).unwrap());
    assert_eq!(at(&b[0], 1, "Without a stock piece"), "7");
}

#[test]
fn no_finding_no_check_block() {
    let mut n = needs();
    n.findings.clear();
    let b = blocks(cable_needs_csv(&n, &departments(), &meta(ExportLang::En)).unwrap());
    assert_eq!(b.len(), 2);
}

#[test]
fn the_cable_list_has_the_evidence_of_each_cable() {
    let r = rows(cable_needs_cables_csv(&needs(), &departments(), &meta(ExportLang::En)).unwrap());
    assert_eq!(r.len(), 3);
    assert_eq!(at(&r, 1, "Cable"), "C-001");
    assert_eq!(at(&r, 1, "Category"), "Network (Cat)");
    assert_eq!(at(&r, 1, "Department"), "Video");
    assert_eq!(at(&r, 1, "Department from"), "Diagram devices");
    assert_eq!(at(&r, 1, "Length from"), "Measured");
    assert_eq!(at(&r, 1, "Required length (ft-in)"), "120' 0\"");
    assert_eq!(at(&r, 1, "Chosen stock"), "100' 0\" + 50' 0\"");
    assert_eq!(at(&r, 1, "Diagram links"), "P1 | P2");
    assert_eq!(at(&r, 1, "Findings"), "");
    assert_eq!(at(&r, 2, "Length from"), "Pull sheet (provisional)");
    // Imported text never becomes a formula.
    assert_eq!(at(&r, 2, "Length on the sheet"), "'=60'");
    assert!(at(&r, 2, "Findings").starts_with("N-1: Network (Cat)"));
}

#[test]
fn no_department_and_no_type_are_written_not_left_out() {
    let mut n = needs();
    n.departments[0].key = None;
    n.departments[0].categories[0].types[0].cable_type = None;
    n.departments[0].totals.measured_um = None;
    let b = blocks(cable_needs_csv(&n, &departments(), &meta(ExportLang::Fr)).unwrap());
    assert_eq!(at(&b[0], 1, "Département"), "Sans département");
    assert_eq!(at(&b[0], 1, "Type de câble"), "Type non choisi");
    // Past the exact limit: said, never a wrong number.
    assert_eq!(at(&b[1], 2, "Longueur mesurée (ft-in)"), "non calculée");
    assert_eq!(at(&b[1], 2, "Longueur mesurée (µm)"), "");
    // A department the project no longer lists keeps its key.
    n.departments[0].key = Some("rigging".into());
    let r = rows(cable_needs_csv(&n, &departments(), &meta(ExportLang::Fr)).unwrap());
    assert_eq!(at(&r, 1, "Département"), "rigging");
}

#[test]
fn a_bad_clock_is_refused() {
    let bad = ExportMeta {
        generated_at: "hier".into(),
        ..meta(ExportLang::Fr)
    };
    for f in [cable_needs_csv, cable_needs_cables_csv] {
        assert!(matches!(
            f(&needs(), &departments(), &bad),
            Err(ExportError::InvalidGeneratedAt(_))
        ));
    }
}
