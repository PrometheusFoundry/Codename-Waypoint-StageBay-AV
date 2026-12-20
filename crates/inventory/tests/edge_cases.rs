//! Inventory adapter edge cases. SYNTHETIC data only (invented ids and
//! names). Every expected value is derived by hand from the rules in
//! `src/lib.rs`: 1 ft = 304 800 um, family table order, first exact match.

use cablepath_inventory::*;

const FT: i64 = UM_PER_FOOT;
const HEADER: &str = "\"Product Id\",\"Product Name\",\"Owned\"";

fn csv(rows: &[(&str, &str, &str)]) -> Vec<u8> {
    let mut s = format!("{HEADER}\n");
    for (id, name, owned) in rows {
        // Double any quote inside a field, as the real export does.
        let name = name.replace('"', "\"\"");
        s.push_str(&format!("\"{id}\",\"{name}\",\"{owned}\"\n"));
    }
    s.into_bytes()
}

fn one(name: &str) -> Inventory {
    parse(&csv(&[("1", name, "1")])).unwrap()
}

fn lens(inv: &Inventory, family: &str) -> Vec<i64> {
    inv.family(family)
        .unwrap_or_else(|| panic!("family {family} missing"))
        .lengths
        .iter()
        .map(|l| l.length_um)
        .collect()
}

// --- Delimiters, BOM, line ends ---

#[test]
fn semicolon_delimited_file_is_refused_not_guessed() {
    // Only commas separate cells: the header is ONE cell
    // `Product Id;Product Name;Owned`, so the first required column is absent.
    let bytes = b"\"Product Id\";\"Product Name\";\"Owned\"\n\"1\";\"XLR3 25'\";\"2\"\n";
    assert_eq!(
        parse(bytes).unwrap_err(),
        InventoryError::MissingColumn("Product Id")
    );
}

#[test]
fn semicolon_inside_a_quoted_name_is_just_text() {
    let inv = one("XLR3 25'; noir");
    assert_eq!(inv.family("XLR3").unwrap().lengths[0].length_um, 25 * FT);
    assert_eq!(
        inv.family("XLR3").unwrap().lengths[0].products[0].name,
        "XLR3 25'; noir"
    );
}

#[test]
fn bom_crlf_with_blank_lines_and_no_final_newline() {
    let s = "\u{feff}\"Product Id\",\"Product Name\",\"Owned\"\r\n\r\n\"1\",\"SDI 10'\",\"2\"\r\n\r\n\"2\",\"SDI 20'\",\"3\"";
    let inv = parse(s.as_bytes()).unwrap();
    // Blank lines are not products.
    assert_eq!(inv.product_count, 2);
    assert_eq!(lens(&inv, "SDI"), vec![10 * FT, 20 * FT]);
}

#[test]
fn lone_cr_line_ends_are_record_separators() {
    let s = "\"Product Id\",\"Product Name\",\"Owned\"\r\"1\",\"SDI 10'\",\"2\"\r\"2\",\"SDI 20'\",\"3\"\r";
    let inv = parse(s.as_bytes()).unwrap();
    assert_eq!(inv.product_count, 2);
    assert_eq!(lens(&inv, "SDI"), vec![10 * FT, 20 * FT]);
}

#[test]
fn a_second_bom_is_stripped_from_the_header_cell_name() {
    // `parse` removes one BOM; the next one lands inside the first header
    // cell, and `column` trims leading BOMs when it compares names.
    let s = "\u{feff}\u{feff}\"Product Id\",\"Product Name\",\"Owned\"\n\"1\",\"SDI 10'\",\"2\"\n";
    let inv = parse(s.as_bytes()).unwrap();
    assert_eq!(lens(&inv, "SDI"), vec![10 * FT]);
}

#[test]
fn header_only_file_is_a_valid_empty_inventory() {
    let inv = parse(format!("{HEADER}\n").as_bytes()).unwrap();
    assert_eq!(inv.product_count, 0);
    assert_eq!(inv.ignored, 0);
    assert!(inv.families.is_empty());
    assert!(inv.no_length.is_empty());
    assert!(inv.catalog("SDI").is_none());
}

#[test]
fn only_blank_lines_is_empty_error() {
    assert_eq!(parse(b"\n\r\n\n").unwrap_err(), InventoryError::Empty);
}

#[test]
fn a_line_of_spaces_is_a_short_row_not_a_blank_line() {
    // Only a truly empty line is skipped; "   " is one cell, below the 3
    // required columns, so the import is refused (never guessed).
    let s = format!("{HEADER}\n   \n");
    assert_eq!(
        parse(s.as_bytes()).unwrap_err(),
        InventoryError::ShortRow { record: 2 }
    );
}

// --- Headers ---

#[test]
fn header_names_tolerate_padding_but_not_case() {
    let ok = "\" Product Id \",\"\u{200b}Product Name\",\"Owned \"\n\"1\",\"SDI 10'\",\"2\"\n";
    assert_eq!(lens(&parse(ok.as_bytes()).unwrap(), "SDI"), vec![10 * FT]);
    let lower = "\"product id\",\"Product Name\",\"Owned\"\n";
    assert_eq!(
        parse(lower.as_bytes()).unwrap_err(),
        InventoryError::MissingColumn("Product Id")
    );
}

#[test]
fn duplicate_header_columns_use_the_first_one() {
    let s = "\"Product Id\",\"Product Name\",\"Owned\",\"Owned\"\n\"1\",\"SDI 10'\",\"7\",\"not a number\"\n";
    let inv = parse(s.as_bytes()).unwrap();
    assert_eq!(inv.family("SDI").unwrap().lengths[0].owned, 7);
}

#[test]
fn extra_columns_and_extra_cells_are_ignored() {
    let s = "\"Extra\",\"Product Id\",\"Product Name\",\"Owned\"\n\"x\",\"1\",\"SDI 10'\",\"4\",\"surplus\",\"more\"\n";
    let inv = parse(s.as_bytes()).unwrap();
    assert_eq!(inv.family("SDI").unwrap().lengths[0].owned, 4);
}

// --- Malformed rows ---

#[test]
fn short_row_record_number_counts_records_not_file_lines() {
    // Records: 1 header, 2 good row, 3 short row (the blank line is not one).
    let s = format!("{HEADER}\n\n\"1\",\"SDI 10'\",\"2\"\n\"2\",\"SDI 20'\"\n");
    assert_eq!(
        parse(s.as_bytes()).unwrap_err(),
        InventoryError::ShortRow { record: 3 }
    );
}

#[test]
fn a_short_row_is_refused_even_when_its_product_would_be_ignored() {
    let s = format!("{HEADER}\n\"1\",\"Gaffer tape\"\n");
    assert_eq!(
        parse(s.as_bytes()).unwrap_err(),
        InventoryError::ShortRow { record: 2 }
    );
}

#[test]
fn bad_owned_only_matters_on_a_product_that_reaches_a_length() {
    // Unknown family and no-length products are never given an Owned check.
    let inv = parse(&csv(&[
        ("1", "Gaffer tape", "abc"),
        ("2", "XLR3 sans longueur", "xyz"),
        ("3", "XLR3 10'", "5"),
    ]))
    .unwrap();
    assert_eq!(inv.ignored, 1);
    assert_eq!(inv.no_length.len(), 1);
    assert_eq!(inv.family("XLR3").unwrap().lengths[0].owned, 5);
    // The same text on a stocked product is refused and named.
    let e = parse(&csv(&[("1", "XLR3 10'", "3.0")])).unwrap_err();
    assert_eq!(
        e,
        InventoryError::BadOwned {
            record: 2,
            value: "3.0".to_string()
        }
    );
}

#[test]
fn owned_parsing_forms() {
    let inv = parse(&csv(&[
        ("1", "SDI 10'", ""),
        ("2", "SDI 20'", " 5 "),
        ("3", "SDI 30'", "+3"),
        ("4", "SDI 40'", "-2"),
        ("5", "SDI 50'", "\u{200b}"),
    ]))
    .unwrap();
    let owned: Vec<i64> = inv
        .family("SDI")
        .unwrap()
        .lengths
        .iter()
        .map(|l| l.owned)
        .collect();
    // empty -> 0, padded -> 5, "+3" -> 3, "-2" -> -2, only U+200B -> empty -> 0
    assert_eq!(owned, vec![0, 5, 3, -2, 0]);
    // A thousands separator is not an integer.
    let e = parse(&csv(&[("1", "SDI 10'", "1,000")])).unwrap_err();
    assert_eq!(
        e,
        InventoryError::BadOwned {
            record: 2,
            value: "1,000".to_string()
        }
    );
}

#[test]
fn unterminated_quote_reports_the_record_it_opened_in() {
    let s = format!("{HEADER}\n\"1\",\"SDI 10'\",\"1\"\n\"2\",\"SDI 20',\"1\"\n");
    // Records 1 and 2 are complete; the third never closes its quote.
    assert_eq!(
        parse(s.as_bytes()).unwrap_err(),
        InventoryError::UnterminatedQuote { record: 3 }
    );
}

#[test]
fn a_bare_inch_mark_in_an_unquoted_field_opens_a_quote_and_is_refused() {
    // The real export quotes every field; an unquoted `"` starts a quoted
    // run that swallows the rest of the file, which is then refused.
    let s = format!("{HEADER}\n1,XLR3 10\",1\n");
    assert_eq!(
        parse(s.as_bytes()).unwrap_err(),
        InventoryError::UnterminatedQuote { record: 2 }
    );
}

#[test]
fn error_messages_are_french_and_carry_the_record() {
    assert!(
        InventoryError::ShortRow { record: 7 }
            .to_string()
            .contains("enregistrement 7")
    );
    assert!(
        InventoryError::UnterminatedQuote { record: 4 }
            .to_string()
            .contains("4")
    );
    assert!(
        InventoryError::MissingColumn("Owned")
            .to_string()
            .contains("Owned")
    );
    let bad = InventoryError::BadOwned {
        record: 9,
        value: "x".into(),
    }
    .to_string();
    assert!(bad.contains("enregistrement 9") && bad.contains('x'));
    assert!(InventoryError::NotUtf8.to_string().contains("UTF-8"));
}

// --- Case, accents, whitespace in names ---

#[test]
fn names_match_case_insensitively_including_mixed_and_upper_case() {
    let inv = parse(&csv(&[
        ("1", "BOBINE FIBRE MULTIMODE 300'", "1"),
        ("2", "SpEaKoN 4 50'", "1"),
        ("3", "SDI 12G 25'", "1"),
    ]))
    .unwrap();
    assert_eq!(lens(&inv, "Bobine fibre MM"), vec![300 * FT]);
    assert_eq!(lens(&inv, "Speakon 4"), vec![50 * FT]);
    // `sdi 12g ` rule (first in the table) wins over `sdi ` + digit.
    assert_eq!(lens(&inv, "SDI 12G"), vec![25 * FT]);
    assert!(inv.family("SDI").is_none());
}

#[test]
fn accented_prefixes_are_not_folded_and_stay_ignored() {
    // The table holds the ASCII spelling only; `é` is not `e`.
    let inv = parse(&csv(&[
        ("1", "ÉTHERCON 25'", "1"),
        ("2", "Éthercon 25'", "1"),
    ]))
    .unwrap();
    assert_eq!(inv.ignored, 2);
    assert!(inv.families.is_empty());
    assert!(inv.no_length.is_empty());
}

#[test]
fn accents_elsewhere_in_the_name_do_not_disturb_the_match() {
    let inv = one("XLR3 25' noir été");
    assert_eq!(lens(&inv, "XLR3"), vec![25 * FT]);
}

#[test]
fn unicode_whitespace_and_zero_width_space_around_the_name_are_trimmed() {
    // NBSP and U+200B at either end are removed before matching.
    let inv = one("\u{a0}\u{200b}XLR3 25'\u{200b}\u{a0}");
    let p = &inv.family("XLR3").unwrap().lengths[0].products[0];
    assert_eq!(p.name, "XLR3 25'");
    // An NBSP INSIDE the prefix is not the ASCII space the table needs.
    let inv = one("XLR3\u{a0}25'");
    assert_eq!(inv.ignored, 1);
}

#[test]
fn id_and_name_are_stored_trimmed() {
    let inv = parse(&csv(&[("  12 ", "  SDI 10'  ", "1")])).unwrap();
    let p = &inv.family("SDI").unwrap().lengths[0].products[0];
    assert_eq!((p.product_id.as_str(), p.name.as_str()), ("12", "SDI 10'"));
}

#[test]
fn empty_name_is_ignored_and_empty_id_is_kept_empty() {
    let inv = parse(&csv(&[("1", "", "1"), ("", "SDI 10'", "1")])).unwrap();
    assert_eq!(inv.ignored, 1);
    assert_eq!(
        inv.family("SDI").unwrap().lengths[0].products[0].product_id,
        ""
    );
}

// --- Family matching ---

#[test]
fn family_prefix_boundaries() {
    let cases: &[(&str, Option<&str>)] = &[
        ("cat6 25'", Some("CAT6")),
        ("cat6a 25'", None), // prefix is `cat6 ` with the space
        ("cat 6 25'", None), // not the bobine spelling either
        ("dmx 25'", Some("DMX-5")),
        ("dmx-3 25'", Some("DMX-3")),
        ("dmx-5 25'", None), // no such prefix in the table
        ("dmx25'", None),
        ("p4 25'", Some("P4")),
        ("p40 25'", None),
        ("337 25'", Some("337")),
        ("3370 25'", None),
        ("socapex 1k 25'", Some("Socapex 1K")),
        ("socapex 2k 25'", Some("Socapex 2K")),
        ("socapex 3k 25'", None),
        ("tl3 25'", Some("TL3")),
        ("tl4 25'", Some("TL4")),
        ("truecon 25'", Some("Truecon")),
        ("camlock 25'", Some("Camlock")),
        ("camlock25'", Some("Camlock")), // no space or digit rule here
        ("bobine cat 6 300'", Some("Bobine CAT6")),
        ("bobine cat6 300'", Some("Bobine CAT6")),
        ("bobine sdi 500'", Some("Bobine SDI")),
        ("bobine fibre single mode 500'", Some("Bobine fibre SM")),
        ("bobine fibre multimode 500'", Some("Bobine fibre MM")),
        ("ug 25'", Some("UG (Edison)")),
        ("ug25'", None),
    ];
    for (name, want) in cases {
        let inv = one(name);
        match want {
            Some(f) => assert_eq!(lens(&inv, f).len(), 1, "{name}"),
            None => {
                assert!(inv.families.is_empty(), "{name}");
                assert_eq!(inv.ignored + inv.no_length.len(), 1, "{name}");
            }
        }
    }
}

#[test]
fn hdmi_fibre_is_its_own_family_and_hdmi_digit_is_hdmi() {
    // `hdmi ` + digit is not exact for `hdmi fibre 25'` (next char `f`), so the
    // later `hdmi fibre` rule matches exactly.
    let inv = parse(&csv(&[
        ("1", "HDMI fibre 25'", "1"),
        ("2", "HDMI 25'", "1"),
    ]))
    .unwrap();
    assert_eq!(lens(&inv, "HDMI fibre"), vec![25 * FT]);
    assert_eq!(lens(&inv, "HDMI"), vec![25 * FT]);
    // Table order: HDMI (index 4) before HDMI fibre (index 5).
    let names: Vec<&str> = inv.families.iter().map(|f| f.name).collect();
    assert_eq!(names, vec!["HDMI", "HDMI fibre"]);
}

#[test]
fn sdi_12g_without_trailing_space_falls_back_to_sdi_with_a_digit() {
    // `sdi 12g` has no space after `12g`, so rule 1 fails; rule 2 (`sdi ` then
    // a digit `1`) matches exactly but there is no `'` length.
    let inv = one("SDI 12G");
    assert!(inv.families.is_empty());
    assert_eq!(inv.no_length.len(), 1);
    assert_eq!(inv.no_length[0].family, "SDI");
}

#[test]
fn an_exact_match_later_in_the_table_beats_a_loose_match_earlier() {
    // `dmx-3 xyz 25'` is loose for DMX-3 only; `dmx 25'` is exact for DMX-5.
    // Neither interacts, so each keeps its own outcome.
    let inv = parse(&csv(&[("1", "dmx-3 xyz 25'", "1"), ("2", "dmx 25'", "1")])).unwrap();
    assert_eq!(inv.no_length.len(), 1);
    assert_eq!(inv.no_length[0].family, "DMX-3");
    assert_eq!(lens(&inv, "DMX-5"), vec![25 * FT]);
}

#[test]
fn family_table_is_the_documented_order_and_size() {
    let t = family_table();
    assert_eq!(t.len(), 24);
    assert_eq!(t[0], ("SDI 12G", "BNC"));
    assert_eq!(t[1], ("SDI", "BNC"));
    assert_eq!(t[23], ("Bobine fibre SM", "fibre"));
    assert_eq!(FAMILY_RULES_VERSION, "FAM-2026-11-18");
}

// --- Length parsing from names ---

#[test]
fn feet_parsing_forms() {
    let cases: &[(&str, Option<i64>)] = &[
        ("XLR3 25'", Some(25)),
        ("XLR3 025'", Some(25)), // leading zero
        ("XLR3 25 '", None),     // space before the mark
        ("XLR3 25 ft", None),
        ("XLR3 25ft", None),
        ("XLR3 7.6 m", None), // metres are never read
        ("XLR3 7.6m", None),
        ("XLR3 12\"", None), // inches only
        ("XLR3 0'", None),   // zero feet is no length
        ("XLR3 000'", None),
        ("XLR3 .5'", None),                 // digit run after a dot
        ("XLR3 1,5'", None),                // digit run after a comma
        ("XLR3 10' 50'", Some(50)),         // the LAST mark wins
        ("XLR3 50' (25' spare)", Some(25)), // ... even inside a note
        ("XLR3 25\u{2032}", None),          // prime sign is not an apostrophe
        ("XLR3 25\u{2019}", Some(25)),
    ];
    for (name, want) in cases {
        let inv = one(name);
        match want {
            Some(ft) => assert_eq!(lens(&inv, "XLR3"), vec![ft * FT], "{name}"),
            None => {
                assert!(inv.families.is_empty(), "{name}");
                assert_eq!(inv.no_length.len(), 1, "{name}");
                assert_eq!(inv.no_length[0].family, "XLR3", "{name}");
            }
        }
    }
}

#[test]
fn a_decimal_before_a_later_integer_length_uses_the_integer() {
    // Scan is right to left: `50'` is read first and wins over `1.5'`.
    let inv = one("XLR3 1.5' 50'");
    assert_eq!(lens(&inv, "XLR3"), vec![50 * FT]);
    // Right-most is the decimal: skipped, then the earlier integer is used.
    let inv = one("XLR3 50' 1.5'");
    assert_eq!(lens(&inv, "XLR3"), vec![50 * FT]);
}

#[test]
fn feet_and_inches_name_must_not_become_whole_feet() {
    // 25'6" = 25 ft 6 in = 25*304800 + 6*25400 = 7_772_400 um. Reading it as
    // 25 ft (7_620_000 um) invents a length 152 400 um short. The safe
    // outcome is "sans longueur" (nothing guessed).
    let inv = one("XLR3 25'6\"");
    assert!(
        inv.family("XLR3").is_none(),
        "25'6\" must not be stocked as 25 ft"
    );
    assert_eq!(inv.no_length.len(), 1);
}

#[test]
fn length_boundary_at_i64_limits() {
    // i64::MAX / 304_800 = 30_260_406_945_061 (floor).
    let max_ft: i64 = 30_260_406_945_061;
    let inv = one("SDI 30260406945061'");
    assert_eq!(lens(&inv, "SDI"), vec![max_ft * FT]);
    assert_eq!(
        parse(&csv(&[("1", "SDI 30260406945062'", "1")])).unwrap_err(),
        InventoryError::Overflow { record: 2 }
    );
}

#[test]
fn a_digit_run_too_long_for_i64_is_an_overflow_error() {
    let e = parse(&csv(&[("1", "SDI 9223372036854775808'", "1")])).unwrap_err();
    assert_eq!(e, InventoryError::Overflow { record: 2 });
}

#[test]
fn overflow_error_names_the_row_of_the_offending_product() {
    let e = parse(&csv(&[
        ("1", "SDI 10'", "1"),
        ("2", "SDI 20'", "1"),
        ("3", "SDI 99999999999999999999'", "1"),
    ]))
    .unwrap_err();
    assert_eq!(e, InventoryError::Overflow { record: 4 });
}

// --- Duplicates, quantities, order ---

#[test]
fn duplicate_product_ids_are_each_kept_and_owned_is_summed() {
    // Same id twice on the same length: both products stay (file order).
    let inv = parse(&csv(&[
        ("7", "XLR3 25'", "2"),
        ("7", "XLR3 25'", "3"),
        ("7", "XLR3 50'", "1"),
    ]))
    .unwrap();
    assert_eq!(inv.product_count, 3);
    let f = inv.family("XLR3").unwrap();
    assert_eq!(f.lengths.len(), 2);
    assert_eq!(f.lengths[0].owned, 5);
    let ids: Vec<&str> = f.lengths[0]
        .products
        .iter()
        .map(|p| p.product_id.as_str())
        .collect();
    assert_eq!(ids, vec!["7", "7"]);
    assert_eq!(f.owned_total(), 6);
}

#[test]
fn zero_and_negative_owned_still_define_a_stock_length() {
    // Owned is display data: a 0 or negative count does not remove the length.
    let inv = parse(&csv(&[("1", "SDI 10'", "0"), ("2", "SDI 20'", "-4")])).unwrap();
    assert_eq!(lens(&inv, "SDI"), vec![10 * FT, 20 * FT]);
    assert_eq!(inv.family("SDI").unwrap().owned_total(), -4);
    assert_eq!(inv.catalog("SDI").unwrap().lengths.len(), 2);
}

#[test]
fn owned_sum_with_a_negative_nets_out() {
    let inv = parse(&csv(&[
        ("1", "SDI 25'", "10"),
        ("2", "SDI 25' @ box", "-4"),
    ]))
    .unwrap();
    assert_eq!(inv.family("SDI").unwrap().lengths[0].owned, 6);
}

#[test]
fn negative_overflow_in_a_sum_is_refused() {
    let e = parse(&csv(&[
        ("1", "SDI 25'", "-9223372036854775808"),
        ("2", "SDI 25' @ box", "-1"),
    ]))
    .unwrap_err();
    assert_eq!(e, InventoryError::Overflow { record: 3 });
}

#[test]
fn owned_total_saturates_across_lengths() {
    // Different lengths are never summed in the parser, so this parses; the
    // display total saturates instead of wrapping.
    let inv = parse(&csv(&[
        ("1", "SDI 10'", "9223372036854775807"),
        ("2", "SDI 20'", "9223372036854775807"),
    ]))
    .unwrap();
    assert_eq!(inv.family("SDI").unwrap().owned_total(), i64::MAX);
}

#[test]
fn families_follow_table_order_and_lengths_ascend_whatever_the_file_order() {
    // Table order: SDI (1) < XLR3 (7) < UG (18).
    let inv = parse(&csv(&[
        ("1", "UG 25'", "1"),
        ("2", "XLR3 100'", "1"),
        ("3", "XLR3 10'", "1"),
        ("4", "SDI 5'", "1"),
        ("5", "XLR3 50'", "1"),
    ]))
    .unwrap();
    let names: Vec<&str> = inv.families.iter().map(|f| f.name).collect();
    assert_eq!(names, vec!["SDI", "XLR3", "UG (Edison)"]);
    assert_eq!(lens(&inv, "XLR3"), vec![10 * FT, 50 * FT, 100 * FT]);
}

#[test]
fn reordered_rows_give_the_same_families_but_a_different_revision() {
    let a = parse(&csv(&[("1", "SDI 10'", "1"), ("2", "SDI 20'", "2")])).unwrap();
    let b = parse(&csv(&[("2", "SDI 20'", "2"), ("1", "SDI 10'", "1")])).unwrap();
    assert_eq!(a.families, b.families);
    // The revision hashes the bytes, so a different row order is a new file.
    assert_ne!(a.revision, b.revision);
    // And the diff against the other order is empty (lengths only).
    assert!(is_empty_diff(&diff(Some(&a), &b)));
}

#[test]
fn product_order_inside_a_length_is_file_order() {
    let inv = parse(&csv(&[
        ("9", "UG 25' @ box", "1"),
        ("3", "UG 25'", "1"),
        ("5", "UG 25' spare", "1"),
    ]))
    .unwrap();
    let ids: Vec<&str> = inv.family("UG (Edison)").unwrap().lengths[0]
        .products
        .iter()
        .map(|p| p.product_id.as_str())
        .collect();
    assert_eq!(ids, vec!["9", "3", "5"]);
}

// --- Counters ---

#[test]
fn counters_add_up_to_the_product_count() {
    let inv = parse(&csv(&[
        ("1", "SDI 10'", "1"),     // stocked
        ("2", "SDI patch", "1"),   // loose -> no length
        ("3", "HDMI fibre", "1"),  // exact, no `'` -> no length
        ("4", "Gaffer tape", "1"), // ignored
        ("5", "", "1"),            // ignored
        ("6", "XLR3 0'", "1"),     // zero feet -> no length
    ]))
    .unwrap();
    assert_eq!(inv.product_count, 6);
    assert_eq!(inv.ignored, 2);
    assert_eq!(inv.no_length.len(), 3);
    let stocked: usize = inv
        .families
        .iter()
        .flat_map(|f| &f.lengths)
        .map(|l| l.products.len())
        .sum();
    assert_eq!(stocked, 1);
    assert_eq!(
        inv.ignored + inv.no_length.len() + stocked,
        inv.product_count
    );
    let fams: Vec<&str> = inv.no_length.iter().map(|n| n.family).collect();
    assert_eq!(fams, vec!["SDI", "HDMI fibre", "XLR3"]);
}

// --- Revision and catalog ---

#[test]
fn revision_changes_with_line_endings_and_trailing_newline() {
    let lf = b"\"Product Id\",\"Product Name\",\"Owned\"\n\"1\",\"SDI 25'\",\"2\"\n".to_vec();
    let crlf = b"\"Product Id\",\"Product Name\",\"Owned\"\r\n\"1\",\"SDI 25'\",\"2\"\r\n".to_vec();
    let no_nl = b"\"Product Id\",\"Product Name\",\"Owned\"\n\"1\",\"SDI 25'\",\"2\"".to_vec();
    let (a, b, c) = (
        parse(&lf).unwrap(),
        parse(&crlf).unwrap(),
        parse(&no_nl).unwrap(),
    );
    // Same content, three different byte streams, three revisions.
    assert_eq!(a.families, b.families);
    assert_eq!(a.families, c.families);
    assert_ne!(a.revision, b.revision);
    assert_ne!(a.revision, c.revision);
    assert_ne!(b.revision, c.revision);
    // The known vector from the main test file still holds for `lf`.
    assert_eq!(a.revision, "INV-55afe813a69b");
}

#[test]
fn revision_is_stable_across_many_parses() {
    let bytes = csv(&[("1", "SDI 10'", "1"), ("2", "XLR3 25'", "4")]);
    let first = parse(&bytes).unwrap();
    for _ in 0..5 {
        assert_eq!(parse(&bytes).unwrap(), first);
    }
}

#[test]
fn a_bom_changes_the_revision_but_not_the_content() {
    let plain = csv(&[("1", "SDI 10'", "1")]);
    let mut with_bom = "\u{feff}".as_bytes().to_vec();
    with_bom.extend_from_slice(&plain);
    let (a, b) = (parse(&plain).unwrap(), parse(&with_bom).unwrap());
    assert_eq!(a.families, b.families);
    assert_ne!(a.revision, b.revision);
}

#[test]
fn catalog_is_none_for_unknown_or_length_less_families_and_for_wrong_case() {
    let inv = parse(&csv(&[
        ("1", "SDI 10'", "1"),
        ("2", "XLR3 sans longueur", "1"),
    ]))
    .unwrap();
    assert!(inv.catalog("SDI").is_some());
    assert!(inv.catalog("XLR3").is_none()); // only a no-length product
    assert!(inv.catalog("sdi").is_none()); // family names are case-sensitive
    assert!(inv.catalog("Nope").is_none());
}

#[test]
fn catalog_lengths_are_distinct_ascending_and_owned_free() {
    let inv = parse(&csv(&[
        ("1", "SDI 50'", "9"),
        ("2", "SDI 10'", "0"),
        ("3", "SDI 50' @ box", "4"),
    ]))
    .unwrap();
    let cat = inv.catalog("SDI").unwrap();
    assert_eq!(cat.revision, format!("{}/SDI", inv.revision));
    let um: Vec<i64> = cat.lengths.iter().map(|l| l.um()).collect();
    assert_eq!(um, vec![10 * FT, 50 * FT]);
}

// --- Diff ---

#[test]
fn same_lengths_with_different_owned_is_an_empty_diff() {
    let a = parse(&csv(&[("1", "SDI 10'", "1")])).unwrap();
    let b = parse(&csv(&[("1", "SDI 10'", "99")])).unwrap();
    assert_ne!(a.revision, b.revision);
    let d = diff(Some(&a), &b);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].change, Change::Unchanged);
    assert!(is_empty_diff(&d));
}

#[test]
fn diff_with_added_and_removed_lengths_is_changed_and_ascending() {
    let old = parse(&csv(&[
        ("1", "XLR3 10'", "1"),
        ("2", "XLR3 25'", "1"),
        ("3", "XLR3 100'", "1"),
    ]))
    .unwrap();
    let new = parse(&csv(&[
        ("1", "XLR3 25'", "1"),
        ("2", "XLR3 75'", "1"),
        ("3", "XLR3 5'", "1"),
    ]))
    .unwrap();
    let d = diff(Some(&old), &new);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].change, Change::Changed);
    assert_eq!(d[0].added, vec![5 * FT, 75 * FT]);
    assert_eq!(d[0].removed, vec![10 * FT, 100 * FT]);
    assert!(!is_empty_diff(&d));
}

#[test]
fn diff_orders_new_families_by_table_then_removed_ones_in_applied_order() {
    let old = parse(&csv(&[("1", "UG 25'", "1"), ("2", "HDMI 10'", "1")])).unwrap();
    let new = parse(&csv(&[("1", "XLR3 25'", "1"), ("2", "SDI 10'", "1")])).unwrap();
    let d = diff(Some(&old), &new);
    let got: Vec<(&str, Change)> = d.iter().map(|f| (f.name, f.change)).collect();
    // New: SDI (table 1), XLR3 (7). Removed, applied order: HDMI (4), UG (18).
    assert_eq!(
        got,
        vec![
            ("SDI", Change::New),
            ("XLR3", Change::New),
            ("HDMI", Change::Removed),
            ("UG (Edison)", Change::Removed),
        ]
    );
    assert_eq!(d[2].removed, vec![10 * FT]);
    assert!(d[2].added.is_empty());
}

#[test]
fn empty_diffs() {
    let empty = parse(format!("{HEADER}\n").as_bytes()).unwrap();
    assert!(diff(None, &empty).is_empty());
    assert!(is_empty_diff(&diff(None, &empty)));
    assert!(is_empty_diff(&[]));
    let some = parse(&csv(&[("1", "SDI 10'", "1")])).unwrap();
    // Removing everything is not an empty diff.
    assert!(!is_empty_diff(&diff(Some(&some), &empty)));
    // A first import with families is not an empty diff.
    assert!(!is_empty_diff(&diff(None, &some)));
}

#[test]
fn every_feet_and_inches_spelling_gets_no_length_but_plain_feet_still_do() {
    for name in [
        "XLR3 25'6\"",
        "XLR3 25' 6\"",
        "XLR3 25'-6\"",
        "XLR3 25' 6 1/2\"",
        "XLR3 25'6.5\"",
        "XLR3 25' 6''",
        "XLR3 25'6\u{201d}",
        "XLR3 25'6\u{2033}",
        "XLR3 25' 1/2\"",
    ] {
        let inv = one(name);
        assert!(inv.family("XLR3").is_none(), "{name:?} must have no length");
        assert_eq!(inv.no_length.len(), 1, "{name:?}");
    }
    // Plain feet, even with other digits after them, are unchanged.
    for (name, ft) in [
        ("XLR3 25' noir", 25),
        ("XLR3 25' 3G", 25),
        ("XLR3 25'", 25),
        ("XLR3 50' 12/3", 50),
    ] {
        assert_eq!(lens(&one(name), "XLR3"), vec![ft * FT], "{name:?}");
    }
}
