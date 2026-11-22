//! Inventory adapter tests. The fixture is SYNTHETIC (invented ids from
//! 900000, generic names); no real inventory is ever read here.

use cablepath_inventory::*;

const FIXTURE: &[u8] = include_bytes!("fixtures/synthetic-inventory.csv");
const FT: i64 = UM_PER_FOOT;

/// A tiny export with the three required columns, LF line ends.
fn csv(rows: &[(&str, &str, &str)]) -> Vec<u8> {
    let mut s = String::from("\"Product Id\",\"Product Name\",\"Owned\"\n");
    for (id, name, owned) in rows {
        s.push_str(&format!("\"{id}\",\"{name}\",\"{owned}\"\n"));
    }
    s.into_bytes()
}

fn one(name: &str) -> Inventory {
    parse(&csv(&[("1", name, "1")])).unwrap()
}

fn lengths(inv: &Inventory, family: &str) -> Vec<i64> {
    inv.family(family)
        .unwrap_or_else(|| panic!("family {family} missing"))
        .lengths
        .iter()
        .map(|l| l.length_um)
        .collect()
}

// --- CSV reader ---

#[test]
fn quotes_doubled_quotes_commas_and_newlines_inside_a_field() {
    let inv = parse(&csv(&[("1", "XLR3 25' \"\"neutrik, noir\"\"", "3")])).unwrap();
    let f = inv.family("XLR3").unwrap();
    assert_eq!(f.lengths[0].length_um, 25 * FT);
    assert_eq!(f.lengths[0].products[0].name, "XLR3 25' \"neutrik, noir\"");
    let multi = b"\"Product Id\",\"Product Name\",\"Owned\"\n\"1\",\"SDI 10'\nnote\",\"1\"\n";
    let inv = parse(multi).unwrap();
    assert_eq!(lengths(&inv, "SDI"), vec![10 * FT]);
}

#[test]
fn bom_crlf_and_missing_final_newline() {
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(
        b"\"Product Id\",\"Product Name\",\"Owned\"\r\n\"1\",\"SDI 25'\",\"2\"\r\n\r\n\"2\",\"SDI 50'\",\"1\"",
    );
    let inv = parse(&bytes).unwrap();
    assert_eq!(lengths(&inv, "SDI"), vec![25 * FT, 50 * FT]);
    assert_eq!(inv.product_count, 2);
}

#[test]
fn zero_width_space_cell_is_empty() {
    // An Owned cell holding only U+200B counts as empty (0 owned).
    let inv = parse(&csv(&[("1", "SDI 25'", "\u{200b}")])).unwrap();
    assert_eq!(inv.family("SDI").unwrap().lengths[0].owned, 0);
    // A name that is only U+200B matches nothing and is ignored.
    let inv = parse(&csv(&[("1", "\u{200b}", "1")])).unwrap();
    assert_eq!((inv.families.len(), inv.ignored), (0, 1));
}

#[test]
fn unterminated_quote_is_an_error() {
    let e =
        parse(b"\"Product Id\",\"Product Name\",\"Owned\"\n\"1\",\"SDI 25',\"1\"\n").unwrap_err();
    assert!(matches!(e, InventoryError::UnterminatedQuote { .. }));
}

#[test]
fn not_utf8_and_empty_files_are_errors() {
    assert_eq!(
        parse(&[0xFF, 0xFE, 0x41]).unwrap_err(),
        InventoryError::NotUtf8
    );
    assert_eq!(parse(b"").unwrap_err(), InventoryError::Empty);
    assert_eq!(parse(b"\xEF\xBB\xBF").unwrap_err(), InventoryError::Empty);
}

#[test]
fn columns_are_found_by_header_name_in_any_order() {
    let bytes =
        b"\"Owned\",\"Extra\",\"Product Name\",\"Product Id\"\n\"7\",\"x\",\"SDI 25'\",\"9\"\n";
    let inv = parse(bytes).unwrap();
    let l = &inv.family("SDI").unwrap().lengths[0];
    assert_eq!((l.owned, l.products[0].product_id.as_str()), (7, "9"));
}

#[test]
fn each_missing_required_column_is_named() {
    for (header, missing) in [
        ("\"Product Name\",\"Owned\"", "Product Id"),
        ("\"Product Id\",\"Owned\"", "Product Name"),
        ("\"Product Id\",\"Product Name\"", "Owned"),
        // Case matters: `Product ID` is another column in the real export.
        ("\"Product ID\",\"Product Name\",\"Owned\"", "Product Id"),
    ] {
        let e = parse(format!("{header}\n").as_bytes()).unwrap_err();
        assert_eq!(e, InventoryError::MissingColumn(missing));
        assert!(e.to_string().contains(missing));
    }
}

#[test]
fn a_row_too_short_for_the_required_columns_is_an_error() {
    let e = parse(b"\"Product Id\",\"Product Name\",\"Owned\"\n\"1\",\"SDI 25'\"\n").unwrap_err();
    assert_eq!(e, InventoryError::ShortRow { record: 2 });
}

// --- Families: one test per family ---

#[test]
fn every_family_matches_its_prefix() {
    // (product name, family, connector)
    let cases = [
        ("SDI 12G 25'", "SDI 12G", "BNC"),
        ("SDI 25'", "SDI", "BNC"),
        ("CAT6 25'", "CAT6", "RJ45"),
        ("Ethercon 25'", "Ethercon", "etherCON"),
        ("HDMI 25'", "HDMI", "HDMI"),
        ("HDMI Fibre 100'", "HDMI fibre", "HDMI"),
        ("DVI 25'", "DVI", "DVI"),
        ("XLR3 25'", "XLR3", "XLR3"),
        ("Speakon 4 25'", "Speakon 4", "NL4"),
        ("P4 25'", "P4", "P4"),
        ("337 25'", "337", "337"),
        ("DMX 25'", "DMX-5", "XLR5"),
        ("DMX-3 25'", "DMX-3", "XLR3"),
        ("Socapex 1K 25'", "Socapex 1K", "Socapex"),
        ("Socapex 2K 104'", "Socapex 2K", "Socapex"),
        ("TL3 25'", "TL3", "TL3"),
        ("TL4 25'", "TL4", "TL4"),
        ("Truecon 25'", "Truecon", "powerCON TRUE1"),
        ("UG 25'", "UG (Edison)", "NEMA 5-15"),
        ("Camlock 25'", "Camlock", "Camlock"),
        ("Bobine SDI 300'", "Bobine SDI", "BNC"),
        ("Bobine CAT 6 500'", "Bobine CAT6", "RJ45"),
        ("Bobine CAT6 500'", "Bobine CAT6", "RJ45"),
        ("Bobine fibre multimode 500'", "Bobine fibre MM", "fibre"),
        ("Bobine fibre single mode 500'", "Bobine fibre SM", "fibre"),
    ];
    for (name, family, connector) in cases {
        let inv = one(name);
        assert_eq!(inv.families.len(), 1, "{name}");
        assert_eq!(inv.families[0].name, family, "{name}");
        assert_eq!(inv.families[0].connector, connector, "{name}");
    }
    // The table covers 24 families and the test covers each of them.
    assert_eq!(family_table().len(), 24);
    for (family, _) in family_table() {
        assert!(cases.iter().any(|c| c.1 == family), "untested: {family}");
    }
}

#[test]
fn matching_is_case_insensitive_and_trimmed() {
    assert_eq!(one("  xlr3 25'  ").families[0].name, "XLR3");
    assert_eq!(one("SOCAPEX 2K 50'").families[0].name, "Socapex 2K");
}

#[test]
fn order_cases_sdi_12g_vs_sdi_and_dmx_3_vs_dmx() {
    assert_eq!(one("SDI 12G 50'").families[0].name, "SDI 12G");
    assert_eq!(one("SDI 100'").families[0].name, "SDI");
    assert_eq!(one("DMX-3 50'").families[0].name, "DMX-3");
    assert_eq!(one("DMX 50'").families[0].name, "DMX-5");
}

#[test]
fn a_prefix_without_the_required_digit_is_listed_but_never_stocked() {
    // `xlr3 ` is the prefix but no digit follows: a loose match. It is
    // reviewed as "sans longueur" even though the name ends in a length.
    for name in [
        "SDI cable 25'",
        "XLR3 court 25'",
        "UG adaptateur 5'",
        "HDMI long 6'",
    ] {
        let inv = one(name);
        assert!(inv.families.is_empty(), "{name}");
        assert_eq!((inv.no_length.len(), inv.ignored), (1, 0), "{name}");
    }
    // An exact match elsewhere in the table beats a loose earlier one.
    let inv = one("SDI 12G x'");
    assert_eq!(
        (inv.families.len(), inv.no_length[0].family),
        (0, "SDI 12G")
    );
}

#[test]
fn products_outside_every_family_are_only_counted() {
    let inv = parse(&csv(&[
        ("1", "Truss carre 10'", "4"),
        ("2", "Ecran LED 55 pouces", "1"),
        ("3", "Gaffer tape noir", "-3"),
        ("4", "XLR3 10'", "1"),
    ]))
    .unwrap();
    assert_eq!(inv.ignored, 3);
    assert_eq!(inv.families.len(), 1);
    assert!(inv.no_length.is_empty());
}

// --- Length ---

#[test]
fn length_is_the_last_integer_feet_and_both_apostrophes_work() {
    assert_eq!(lengths(&one("XLR3 25'"), "XLR3"), vec![25 * FT]);
    assert_eq!(lengths(&one("XLR3 25\u{2019}"), "XLR3"), vec![25 * FT]);
    assert_eq!(
        lengths(&one("Socapex 2K 104'"), "Socapex 2K"),
        vec![104 * FT]
    );
    assert_eq!(
        lengths(&one("Bobine SDI 300'"), "Bobine SDI"),
        vec![300 * FT]
    );
    // The LAST length wins.
    assert_eq!(
        lengths(&one("UG 25' @ box 10'"), "UG (Edison)"),
        vec![10 * FT]
    );
    assert_eq!(lengths(&one("UG 25' @ box"), "UG (Edison)"), vec![25 * FT]);
}

#[test]
fn length_is_exact_integer_micrometres() {
    assert_eq!(25 * FT, 7_620_000);
    assert_eq!(lengths(&one("SDI 100'"), "SDI"), vec![30_480_000]);
}

#[test]
fn no_length_means_sans_longueur_and_never_a_catalog() {
    let inv = parse(&csv(&[
        ("10", "HDMI court", "3"),
        ("11", "SDI patch", "2"),
        ("12", "SDI 0'", "1"),
    ]))
    .unwrap();
    assert!(inv.families.is_empty());
    let ids: Vec<(&str, &str)> = inv
        .no_length
        .iter()
        .map(|n| (n.product_id.as_str(), n.family))
        .collect();
    assert_eq!(ids, vec![("10", "HDMI"), ("11", "SDI"), ("12", "SDI")]);
    assert!(inv.catalog("SDI").is_none());
}

#[test]
fn a_decimal_length_is_not_an_integer_length() {
    // `1.5'` is not `<int>'`: the product is "sans longueur", never 5 ft.
    let inv = one("HDMI 1.5'");
    assert!(inv.families.is_empty());
    assert_eq!(inv.no_length.len(), 1);
}

#[test]
fn overflow_is_an_error_never_a_wrap() {
    // i64::MAX / 304_800 = 30_260_406_945_061; one more overflows.
    let ok = one("SDI 30260406945061'");
    assert_eq!(ok.families[0].lengths[0].length_um, 30_260_406_945_061 * FT);
    for name in ["SDI 30260406945062'", "SDI 99999999999999999999999'"] {
        let e = parse(&csv(&[("1", name, "1")])).unwrap_err();
        assert_eq!(e, InventoryError::Overflow { record: 2 }, "{name}");
    }
    // A sum of Owned that overflows is refused too.
    let e = parse(&csv(&[
        ("1", "SDI 25'", "9223372036854775807"),
        ("2", "SDI 25' @ box", "1"),
    ]))
    .unwrap_err();
    assert_eq!(e, InventoryError::Overflow { record: 3 });
}

// --- Duplicates and Owned ---

#[test]
fn duplicate_lengths_collapse_and_owned_is_summed() {
    let inv = parse(&csv(&[
        ("1", "UG 25'", "10"),
        ("2", "UG 25' @ box", "5"),
        ("3", "UG 50'", "2"),
    ]))
    .unwrap();
    let f = inv.family("UG (Edison)").unwrap();
    assert_eq!(f.lengths.len(), 2);
    assert_eq!(f.lengths[0].length_um, 25 * FT);
    assert_eq!(f.lengths[0].owned, 15);
    assert_eq!(f.lengths[0].products.len(), 2);
    assert_eq!(f.owned_total(), 17);
    // One catalog length per distinct length; Owned never enters it.
    let cat = inv.catalog("UG (Edison)").unwrap();
    assert_eq!(cat.lengths.len(), 2);
}

#[test]
fn owned_can_be_negative_and_a_non_integer_is_named() {
    let inv = parse(&csv(&[("1", "XLR3 25'", "-4")])).unwrap();
    assert_eq!(inv.family("XLR3").unwrap().lengths[0].owned, -4);
    let e = parse(&csv(&[("1", "XLR3 25'", "dix")])).unwrap_err();
    assert_eq!(
        e,
        InventoryError::BadOwned {
            record: 2,
            value: "dix".into()
        }
    );
    // An unmatched product's Owned is never read.
    assert!(parse(&csv(&[("1", "Truss 10'", "dix")])).is_ok());
}

#[test]
fn lengths_are_sorted_shortest_first() {
    let inv = parse(&csv(&[
        ("1", "XLR3 100'", "1"),
        ("2", "XLR3 10'", "1"),
        ("3", "XLR3 50'", "1"),
    ]))
    .unwrap();
    assert_eq!(lengths(&inv, "XLR3"), vec![10 * FT, 50 * FT, 100 * FT]);
}

// --- Revision and catalog ---

#[test]
fn revision_is_the_sha256_prefix_of_the_file() {
    // sha256 of this exact file: 55afe813a69bfc47...
    let bytes = b"\"Product Id\",\"Product Name\",\"Owned\"\n\"1\",\"SDI 25'\",\"2\"\n";
    let inv = parse(bytes).unwrap();
    assert_eq!(inv.revision, "INV-55afe813a69b");
    assert_eq!(inv.rules_version, "FAM-2026-11-18");
}

#[test]
fn revision_is_deterministic_and_follows_the_bytes() {
    let a = parse(FIXTURE).unwrap();
    let b = parse(FIXTURE).unwrap();
    assert_eq!(a, b);
    let mut other = FIXTURE.to_vec();
    other.extend_from_slice(b"\n");
    assert_ne!(parse(&other).unwrap().revision, a.revision);
    assert!(a.revision.starts_with("INV-") && a.revision.len() == 4 + 12);
}

#[test]
fn catalog_revision_names_inventory_and_family() {
    let inv = parse(&csv(&[("1", "XLR3 100'", "1"), ("2", "XLR3 50'", "1")])).unwrap();
    let cat = inv.catalog("XLR3").unwrap();
    assert_eq!(cat.revision, format!("{}/XLR3", inv.revision));
    let ums: Vec<i64> = cat.lengths.iter().map(|l| l.um()).collect();
    assert_eq!(ums, vec![50 * FT, 100 * FT]);
    assert!(inv.catalog("SDI").is_none());
}

// --- Synthetic fixture ---

#[test]
fn the_synthetic_fixture_reads_as_designed() {
    let inv = parse(FIXTURE).unwrap();
    assert_eq!(inv.product_count, 49);
    assert_eq!(inv.families.len(), 24);
    assert_eq!(inv.ignored, 5);
    let sans: Vec<&str> = inv.no_length.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(sans, vec!["SDI patch", "HDMI court"]);
    assert_eq!(
        lengths(&inv, "SDI"),
        vec![10 * FT, 25 * FT, 50 * FT, 100 * FT]
    );
    // `SDI 100'` and `SDI 100' @ box` collapse; both products are kept.
    let sdi = inv.family("SDI").unwrap();
    assert_eq!(sdi.lengths[3].products.len(), 2);
    assert_eq!(sdi.lengths[3].owned, 4);
    assert_eq!(
        lengths(&inv, "XLR3"),
        vec![10 * FT, 25 * FT, 50 * FT, 100 * FT]
    );
    assert_eq!(lengths(&inv, "Bobine fibre SM"), vec![1000 * FT]);
    assert_eq!(lengths(&inv, "Socapex 2K"), vec![50 * FT, 104 * FT]);
    // Every product id is invented (from 900000).
    for f in &inv.families {
        for l in &f.lengths {
            for p in &l.products {
                assert!(p.product_id.parse::<u32>().unwrap() >= 900_000);
            }
        }
    }
}

// --- Diff ---

fn fam<'a>(d: &'a [FamilyDiff], name: &str) -> &'a FamilyDiff {
    d.iter().find(|f| f.name == name).unwrap()
}

#[test]
fn first_import_marks_every_family_new() {
    let new = parse(FIXTURE).unwrap();
    let d = diff(None, &new);
    assert_eq!(d.len(), 24);
    assert!(
        d.iter()
            .all(|f| f.change == Change::New && f.removed.is_empty())
    );
    assert!(!is_empty_diff(&d));
    assert_eq!(fam(&d, "SDI").added, lengths(&new, "SDI"));
}

#[test]
fn re_import_of_the_same_file_gives_the_same_revision_and_an_empty_diff() {
    let a = parse(FIXTURE).unwrap();
    let b = parse(FIXTURE).unwrap();
    assert_eq!(a.revision, b.revision);
    let d = diff(Some(&a), &b);
    assert!(is_empty_diff(&d));
    assert!(d.iter().all(|f| f.added.is_empty() && f.removed.is_empty()));
}

#[test]
fn diff_reports_added_removed_new_and_removed_families() {
    let old = parse(&csv(&[
        ("1", "XLR3 25'", "1"),
        ("2", "XLR3 50'", "1"),
        ("3", "SDI 10'", "1"),
        ("4", "DVI 15'", "1"),
    ]))
    .unwrap();
    let new = parse(&csv(&[
        ("1", "XLR3 50'", "1"),
        ("2", "XLR3 100'", "1"),
        ("3", "SDI 10'", "9"),
        ("4", "CAT6 25'", "1"),
    ]))
    .unwrap();
    let d = diff(Some(&old), &new);
    let x = fam(&d, "XLR3");
    assert_eq!(x.change, Change::Changed);
    assert_eq!(x.added, vec![100 * FT]);
    assert_eq!(x.removed, vec![25 * FT]);
    // Owned changed but no length did: unchanged.
    assert_eq!(fam(&d, "SDI").change, Change::Unchanged);
    assert_eq!(fam(&d, "CAT6").change, Change::New);
    let dvi = fam(&d, "DVI");
    assert_eq!(dvi.change, Change::Removed);
    assert_eq!(dvi.removed, vec![15 * FT]);
    // New inventory's families first (table order), removed ones last.
    assert_eq!(d.last().unwrap().name, "DVI");
}
