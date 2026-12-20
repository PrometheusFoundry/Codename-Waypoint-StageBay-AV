//! Edge cases of the pull sheet reconciliation (spec §9): every finding
//! code, quantity parsing, type matching, duplicate keys, links many to
//! many and finding order. SYNTHETIC data only, built inline.
//!
//! Reconciliation compares counts, endpoints and cable types. It holds no
//! length tolerance: a sheet length is kept as evidence only and never
//! compared (see `a_sheet_length_never_produces_a_finding`).

use cablepath_app_core::reconcile::{RouteFacts, reconcile};
use cablepath_app_dto::ReconFindingDto;
use cablepath_project_store::{PlannedRecord, SheetLinkRecord};

fn line(id: &str, from: &str, to: &str, ty: &str, qty: &str) -> PlannedRecord {
    PlannedRecord {
        cable_id: id.into(),
        from: from.into(),
        to: to.into(),
        cable_type: ty.into(),
        quantity_raw: qty.into(),
        sheet_row: 2,
        ..Default::default()
    }
}

fn route(id: &str, ty: Option<&str>) -> RouteFacts {
    RouteFacts {
        route_id: id.into(),
        traced: true,
        cable_type: ty.map(str::to_string),
        catalog_missing: false,
    }
}

fn link(item: &str, route: &str) -> SheetLinkRecord {
    SheetLinkRecord {
        cable_id: item.into(),
        route_id: route.into(),
    }
}

fn codes(f: &[ReconFindingDto]) -> Vec<&str> {
    f.iter().map(|f| f.code.as_str()).collect()
}

fn only(f: Vec<ReconFindingDto>) -> ReconFindingDto {
    assert_eq!(f.len(), 1, "{f:?}");
    f.into_iter().next().unwrap()
}

/// One line with quantity `qty` linked to `n` routes `R0..Rn`, all with the
/// sheet's type so that only the quantity can be reported.
fn qty_case(qty: &str, n: usize) -> Vec<ReconFindingDto> {
    let planned = [line("A", "FOH", "STG", "XLR", qty)];
    let routes: Vec<RouteFacts> = (0..n)
        .map(|i| route(&format!("R{i}"), Some("XLR")))
        .collect();
    let links: Vec<SheetLinkRecord> = (0..n).map(|i| link("A", &format!("R{i}"))).collect();
    reconcile(&planned, &routes, &links, true)
}

// ------------------------------------------------------------- baseline

#[test]
fn nothing_in_nothing_out() {
    assert!(reconcile(&[], &[], &[], true).is_empty());
    assert!(reconcile(&[], &[], &[], false).is_empty());
}

#[test]
fn a_fully_matching_line_has_no_finding() {
    let planned = [line("A", "FOH", "STG", "XLR", "1")];
    let f = reconcile(
        &planned,
        &[route("R1", Some("XLR"))],
        &[link("A", "R1")],
        true,
    );
    assert!(f.is_empty(), "{f:?}");
}

#[test]
fn a_sheet_length_never_produces_a_finding() {
    // No length tolerance exists: whatever the sheet length says, with a
    // matching route there is nothing to report.
    for raw in ["", "0", "-5", "12'-6\"", "3,5 m", "TBD", "999999"] {
        let mut p = line("A", "FOH", "STG", "XLR", "");
        p.length_raw = raw.into();
        let f = reconcile(&[p], &[route("R1", Some("XLR"))], &[link("A", "R1")], true);
        assert!(f.is_empty(), "length {raw:?}: {f:?}");
    }
}

// ------------------------------------------------------------- quantity

#[test]
fn quantity_equal_to_the_linked_route_count_is_clean() {
    for (qty, n) in [
        ("1", 1),
        ("2", 2),
        ("3", 3),
        (" 2 ", 2),
        ("02", 2),
        ("+2", 2),
    ] {
        assert!(qty_case(qty, n).is_empty(), "qty {qty:?} routes {n}");
    }
}

#[test]
fn a_blank_quantity_is_not_checked() {
    assert!(qty_case("", 3).is_empty());
    assert!(qty_case("   ", 0).len() == 1); // only SHEET_ITEM_NO_ROUTE
    assert_eq!(codes(&qty_case("   ", 0)), ["SHEET_ITEM_NO_ROUTE"]);
}

#[test]
fn quantity_off_by_one_either_way_is_a_mismatch_with_both_counts() {
    // Sheet 3, two routes linked.
    let f = only(qty_case("3", 2));
    assert_eq!(f.code, "QUANTITY_MISMATCH");
    assert_eq!(f.cable_id.as_deref(), Some("A"));
    assert_eq!(f.route_ids, ["R0", "R1"]);
    assert_eq!(
        f.message,
        "A : quantité 3 sur la feuille, 2 parcours lié(s)"
    );
    // Sheet 1, two routes linked.
    let f = only(qty_case("1", 2));
    assert_eq!(f.code, "QUANTITY_MISMATCH");
    assert_eq!(
        f.message,
        "A : quantité 1 sur la feuille, 2 parcours lié(s)"
    );
}

#[test]
fn quantity_zero_with_a_route_is_a_mismatch_and_without_a_route_is_not() {
    let f = only(qty_case("0", 1));
    assert_eq!(f.code, "QUANTITY_MISMATCH");
    assert_eq!(
        f.message,
        "A : quantité 0 sur la feuille, 1 parcours lié(s)"
    );
    // No route: only "no route"; the count is not compared to zero routes.
    assert_eq!(codes(&qty_case("0", 0)), ["SHEET_ITEM_NO_ROUTE"]);
    assert_eq!(codes(&qty_case("5", 0)), ["SHEET_ITEM_NO_ROUTE"]);
}

#[test]
fn unreadable_quantities_are_reported_with_the_text_and_not_guessed() {
    for bad in [
        "-1",
        "-0",
        "2x",
        "x2",
        "2.5",
        "2,5",
        "1 000",
        "deux",
        "1e2",
        "4294967296",
        "٣",
    ] {
        let f = qty_case(bad, 1);
        let f = only(f);
        assert_eq!(f.code, "QUANTITY_UNREADABLE", "qty {bad:?}");
        assert!(f.message.contains(&format!("« {bad} »")), "{}", f.message);
    }
}

#[test]
fn unreadable_quantity_is_reported_even_without_routes() {
    assert_eq!(
        codes(&qty_case("2x", 0)),
        ["SHEET_ITEM_NO_ROUTE", "QUANTITY_UNREADABLE"]
    );
}

#[test]
fn largest_u32_quantity_parses_and_mismatches() {
    let f = only(qty_case("4294967295", 1));
    assert_eq!(f.code, "QUANTITY_MISMATCH");
    assert_eq!(
        f.message,
        "A : quantité 4294967295 sur la feuille, 1 parcours lié(s)"
    );
}

// ----------------------------------------------------- cable type checks

fn type_case(sheet: &str, route_type: Option<&str>, traced: bool) -> Vec<ReconFindingDto> {
    let planned = [line("A", "FOH", "STG", sheet, "")];
    let mut r = route("R1", route_type);
    r.traced = traced;
    reconcile(&planned, &[r], &[link("A", "R1")], true)
}

#[test]
fn type_match_ignores_case_and_surrounding_spaces_only() {
    assert!(type_case("xlr", Some("XLR"), true).is_empty());
    assert!(type_case("  XLR  ", Some("xlr"), true).is_empty());
    assert!(type_case("Cat6a", Some("CAT6A"), true).is_empty());
    // Inner spacing and accents are not folded: reported as a mismatch.
    assert_eq!(
        codes(&type_case("Cat 6a", Some("Cat6a"), true)),
        ["CABLE_TYPE_MISMATCH"]
    );
    assert_eq!(
        codes(&type_case("Câble", Some("Cable"), true)),
        ["CABLE_TYPE_MISMATCH"]
    );
}

#[test]
fn type_mismatch_names_both_types_and_the_route() {
    let f = only(type_case("SDI", Some("XLR"), true));
    assert_eq!(f.code, "CABLE_TYPE_MISMATCH");
    assert_eq!(f.cable_id.as_deref(), Some("A"));
    assert_eq!(f.route_ids, ["R1"]);
    assert_eq!(
        f.message,
        "R1 : type « SDI » sur la feuille, « XLR » sur le parcours"
    );
}

#[test]
fn type_is_not_compared_when_blank_untraced_or_unassigned() {
    // Blank on the sheet.
    assert!(type_case("", Some("XLR"), true).is_empty());
    assert!(type_case("   ", Some("XLR"), true).is_empty());
    // Route saved but not restored on the drawing.
    assert!(type_case("SDI", Some("XLR"), false).is_empty());
    // Route without a type: reported as unresolved, not as a mismatch.
    assert_eq!(
        codes(&type_case("SDI", None, true)),
        ["UNRESOLVED_ASSIGNMENT"]
    );
}

#[test]
fn only_the_routes_of_the_wrong_type_are_reported() {
    let planned = [line("A", "FOH", "STG", "XLR", "3")];
    let routes = [
        route("R1", Some("XLR")),
        route("R2", Some("SDI")),
        route("R3", Some("CAT6")),
    ];
    let links = [link("A", "R1"), link("A", "R2"), link("A", "R3")];
    let f = reconcile(&planned, &routes, &links, true);
    assert_eq!(codes(&f), ["CABLE_TYPE_MISMATCH", "CABLE_TYPE_MISMATCH"]);
    assert_eq!(f[0].route_ids, ["R2"]);
    assert_eq!(f[1].route_ids, ["R3"]);
}

// ------------------------------------------------- missing endpoint codes

#[test]
fn missing_endpoint_variants_and_whitespace_only_cells() {
    let planned = [
        line("A", "", "STG", "", ""),
        line("B", "FOH", "", "", ""),
        line("C", "", "", "", ""),
        line("D", "   ", "STG", "", ""),
    ];
    let f = reconcile(&planned, &[], &[], false);
    let missing: Vec<(&str, &str)> = f
        .iter()
        .filter(|f| f.code == "MISSING_ENDPOINT")
        .map(|f| (f.cable_id.as_deref().unwrap(), f.message.as_str()))
        .collect();
    assert_eq!(
        missing,
        [
            ("A", "A : origine manquante sur la feuille (ligne 2)"),
            ("B", "B : destination manquante sur la feuille (ligne 2)"),
            (
                "C",
                "C : origine et destination manquantes sur la feuille (ligne 2)"
            ),
            ("D", "D : origine manquante sur la feuille (ligne 2)"),
        ]
    );
}

// ------------------------------------------------------------ duplicates

#[test]
fn duplicate_record_needs_same_endpoints_type_and_description() {
    let mut a = line("A", "FOH", "STG", "XLR", "");
    a.description = "Micro".into();
    let mut b = line("B", "FOH", "STG", "XLR", "");
    b.description = "Micro".into();
    let mut c = line("C", "FOH", "STG", "XLR", "");
    c.description = "Retour".into(); // another description: not a duplicate
    let mut d = line("D", "FOH", "STG", "SDI", ""); // another type
    d.description = "Micro".into();
    let f = reconcile(&[a, b, c, d], &[], &[], false);
    let dups: Vec<&ReconFindingDto> = f.iter().filter(|f| f.code == "DUPLICATE_RECORD").collect();
    assert_eq!(dups.len(), 1);
    assert_eq!(dups[0].cable_id.as_deref(), Some("B"));
    assert_eq!(
        dups[0].message,
        "B : même origine, destination, type et description que A (doublon possible)"
    );
}

#[test]
fn duplicate_key_ignores_case_and_runs_of_spaces_and_cites_the_first() {
    let planned = [
        line("A", "Rack  01", "Scène", "XLR", ""),
        line("B", " rack 01", "SCÈNE ", "xlr", ""),
        line("C", "RACK 01", "scène", "XLR", ""),
    ];
    let f = reconcile(&planned, &[], &[], false);
    let dups: Vec<(&str, &str)> = f
        .iter()
        .filter(|f| f.code == "DUPLICATE_RECORD")
        .map(|f| (f.cable_id.as_deref().unwrap(), f.message.as_str()))
        .collect();
    assert_eq!(dups.len(), 2);
    assert!(dups[0].1.contains("que A"), "{}", dups[0].1);
    // The third copy is compared to the first, not the second.
    assert!(dups[1].1.contains("que A"), "{}", dups[1].1);
}

#[test]
fn accents_are_not_folded_in_the_duplicate_key() {
    let planned = [
        line("A", "FOH", "Scene", "XLR", ""),
        line("B", "FOH", "Scène", "XLR", ""),
    ];
    let f = reconcile(&planned, &[], &[], false);
    assert!(f.iter().all(|f| f.code != "DUPLICATE_RECORD"), "{f:?}");
}

#[test]
fn a_line_with_a_missing_endpoint_is_never_a_duplicate() {
    let planned = [
        line("A", "FOH", "", "XLR", ""),
        line("B", "FOH", "", "XLR", ""),
    ];
    let f = reconcile(&planned, &[], &[], false);
    assert!(f.iter().all(|f| f.code != "DUPLICATE_RECORD"), "{f:?}");
    assert_eq!(f.iter().filter(|f| f.code == "MISSING_ENDPOINT").count(), 2);
}

// ----------------------------------------------- routes and unresolved

#[test]
fn route_without_sheet_line_depends_on_a_sheet_being_applied() {
    let routes = [route("R1", Some("XLR"))];
    assert!(reconcile(&[], &routes, &[], false).is_empty());
    let f = only(reconcile(&[], &routes, &[], true));
    assert_eq!(f.code, "ROUTE_NO_SHEET_REF");
    assert_eq!(f.cable_id, None);
    assert_eq!(f.route_ids, ["R1"]);
    assert_eq!(
        f.message,
        "R1 : parcours sans ligne dans la feuille de tirage"
    );
}

#[test]
fn a_link_to_an_item_that_left_the_sheet_is_named_in_the_finding() {
    let planned = [line("A", "FOH", "STG", "XLR", "")];
    let routes = [route("R1", Some("XLR"))];
    let links = [link("GONE", "R1"), link("GONE2", "R1")];
    let f = reconcile(&planned, &routes, &links, true);
    assert_eq!(codes(&f), ["SHEET_ITEM_NO_ROUTE", "ROUTE_NO_SHEET_REF"]);
    assert_eq!(
        f[1].message,
        "R1 : parcours sans ligne dans la feuille de tirage (lié à GONE, GONE2, absent de la feuille)"
    );
}

#[test]
fn a_link_naming_an_unknown_route_is_ignored() {
    let planned = [line("A", "FOH", "STG", "XLR", "")];
    let f = reconcile(&planned, &[], &[link("A", "NOPE")], true);
    assert_eq!(codes(&f), ["SHEET_ITEM_NO_ROUTE"]);
}

#[test]
fn unresolved_assignment_cases_and_which_item_is_named() {
    let planned = [
        line("A", "FOH", "STG", "XLR", ""),
        line("B", "FOH", "PJ", "XLR", ""),
    ];
    let mut no_catalog = route("R2", Some("XLR"));
    no_catalog.catalog_missing = true;
    let mut untraced = route("R3", None);
    untraced.traced = false;
    let routes = [route("R1", None), no_catalog, untraced];
    let links = [
        link("A", "R1"),
        link("B", "R2"),
        link("B", "R1"),
        link("A", "R3"),
    ];
    let f = reconcile(&planned, &routes, &links, true);
    let unresolved: Vec<(&str, Option<&str>, &str)> = f
        .iter()
        .filter(|f| f.code == "UNRESOLVED_ASSIGNMENT")
        .map(|f| {
            (
                f.route_ids[0].as_str(),
                f.cable_id.as_deref(),
                f.message.as_str(),
            )
        })
        .collect();
    // R1 serves A then B in sheet order: the first item (A) is named.
    // R2 has a type but no stock catalog. R3 is not traced: not reported.
    assert_eq!(
        unresolved,
        [
            ("R1", Some("A"), "R1 : aucun type de câble choisi"),
            (
                "R2",
                Some("B"),
                "R2 : type « XLR » sans longueurs standard (bibliothèque ou inventaire)"
            ),
        ]
    );
}

#[test]
fn unresolved_route_with_no_item_has_no_cable_id() {
    let f = only(reconcile(&[], &[route("R1", None)], &[], false));
    assert_eq!(f.code, "UNRESOLVED_ASSIGNMENT");
    assert_eq!(f.cable_id, None);
}

// -------------------------------------------------------- many to many

#[test]
fn one_route_serving_two_items_counts_once_for_each() {
    let planned = [
        line("A", "FOH", "STG", "XLR", "1"),
        line("B", "FOH", "STG2", "XLR", "1"),
    ];
    let routes = [route("R1", Some("XLR"))];
    let links = [link("A", "R1"), link("B", "R1")];
    assert!(reconcile(&planned, &routes, &links, true).is_empty());
}

#[test]
fn one_item_with_two_routes_and_quantity_two_is_clean_but_one_is_a_mismatch() {
    assert!(qty_case("2", 2).is_empty());
    assert_eq!(codes(&qty_case("1", 2)), ["QUANTITY_MISMATCH"]);
}

// --------------------------------------------------------------- ordering

#[test]
fn findings_come_in_sheet_order_then_route_order_and_code_order_per_line() {
    // Line A: no endpoint, duplicate of nothing, no route, bad quantity.
    // Line B: complete and linked, wrong type. Then routes: R9 has no line.
    let planned = [
        line("A", "", "STG", "XLR", "2x"),
        line("B", "FOH", "STG", "SDI", "1"),
    ];
    let routes = [route("R1", Some("XLR")), route("R9", Some("XLR"))];
    let links = [link("B", "R1")];
    let f = reconcile(&planned, &routes, &links, true);
    assert_eq!(
        codes(&f),
        [
            "MISSING_ENDPOINT",
            "SHEET_ITEM_NO_ROUTE",
            "QUANTITY_UNREADABLE",
            "CABLE_TYPE_MISMATCH",
            "ROUTE_NO_SHEET_REF",
        ]
    );
    assert_eq!(f[4].route_ids, ["R9"]);
}

#[test]
fn reconcile_is_repeatable() {
    let planned = [
        line("A", "", "STG", "XLR", "2x"),
        line("B", "FOH", "STG", "SDI", "0"),
    ];
    let routes = [route("R1", Some("XLR")), route("R9", None)];
    let links = [link("B", "R1")];
    let a = reconcile(&planned, &routes, &links, true);
    let b = reconcile(&planned, &routes, &links, true);
    assert_eq!(a, b);
}

// ----------------------------------------------------- hostile cell text

#[test]
fn injection_looking_text_in_cells_is_only_text_in_messages() {
    let evil = "=cmd|' /C calc'!A0";
    let planned = [line(evil, "FOH", "STG", "<script>", evil)];
    let routes = [route("R1", Some("XLR"))];
    let f = reconcile(&planned, &routes, &[link(evil, "R1")], true);
    assert_eq!(codes(&f), ["QUANTITY_UNREADABLE", "CABLE_TYPE_MISMATCH"]);
    assert_eq!(f[0].cable_id.as_deref(), Some(evil));
    assert!(f[1].message.contains("« <script> »"));
}
