//! Whole-catalogue reading. Synthetic rows only (invented names and numbers).
use cablepath_inventory::{CatalogOp, diff_catalog, parse, parse_catalog};

const HEAD: &str = "\"Product Id\",\"Sort\",\"Product Name\",\"Manufacturer\",\"Part #\",\"Insurance\",\"Owned\",\"Bin\",\"Serialized\",\"Package Id\",\"Product ID\",\"Weight (Kg)\",\"Weight (lbs)\",\"Is Package\",\"Has Image\"";
const Z: &str = "\u{200b}";

fn file(rows: &[&str]) -> Vec<u8> {
    let mut s = String::from('\u{feff}');
    s.push_str(HEAD);
    for r in rows {
        s.push_str("\r\n");
        s.push_str(r);
    }
    s.into_bytes()
}

fn row(id: &str, name: &str, maker: &str, owned: &str, kg: &str, pkg: &str) -> String {
    format!(
        "\"{id}\",\"12\",\"{name}\",\"{maker}\",\"PN-{id}\",\"{Z}\",\"{owned}\",\"{Z}\",\"X\",\"{pkg}\",\"a1b2c{id}\",\"{kg}\",\"0\",\"No\",\"No\""
    )
}

#[test]
fn every_row_is_kept_with_unknowns_left_unknown() {
    let rows = [
        row("1001", "Synthetic Par", "Synthetic Test Co", "4", "0", "0"),
        row("1002", "Synthetic Head", Z, "-2", "13.9763", "55"),
        row("1003", "XLR3 25'", Z, "10", "0", "0"),
    ];
    let bytes = file(&rows.iter().map(String::as_str).collect::<Vec<_>>());
    let c = parse_catalog(&bytes).unwrap();
    assert_eq!(c.items.len(), 3);
    let par = &c.items[0];
    assert_eq!(par.weight_g, None, "0 kg is unknown, never 0 g");
    assert_eq!(par.manufacturer.as_deref(), Some("Synthetic Test Co"));
    assert_eq!(par.package_id, None, "package 0 means none");
    assert!(par.serialized);
    let head = &c.items[1];
    assert_eq!(head.weight_g, Some(13_976));
    assert_eq!(head.manufacturer, None, "a zero-width blank stays blank");
    assert_eq!(head.owned, -2);
    assert_eq!(head.flags, vec!["negative_owned"]);
    assert_eq!(head.package_id.as_deref(), Some("55"));
    assert_eq!(head.vendor_ref.as_deref(), Some("a1b2c1002"));
    // The cable view of the same bytes carries the same revision.
    assert_eq!(parse(&bytes).unwrap().revision, c.revision);
}

#[test]
fn duplicate_ids_keep_the_first_row_and_are_reported() {
    let a = row("1", "First", Z, "1", "0", "0");
    let b = row("1", "Second", Z, "2", "0", "0");
    let c = parse_catalog(&file(&[&a, &b])).unwrap();
    assert_eq!(c.items.len(), 1);
    assert_eq!(c.items[0].name, "First");
    assert_eq!(c.duplicate_ids, vec!["1"]);
}

#[test]
fn missing_required_column_and_bad_owned_are_refused() {
    assert!(parse_catalog(b"\"Product Id\",\"Owned\"\r\n\"1\",\"2\"").is_err());
    let r = row("1", "X", Z, "many", "0", "0");
    let e = parse_catalog(&file(&[&r])).unwrap_err().to_string();
    assert!(e.contains("Owned"), "{e}");
}

#[test]
fn diff_reports_add_changed_unchanged_and_absent_without_deleting() {
    let r1 = row("1", "A", Z, "1", "0", "0");
    let r2 = row("2", "B", Z, "1", "0", "0");
    let old = parse_catalog(&file(&[&r1, &r2])).unwrap().items;
    let r2b = row("2", "B", Z, "5", "0", "0");
    let r3 = row("3", "C", Z, "1", "0", "0");
    let new = parse_catalog(&file(&[&r2b, &r3])).unwrap().items;
    let (changes, absent) = diff_catalog(&old, &new);
    assert_eq!(changes[0].op, CatalogOp::Changed);
    assert_eq!(changes[0].fields, vec!["owned"]);
    assert_eq!(changes[1].op, CatalogOp::Add);
    assert_eq!(absent, vec!["1"]);
    let (same, none) = diff_catalog(&old, &old);
    assert!(same.iter().all(|c| c.op == CatalogOp::Unchanged) && none.is_empty());
}
