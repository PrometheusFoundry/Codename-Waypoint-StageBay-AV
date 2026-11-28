//! Text PDF pull sheets (ADR-0006, experimental). Fixtures are written by
//! `scripts/fixtures/make_pullsheet_pdf.py` (reportlab). SYNTHETIC data only.

use cablepath_pullsheet::{ColumnMapping, PullSheetError, ReadOptions, is_pdf, read};

const PULL: &[u8] = include_bytes!("fixtures/synthetic-pull.pdf");
const SPLIT: &[u8] = include_bytes!("fixtures/synthetic-pull-split.pdf");
const SCAN: &[u8] = include_bytes!("fixtures/synthetic-pull-scan.pdf");
const LOCKED: &[u8] = include_bytes!("fixtures/synthetic-pull-locked.pdf");

fn messages(s: &cablepath_pullsheet::PullSheet) -> Vec<(usize, &str)> {
    s.issues
        .iter()
        .map(|i| (i.row, i.message.as_str()))
        .collect()
}

#[test]
fn a_two_page_sheet_reads_to_its_lines() {
    assert!(is_pdf(PULL));
    let s = read(PULL, &ReadOptions::default()).unwrap();
    assert_eq!(s.encoding, "PDF (texte)");
    assert_eq!((s.delimiter, s.sheet.as_deref()), (None, None));
    // The title line is skipped; the header is found as for CSV.
    assert_eq!(s.header_line, 2);
    assert_eq!(
        s.headers,
        [
            "Item #",
            "Désignation",
            "Qté",
            "Départ",
            "Arrivée",
            "Type de câble"
        ]
    );
    assert!(s.auto_mapped && s.missing.is_empty() && s.ambiguous.is_empty());
    let rows: Vec<_> = s
        .rows
        .iter()
        .map(|r| {
            (
                r.row,
                r.cable_id.as_str(),
                r.description.as_str(),
                r.quantity_raw.as_str(),
                r.from.as_str(),
                r.to.as_str(),
                r.cable_type.as_str(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            (
                3,
                "SPK-L-01",
                "Enceinte gauche",
                "1",
                "RACK-01",
                "SPK-L",
                "XLR3"
            ),
            (
                4,
                "PJ-01",
                "Projecteur salle 517",
                "2",
                "RACK-01",
                "PJ-01",
                "SDI"
            ),
            // Right-aligned "12" stays apart from "RACK-01"; no destination.
            (5, "MON-09", "Retour", "12", "RACK-01", "", "XLR3"),
            (
                8,
                "SPK-R-01",
                "Enceinte droite",
                "1",
                "RACK-01",
                "SPK-R",
                "XLR3"
            ),
            (9, "NET-04", "Réseau régie", "3", "RACK-02", "FOH", "Cat6"),
        ]
    );
    // Footers, the repeated header and the empty destination are named
    // with their page; nothing is filled in.
    assert_eq!(
        messages(&s),
        [
            (5, "page 1 : câble MON-09 : origine ou destination vide"),
            (6, "page 1 : ligne sans n° de câble : ignorée"),
            (7, "page 2 : en-tête répété, ignoré"),
            (10, "page 2 : ligne sans n° de câble : ignorée"),
        ]
    );
    // Same bytes, same revision.
    assert_eq!(
        read(PULL, &ReadOptions::default()).unwrap().revision,
        s.revision
    );
}

#[test]
fn a_page_cut_in_width_is_named_and_left_out() {
    let s = read(SPLIT, &ReadOptions::default()).unwrap();
    let ids: Vec<_> = s.rows.iter().map(|r| r.cable_id.as_str()).collect();
    // "Notes", "gauche"... are never read as cable ids.
    assert_eq!(ids, ["SPK-L-01", "PJ-01", "MON-09"]);
    assert_eq!(
        messages(&s),
        [
            (4, "page 1 : câble MON-09 : origine ou destination vide"),
            (
                5,
                "page 2 : aucune ligne avec n° de câble, origine et destination \
                 (tableau coupé en largeur ?) : page ignorée"
            ),
        ]
    );
}

#[test]
fn scans_passwords_and_broken_files_are_refused() {
    let refused = |b: &[u8]| match read(b, &ReadOptions::default()) {
        Err(PullSheetError::Pdf(m)) => m,
        other => panic!("expected a PDF refusal, got {other:?}"),
    };
    assert!(refused(SCAN).starts_with("PDF sans texte (scan ?)"));
    assert!(refused(LOCKED).starts_with("PDF protégé par mot de passe"));
    // Truncated or garbled files: a refusal, never a panic.
    for cut in [PULL.len() / 2, PULL.len() / 4, 64] {
        assert!(refused(&PULL[..cut]).starts_with("PDF illisible"), "{cut}");
    }
    let mut garbled = PULL.to_vec();
    for b in garbled.iter_mut().skip(200).step_by(7) {
        *b = b'#';
    }
    assert!(refused(&garbled).starts_with("PDF illisible"));
}

#[test]
fn header_line_and_hand_mapping_work_on_a_pdf() {
    // The title line as header: nothing maps, the columns are listed.
    let s = read(
        PULL,
        &ReadOptions {
            header_line: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(s.header_line, 1);
    assert!(!s.missing.is_empty() && s.rows.is_empty());
    // The head lists the lines as read, footers included, for the review.
    let lines: Vec<usize> = s.head.iter().map(|(l, _)| *l).collect();
    assert_eq!(&lines[..3], [1, 2, 3]);
    // Mapped by hand on line 2: Arrivée read as the origin, Départ as the
    // destination (the operator's choice, applied as given).
    let s = read(
        PULL,
        &ReadOptions {
            header_line: Some(2),
            mapping: Some(ColumnMapping {
                cable_id: 0,
                from: 4,
                to: 3,
                ..ColumnMapping::default()
            }),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(!s.auto_mapped);
    let r = &s.rows[0];
    assert_eq!(
        (r.cable_id.as_str(), r.from.as_str(), r.to.as_str()),
        ("SPK-L-01", "SPK-L", "RACK-01")
    );
    assert_eq!(s.rows.len(), 5);
}

#[test]
fn only_pdf_bytes_are_read_as_pdf() {
    assert!(!is_pdf(b"Cable,From,To\nA1,R1,P1\n"));
    assert!(!is_pdf(include_bytes!("fixtures/synthetic-pull.xlsx")));
    assert!(is_pdf(SCAN) && is_pdf(LOCKED) && is_pdf(SPLIT));
}
