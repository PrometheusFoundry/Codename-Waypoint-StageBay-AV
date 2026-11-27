//! Excel and OpenDocument pull sheets (ADR-0005). The same synthetic
//! workbook saved as .xlsx, .xls and .ods by LibreOffice
//! (`scripts/fixtures/make_pullsheet_workbooks.py`) reads to the same lines.
//! SYNTHETIC data only.

use cablepath_pullsheet::{PullSheetError, is_workbook, parse, parse_workbook};

const XLSX: &[u8] = include_bytes!("fixtures/synthetic-pull.xlsx");
const XLS: &[u8] = include_bytes!("fixtures/synthetic-pull.xls");
const ODS: &[u8] = include_bytes!("fixtures/synthetic-pull.ods");

#[test]
fn every_format_reads_the_same_lines_as_text() {
    for (bytes, format) in [
        (XLSX, "Excel (.xlsx)"),
        (XLS, "Excel 97-2003 (.xls)"),
        (ODS, "OpenDocument (.ods)"),
    ] {
        assert!(is_workbook(bytes));
        let s = parse_workbook(bytes, None, None).unwrap();
        assert_eq!(s.encoding, format);
        assert_eq!(s.delimiter, None);
        // The first visible worksheet; every worksheet is listed.
        assert_eq!(s.sheet.as_deref(), Some("Tirage"), "{format}");
        assert_eq!(s.sheets, ["Tirage", "Notes", "Résumé"], "{format}");
        assert!(s.auto_mapped);
        let lines: Vec<_> = s
            .rows
            .iter()
            .map(|r| {
                (
                    r.row,
                    r.cable_id.as_str(),
                    r.description.as_str(),
                    r.quantity_raw.as_str(),
                    r.to.as_str(),
                )
            })
            .collect();
        assert_eq!(
            lines,
            [
                (2, "SPK-L-01", "Enceinte gauche", "1", "SPK-L"),
                // A formula: the value the file saved (=1+1), never evaluated.
                (3, "PJ-01", "Projecteur", "2", "PJ-01"),
                (4, "MON-09", "Retour", "1.5", ""),
                // A blank row is skipped; row numbers stay the worksheet's.
                (6, "1001", "Câble numéroté", "1", "SPK-R"),
                (7, "ERR-1", "Erreur", "#DIV/0!", "SPK-R"),
            ],
            "{format}"
        );
        let issues: Vec<_> = s
            .issues
            .iter()
            .map(|i| (i.row, i.message.as_str()))
            .collect();
        // The date cell, the empty destination and the error cell, by row.
        assert_eq!(issues.len(), 3, "{format}: {issues:?}");
        assert_eq!(issues[0].0, 2);
        assert!(issues[0].1.starts_with("cellule G2 : date"), "{issues:?}");
        assert_eq!(issues[1], (4, "câble MON-09 : origine ou destination vide"));
        assert_eq!(issues[2], (7, "cellule C7 : cellule en erreur #DIV/0!"));
    }
    // An Excel date is kept as its serial number, not converted.
    let s = parse_workbook(XLSX, None, None).unwrap();
    assert!(s.issues[0].message.contains("46361"), "{:?}", s.issues[0]);
}

#[test]
fn another_worksheet_can_be_chosen_and_is_another_revision() {
    let first = parse_workbook(XLSX, None, None).unwrap();
    let again = parse_workbook(XLSX, Some("Tirage"), None).unwrap();
    assert_eq!(first, again);
    let other = parse_workbook(XLSX, Some("Résumé"), None).unwrap();
    assert_eq!(other.rows.len(), 1);
    assert_eq!(other.rows[0].cable_id, "SUM-1");
    assert_ne!(other.revision, first.revision);
    // A worksheet without the required columns says which are missing.
    assert!(matches!(
        parse_workbook(XLSX, Some("Notes"), None),
        Err(PullSheetError::MissingColumns(_))
    ));
    let e = parse_workbook(XLSX, Some("Absente"), None)
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("« Absente » introuvable") && e.contains("Résumé"),
        "{e}"
    );
}

#[test]
fn text_and_broken_files_are_not_workbooks() {
    let csv = "Câble;De;À\nA;B;C\n".as_bytes();
    assert!(!is_workbook(csv));
    assert_eq!(parse(csv, None).unwrap().delimiter, Some(';'));
    let e = parse_workbook(csv, None, None).unwrap_err().to_string();
    assert!(e.starts_with("classeur : lecture impossible"), "{e}");
    // A truncated workbook is refused, not half read.
    assert!(parse_workbook(&XLSX[..XLSX.len() / 2], None, None).is_err());
}
