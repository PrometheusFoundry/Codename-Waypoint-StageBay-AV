//! XLSX and PDF rendering of a show-file report. Synthetic data only.

use cablepath_export::{report_pdf, report_xlsx};
use cablepath_showfile::report::{Report, Table};
use std::io::Read;

fn sample(rows: usize) -> Report {
    let mut t = Table::new("Enregistrements", &["Département", "ID", "Détails"]);
    for i in 0..rows {
        t.push(vec![
            "Vidéo".into(),
            format!("rec-{i}"),
            if i == 0 {
                "=1+1".into()
            } else {
                format!("cols={i}")
            },
        ]);
    }
    let mut c = Table::new(
        "Journal [des] changements: très long nom de feuille",
        &["#", "Note"],
    );
    c.push(vec!["1".into(), String::new()]);
    Report {
        title: "Rapport maître".into(),
        scope: "Gala · Maître".into(),
        generated_at: "2026-12-21T10:00:00Z".into(),
        tables: vec![t, c],
    }
}

fn zip_text(bytes: &[u8], name: &str) -> String {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut s = String::new();
    z.by_name(name).unwrap().read_to_string(&mut s).unwrap();
    s
}

#[test]
fn xlsx_has_an_info_sheet_and_one_sheet_per_table_with_legal_names() {
    let b = report_xlsx(&sample(3)).unwrap();
    let wb = zip_text(&b, "xl/workbook.xml");
    assert_eq!(wb.matches("<sheet ").count(), 3);
    assert!(wb.contains("name=\"Info\""));
    assert!(wb.contains("name=\"Enregistrements\""));
    // [ ] : are replaced and the name is cut under 31 characters
    assert!(wb.contains("name=\"Journal -des- changements-"));
    let strings = zip_text(&b, "xl/sharedStrings.xml");
    assert!(strings.contains("=1+1"), "stored as text");
    let sheet2 = zip_text(&b, "xl/worksheets/sheet2.xml");
    assert!(!sheet2.contains("<f>"), "no formula is ever written");
}

#[test]
fn xlsx_is_deterministic_and_rejects_a_bad_date() {
    assert_eq!(
        report_xlsx(&sample(3)).unwrap(),
        report_xlsx(&sample(3)).unwrap()
    );
    let mut r = sample(1);
    r.generated_at = "hier".into();
    assert!(report_xlsx(&r).is_err());
    assert!(report_pdf(&r).is_err());
}

#[test]
fn pdf_is_well_formed_and_paginates_with_repeated_headers() {
    let one = report_pdf(&sample(2)).unwrap();
    assert!(one.starts_with(b"%PDF-1.4"));
    assert!(one.ends_with(b"%%EOF"));
    let many = report_pdf(&sample(120)).unwrap();
    let text = String::from_utf8_lossy(&many);
    let pages = text.matches("/Type /Page ").count();
    assert!(pages >= 3, "120 rows span several pages, got {pages}");
    // title on every page, header row repeated
    assert_eq!(text.matches("/F2 14 Tf").count(), pages);
    assert_eq!(report_pdf(&sample(120)).unwrap(), many, "deterministic");
}
