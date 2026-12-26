//! `read_raw`: any table (equipment list included) as cleaned cells, header found by the
//! caller's own test. SYNTHETIC data only.
use cablepath_pullsheet::{normalize, read_raw};

fn is_equipment(cells: &[String]) -> bool {
    let h: Vec<String> = cells.iter().map(|c| normalize(c)).collect();
    h.iter().any(|c| c == "qte") && h.iter().any(|c| c == "description")
}

const PDF: &[u8] = include_bytes!("../../intake/tests/fixtures/synthetic-equipment.pdf");
const LINES: &[u8] = include_bytes!("../../intake/tests/fixtures/synthetic-equipment-lines.pdf");

#[test]
fn csv_header_is_found_below_a_heading() {
    let t = read_raw(
        "Gala fictif, salle 0\n\nQté;Description;Notes\n2;Écran;\n".as_bytes(),
        None,
        None,
        &is_equipment,
    )
    .unwrap();
    assert_eq!(t.header_line, Some(3));
    assert_eq!(
        t.records.last().unwrap(),
        &(4, vec!["2".into(), "Écran".into(), String::new()])
    );
    assert!(t.revision.starts_with("PS-"));
}

#[test]
fn a_named_header_line_must_exist() {
    assert!(read_raw(b"a;b\n1;2\n", None, Some(9), &is_equipment).is_err());
    let t = read_raw(b"a;b\n1;2\n", None, Some(1), &is_equipment).unwrap();
    assert_eq!(t.header_line, Some(1));
}

#[test]
fn no_header_gives_the_lines_and_no_header_line() {
    let t = read_raw(b"a;b\n1;2\n", None, None, &is_equipment).unwrap();
    assert_eq!(t.header_line, None);
    assert_eq!(t.records.len(), 2);
}

#[test]
fn pdf_table_below_a_long_heading_with_centred_quantities() {
    let t = read_raw(PDF, None, None, &is_equipment).unwrap();
    let at = t.header_line.unwrap();
    assert!(at > 10, "deeper than the cable sheet's search");
    let row = |name: &str| {
        t.records
            .iter()
            .find(|(_, r)| r[1].starts_with(name))
            .unwrap()
            .1
            .clone()
    };
    assert_eq!(row("Projecteur vidéo")[0], "2");
    assert_eq!(row("SDI 12g")[0], "12");
    assert_eq!(row("Lampe d'éclairage")[0], "8");
    // The header printed again on page 2 is not a line of the list.
    let headers = t.records.iter().filter(|(_, r)| is_equipment(r)).count();
    assert_eq!(headers, 1);
    let last = t.records.last().unwrap().0;
    assert_eq!(t.page(last), Some(2));
}

#[test]
fn pdf_without_a_table_gives_whole_lines() {
    let t = read_raw(LINES, None, None, &is_equipment).unwrap();
    assert_eq!(t.header_line, None);
    assert!(
        t.records
            .iter()
            .any(|(_, r)| r == &["2 x Projecteur vidéo HD / Barco HDX W20".to_string()]),
        "{:?}",
        t.records
    );
}
