//! Pull list tests. SYNTHETIC fixture only (invented ids from 900000).

use cablepath_inventory::*;

const FIXTURE: &[u8] = include_bytes!("fixtures/synthetic-inventory.csv");
const FT: i64 = UM_PER_FOOT;

fn inv() -> Inventory {
    parse(FIXTURE).unwrap()
}

fn need(rev: &str, ft: i64, count: u32) -> NeededLine {
    NeededLine {
        catalog_revision: rev.to_string(),
        length_um: ft * FT,
        count,
    }
}

#[test]
fn maps_each_stock_line_to_its_products_and_owned() {
    let i = inv();
    let r = format!("{}/XLR3", i.revision);
    let p = pull_list(Some(&i), &[need(&r, 50, 3)]);
    assert_eq!(p.inventory_revision.as_deref(), Some(i.revision.as_str()));
    assert_eq!(p.lines.len(), 1);
    let l = &p.lines[0];
    assert_eq!((l.family, l.connector), ("XLR3", "XLR3"));
    assert_eq!(l.length_um, 50 * FT);
    assert_eq!((l.needed, l.owned, l.shortfall), (3, 15, 0));
    assert!(!l.is_short());
    assert_eq!(l.products.len(), 1);
    assert_eq!(l.products[0].product_id, "900020");
    assert!(p.outside.is_empty());
}

#[test]
fn shortfall_is_needed_minus_owned() {
    let i = inv();
    let r = format!("{}/XLR3", i.revision);
    // 8 owned of XLR3 100'; 11 needed -> 3 short.
    let p = pull_list(Some(&i), &[need(&r, 100, 11)]);
    assert_eq!((p.lines[0].owned, p.lines[0].shortfall), (8, 3));
    assert!(p.lines[0].is_short());
    assert_eq!(p.short_count(), 1);
    // exactly what is owned is not short
    let p = pull_list(Some(&i), &[need(&r, 100, 8)]);
    assert_eq!(p.short_count(), 0);
}

#[test]
fn same_length_products_are_all_listed_with_summed_owned() {
    let i = inv();
    let r = format!("{}/UG (Edison)", i.revision);
    let p = pull_list(Some(&i), &[need(&r, 25, 12)]);
    let l = &p.lines[0];
    let ids: Vec<&str> = l.products.iter().map(|p| p.product_id.as_str()).collect();
    assert_eq!(ids, ["900035", "900036"]);
    assert_eq!((l.owned, l.shortfall), (15, 0));
}

#[test]
fn equal_lines_are_added_and_order_is_family_table_then_length() {
    let i = inv();
    let x = format!("{}/XLR3", i.revision);
    let s = format!("{}/SDI", i.revision);
    let p = pull_list(
        Some(&i),
        &[
            need(&x, 50, 2),
            need(&x, 10, 1),
            need(&s, 25, 1),
            need(&x, 50, 4),
        ],
    );
    let got: Vec<(&str, i64, u32)> = p
        .lines
        .iter()
        .map(|l| (l.family, l.length_um / FT, l.needed))
        .collect();
    assert_eq!(got, [("SDI", 25, 1), ("XLR3", 10, 1), ("XLR3", 50, 6)]);
}

#[test]
fn lines_outside_the_applied_inventory_keep_their_reason() {
    let i = inv();
    let p = pull_list(
        Some(&i),
        &[
            need("LIB-CT-001-r2", 30, 1),
            need("INV-000000000000/XLR3", 50, 1),
            need(&format!("{}/XLR3", i.revision), 33, 1),
            need(&format!("{}/Nope", i.revision), 50, 1),
            need("CAT-2026-01", 25, 2),
        ],
    );
    assert!(p.lines.is_empty());
    let reasons: Vec<&str> = p.outside.iter().map(|o| o.reason.code()).collect();
    assert_eq!(
        reasons,
        [
            "library",
            "other_inventory",
            "not_in_inventory",
            "not_in_inventory",
            "other_catalog"
        ]
    );
    assert_eq!(p.outside[4].count, 2);
}

#[test]
fn without_inventory_every_inventory_line_is_outside() {
    let p = pull_list(
        None,
        &[need("INV-abc/XLR3", 50, 1), need("LIB-CT-001-r1", 10, 1)],
    );
    assert_eq!(p.inventory_revision, None);
    assert!(p.lines.is_empty());
    assert_eq!(p.outside[0].reason, OutsideReason::NoInventory);
    assert_eq!(p.outside[1].reason, OutsideReason::Library);
}

#[test]
fn zero_counts_are_skipped_and_negative_owned_is_short() {
    let i = inv();
    let r = format!("{}/XLR3", i.revision);
    assert!(pull_list(Some(&i), &[need(&r, 50, 0)]).lines.is_empty());
    let neg =
        parse("\"Product Id\",\"Product Name\",\"Owned\"\n\"1\",\"XLR3 25'\",\"-2\"\n".as_bytes())
            .unwrap();
    let r = format!("{}/XLR3", neg.revision);
    let p = pull_list(Some(&neg), &[need(&r, 25, 1)]);
    assert_eq!((p.lines[0].owned, p.lines[0].shortfall), (-2, 1));
}

#[test]
fn same_input_same_output() {
    let i = inv();
    let r = format!("{}/XLR3", i.revision);
    let n = [need(&r, 50, 2), need("CAT-2026-01", 25, 1)];
    assert_eq!(pull_list(Some(&i), &n), pull_list(Some(&i), &n));
}
