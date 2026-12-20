//! Pull list edge cases. SYNTHETIC data only. Expected values are derived by
//! hand from `src/pull.rs`: shortfall = max(needed - max(owned, 0), 0),
//! lines in family-table order then shortest first, outside lines in input
//! order, 1 ft = 304 800 um.

use cablepath_inventory::*;

const FT: i64 = UM_PER_FOOT;

fn csv(rows: &[(&str, &str, &str)]) -> Vec<u8> {
    let mut s = String::from("\"Product Id\",\"Product Name\",\"Owned\"\n");
    for (id, name, owned) in rows {
        s.push_str(&format!("\"{id}\",\"{name}\",\"{owned}\"\n"));
    }
    s.into_bytes()
}

/// XLR3: 25' = 4 + 2 = 6 owned (two products), 50' = 0, 100' = -3.
/// SDI: 10' = 5.
fn inv() -> Inventory {
    parse(&csv(&[
        ("1", "XLR3 25'", "4"),
        ("2", "XLR3 25' @ box", "2"),
        ("3", "XLR3 50'", "0"),
        ("4", "XLR3 100'", "-3"),
        ("5", "SDI 10'", "5"),
        ("6", "XLR3 sans longueur", "9"),
    ]))
    .unwrap()
}

fn need(rev: &str, ft: i64, count: u32) -> NeededLine {
    NeededLine {
        catalog_revision: rev.to_string(),
        length_um: ft * FT,
        count,
    }
}

fn xlr(i: &Inventory) -> String {
    format!("{}/XLR3", i.revision)
}

// --- Shortfall math ---

#[test]
fn shortfall_boundaries_around_owned() {
    let i = inv();
    let r = xlr(&i);
    // owned(25') = 6: 5 -> 0, 6 -> 0, 7 -> 1, 10 -> 4.
    for (count, want) in [(5_u32, 0_i64), (6, 0), (7, 1), (10, 4)] {
        let p = pull_list(Some(&i), &[need(&r, 25, count)]);
        let l = &p.lines[0];
        assert_eq!(
            (l.needed, l.owned, l.shortfall),
            (count, 6, want),
            "{count}"
        );
        assert_eq!(l.is_short(), want > 0);
    }
}

#[test]
fn zero_owned_means_the_whole_need_is_short() {
    let i = inv();
    let p = pull_list(Some(&i), &[need(&xlr(&i), 50, 3)]);
    let l = &p.lines[0];
    assert_eq!((l.owned, l.shortfall), (0, 3));
}

#[test]
fn negative_owned_counts_as_none_not_as_extra_need() {
    let i = inv();
    // owned(100') = -3. Need 2 -> shortfall 2 (not 2 - (-3) = 5).
    let p = pull_list(Some(&i), &[need(&xlr(&i), 100, 2)]);
    let l = &p.lines[0];
    assert_eq!((l.needed, l.owned, l.shortfall), (2, -3, 2));
}

#[test]
fn negative_sum_of_products_keeps_the_signed_owned_for_display() {
    // 5 + (-8) = -3 shown as is; shortfall treats it as 0 on hand.
    let i = parse(&csv(&[("1", "SDI 25'", "5"), ("2", "SDI 25' @ box", "-8")])).unwrap();
    let p = pull_list(Some(&i), &[need(&format!("{}/SDI", i.revision), 25, 4)]);
    let l = &p.lines[0];
    assert_eq!((l.owned, l.needed, l.shortfall), (-3, 4, 4));
    assert_eq!(l.products.len(), 2);
    assert_eq!(l.products[1].owned, -8);
}

#[test]
fn equal_lines_add_up_before_the_shortfall_is_taken() {
    let i = inv();
    let r = xlr(&i);
    // 3 + 4 = 7 pieces of 25', owned 6 -> shortfall 1 (not 0 + 0).
    let p = pull_list(Some(&i), &[need(&r, 25, 3), need(&r, 25, 4)]);
    assert_eq!(p.lines.len(), 1);
    let l = &p.lines[0];
    assert_eq!((l.needed, l.shortfall), (7, 1));
    assert_eq!(p.short_count(), 1);
}

#[test]
fn a_sum_past_u32_max_saturates_and_the_shortfall_stays_exact() {
    let i = inv();
    let r = xlr(&i);
    let p = pull_list(Some(&i), &[need(&r, 25, u32::MAX), need(&r, 25, 5)]);
    let l = &p.lines[0];
    assert_eq!(l.needed, u32::MAX);
    // 4_294_967_295 - 6 = 4_294_967_289
    assert_eq!(l.shortfall, 4_294_967_289);
}

#[test]
fn zero_count_lines_make_no_line_and_no_outside_entry() {
    let i = inv();
    let p = pull_list(
        Some(&i),
        &[
            need(&xlr(&i), 25, 0),
            need("LIB-abc", 25, 0),
            need("INV-zzz/XLR3", 25, 0),
        ],
    );
    assert!(p.lines.is_empty());
    assert!(p.outside.is_empty());
    assert_eq!(p.short_count(), 0);
}

#[test]
fn short_count_counts_only_short_lines() {
    let i = inv();
    let r = xlr(&i);
    let p = pull_list(
        Some(&i),
        &[
            need(&r, 25, 6),                             // exactly covered
            need(&r, 50, 1),                             // owned 0 -> short
            need(&format!("{}/SDI", i.revision), 10, 5), // exactly covered
            need(&r, 100, 1),                            // owned -3 -> short
        ],
    );
    assert_eq!(p.lines.len(), 4);
    assert_eq!(p.short_count(), 2);
}

// --- Ordering and determinism ---

#[test]
fn lines_are_family_table_order_then_shortest_first_whatever_the_input_order() {
    let i = inv();
    let r = xlr(&i);
    let s = format!("{}/SDI", i.revision);
    let p = pull_list(
        Some(&i),
        &[
            need(&r, 100, 1),
            need(&r, 25, 1),
            need(&s, 10, 1),
            need(&r, 50, 1),
        ],
    );
    let got: Vec<(&str, i64)> = p.lines.iter().map(|l| (l.family, l.length_um)).collect();
    // SDI (table 1) before XLR3 (table 7); XLR3 lengths 25, 50, 100.
    assert_eq!(
        got,
        vec![
            ("SDI", 10 * FT),
            ("XLR3", 25 * FT),
            ("XLR3", 50 * FT),
            ("XLR3", 100 * FT)
        ]
    );
}

#[test]
fn input_permutations_give_the_same_lines_and_same_outside_set() {
    let i = inv();
    let r = xlr(&i);
    let a = [need(&r, 25, 2), need(&r, 50, 1), need("LIB-x", 5, 1)];
    let b = [need("LIB-x", 5, 1), need(&r, 50, 1), need(&r, 25, 2)];
    let (pa, pb) = (pull_list(Some(&i), &a), pull_list(Some(&i), &b));
    assert_eq!(pa.lines, pb.lines);
    assert_eq!(pa.inventory_revision, pb.inventory_revision);
    assert_eq!(pa.outside, pb.outside); // a single outside line either way
    for _ in 0..5 {
        assert_eq!(pull_list(Some(&i), &a), pa);
    }
}

#[test]
fn outside_lines_keep_input_order_and_are_never_merged() {
    let i = inv();
    let p = pull_list(
        Some(&i),
        &[
            need("LIB-b", 10, 1),
            need("CAT-1", 20, 2),
            need("LIB-b", 10, 1),
        ],
    );
    let got: Vec<(&str, i64, u32, OutsideReason)> = p
        .outside
        .iter()
        .map(|o| (o.catalog_revision.as_str(), o.length_um, o.count, o.reason))
        .collect();
    assert_eq!(
        got,
        vec![
            ("LIB-b", 10 * FT, 1, OutsideReason::Library),
            ("CAT-1", 20 * FT, 2, OutsideReason::OtherCatalog),
            ("LIB-b", 10 * FT, 1, OutsideReason::Library),
        ]
    );
}

// --- Outside reasons ---

#[test]
fn every_outside_reason_with_an_applied_inventory() {
    let i = inv();
    let r = xlr(&i);
    let cases: Vec<(NeededLine, OutsideReason)> = vec![
        (need("LIB-abc", 25, 1), OutsideReason::Library),
        (need("LIB-abc/XLR3", 25, 1), OutsideReason::Library),
        (need("CAT-2026", 25, 1), OutsideReason::OtherCatalog),
        (need("", 25, 1), OutsideReason::OtherCatalog),
        // An INV- id with no `/<family>` is not a family catalog.
        (need(&i.revision, 25, 1), OutsideReason::OtherCatalog),
        // The prefix check is case-sensitive.
        (need("inv-abc/XLR3", 25, 1), OutsideReason::OtherCatalog),
        (
            need("INV-000000000000/XLR3", 25, 1),
            OutsideReason::OtherInventory,
        ),
        // Right inventory, but nothing matches in it:
        (
            need(&format!("{}/Nope", i.revision), 25, 1),
            OutsideReason::NotInInventory,
        ),
        (
            need(&format!("{}/xlr3", i.revision), 25, 1),
            OutsideReason::NotInInventory,
        ),
        (
            need(&format!("{}/", i.revision), 25, 1),
            OutsideReason::NotInInventory,
        ),
        (
            need(&format!("{r}/extra"), 25, 1),
            OutsideReason::NotInInventory,
        ),
        (need(&r, 26, 1), OutsideReason::NotInInventory),
        (
            NeededLine {
                catalog_revision: r.clone(),
                length_um: 25 * FT + 1,
                count: 1,
            },
            OutsideReason::NotInInventory,
        ),
        (
            NeededLine {
                catalog_revision: r.clone(),
                length_um: 0,
                count: 1,
            },
            OutsideReason::NotInInventory,
        ),
        (
            NeededLine {
                catalog_revision: r.clone(),
                length_um: -25 * FT,
                count: 1,
            },
            OutsideReason::NotInInventory,
        ),
    ];
    for (line, want) in cases {
        let p = pull_list(Some(&i), std::slice::from_ref(&line));
        assert!(p.lines.is_empty(), "{line:?}");
        assert_eq!(p.outside.len(), 1, "{line:?}");
        assert_eq!(p.outside[0].reason, want, "{line:?}");
        assert_eq!(p.outside[0].catalog_revision, line.catalog_revision);
        assert_eq!(p.outside[0].length_um, line.length_um);
        assert_eq!(p.outside[0].count, 1);
    }
}

#[test]
fn a_family_with_only_length_less_products_is_not_in_the_inventory() {
    // `XLR3 sans longueur` (owned 9) never became a stock length.
    let i = parse(&csv(&[("1", "XLR3 sans longueur", "9")])).unwrap();
    let p = pull_list(Some(&i), &[need(&format!("{}/XLR3", i.revision), 25, 1)]);
    assert!(p.lines.is_empty());
    assert_eq!(p.outside[0].reason, OutsideReason::NotInInventory);
}

#[test]
fn without_inventory_lib_and_other_catalogs_keep_their_own_reason() {
    let p = pull_list(
        None,
        &[
            need("LIB-abc", 25, 1),
            need("CAT-1", 25, 1),
            need("INV-abc/XLR3", 25, 1),
        ],
    );
    assert_eq!(p.inventory_revision, None);
    assert!(p.lines.is_empty());
    let reasons: Vec<OutsideReason> = p.outside.iter().map(|o| o.reason).collect();
    assert_eq!(
        reasons,
        vec![
            OutsideReason::Library,
            OutsideReason::OtherCatalog,
            OutsideReason::NoInventory
        ]
    );
}

#[test]
fn reason_codes_are_stable_strings() {
    assert_eq!(OutsideReason::NoInventory.code(), "no_inventory");
    assert_eq!(OutsideReason::Library.code(), "library");
    assert_eq!(OutsideReason::OtherInventory.code(), "other_inventory");
    assert_eq!(OutsideReason::NotInInventory.code(), "not_in_inventory");
    assert_eq!(OutsideReason::OtherCatalog.code(), "other_catalog");
    assert_eq!(PULL_RULES_VERSION, "PULL-2026-12-01");
}

#[test]
fn an_older_inventory_revision_is_flagged_not_matched_by_length() {
    // Same lengths, different file bytes -> different revision.
    let old = parse(&csv(&[("1", "XLR3 25'", "4")])).unwrap();
    let new = parse(&csv(&[("1", "XLR3 25'", "40")])).unwrap();
    assert_ne!(old.revision, new.revision);
    let p = pull_list(
        Some(&new),
        &[need(&format!("{}/XLR3", old.revision), 25, 1)],
    );
    assert!(p.lines.is_empty());
    assert_eq!(p.outside[0].reason, OutsideReason::OtherInventory);
}

// --- Lines content ---

#[test]
fn empty_input_gives_an_empty_list_that_still_names_the_revision() {
    let i = inv();
    let p = pull_list(Some(&i), &[]);
    assert_eq!(p.inventory_revision.as_deref(), Some(i.revision.as_str()));
    assert!(p.lines.is_empty() && p.outside.is_empty());
    assert_eq!(p.short_count(), 0);
    assert_eq!(pull_list(None, &[]), PullList::default());
}

#[test]
fn catalog_revision_from_the_adapter_round_trips_into_the_pull_list() {
    let i = inv();
    let cat = i.catalog("XLR3").unwrap();
    // Take the catalog's own 50' length: owned 0, 2 needed -> short 2.
    let line = NeededLine {
        catalog_revision: cat.revision.clone(),
        length_um: cat.lengths[1].um(),
        count: 2,
    };
    assert_eq!(cat.lengths[1].um(), 50 * FT);
    let p = pull_list(Some(&i), &[line]);
    assert_eq!(p.lines.len(), 1);
    assert_eq!((p.lines[0].family, p.lines[0].connector), ("XLR3", "XLR3"));
    assert_eq!(p.lines[0].shortfall, 2);
}

#[test]
fn duplicate_product_ids_are_all_listed_in_inventory_order() {
    let i = parse(&csv(&[
        ("7", "UG 25'", "2"),
        ("7", "UG 25'", "3"),
        ("8", "UG 25' @ box", "1"),
    ]))
    .unwrap();
    let r = format!("{}/UG (Edison)", i.revision);
    let p = pull_list(Some(&i), &[need(&r, 25, 8)]);
    let l = &p.lines[0];
    assert_eq!(l.connector, "NEMA 5-15");
    assert_eq!(l.owned, 6);
    assert_eq!(l.shortfall, 2); // 8 - 6
    let ids: Vec<&str> = l.products.iter().map(|p| p.product_id.as_str()).collect();
    assert_eq!(ids, vec!["7", "7", "8"]);
    let owned: Vec<i64> = l.products.iter().map(|p| p.owned).collect();
    assert_eq!(owned, vec![2, 3, 1]);
}

#[test]
fn pull_list_does_not_modify_the_inventory_or_the_input() {
    let i = inv();
    let before = i.clone();
    let lines = vec![need(&xlr(&i), 25, 3)];
    let lines_before = lines.clone();
    let _ = pull_list(Some(&i), &lines);
    assert_eq!(i, before);
    assert_eq!(lines, lines_before);
}
