//! Unit-level coverage of the cable library (spec §8) that the session
//! tests do not reach: text parsing of standard lengths, colour checks,
//! revision bookkeeping, name uniqueness and the all-or-nothing file merge.
//! Every expected value is hand-calculated (1 ft = 304 800 µm). Synthetic.

use cablepath_app_core::library::{
    CableLibrary, ImportChange, ImportRow, assignable, catalog, checked_lengths, normalize_color,
    parse_lengths,
};
use cablepath_app_dto::CableTypeInputDto;
use cablepath_domain::measure::MeasurementSettings;
use cablepath_project_store::StockSource;

const FT: i64 = 304_800;
const M: i64 = 1_000_000;

fn input(name: &str, lengths: &str) -> CableTypeInputDto {
    CableTypeInputDto {
        name: name.into(),
        default_quantity: 1,
        stock: "own".into(),
        lengths: lengths.into(),
        ..Default::default()
    }
}

fn row(line: u32, name: &str, lengths: &str) -> ImportRow {
    ImportRow {
        line,
        input: input(name, lengths),
        ..Default::default()
    }
}

fn imperial() -> MeasurementSettings {
    MeasurementSettings::IMPERIAL
}

fn metric() -> MeasurementSettings {
    MeasurementSettings::METRIC
}

// ------------------------------------------------------------- colours

#[test]
fn colours_are_normalised_or_refused() {
    assert_eq!(normalize_color("#22C3EE").as_deref(), Some("#22c3ee"));
    assert_eq!(normalize_color("  #AbCdEf ").as_deref(), Some("#abcdef"));
    for bad in [
        "",
        "22c3ee",
        "#22c3e",
        "#22c3eee",
        "#22c3eg",
        "#22c3e é",
        "red",
    ] {
        assert_eq!(normalize_color(bad), None, "{bad:?}");
    }
}

// ------------------------------------------------------ length parsing

#[test]
fn lengths_are_sorted_deduplicated_and_exact() {
    // Bare numbers take the project's input unit (feet); semicolons and
    // line breaks both separate; 25 ft typed twice, once in inches.
    let got = parse_lengths("50; 25 ft\n300 in;25;\n", &imperial()).unwrap();
    assert_eq!(got, vec![25 * FT, 50 * FT]);
}

#[test]
fn a_comma_is_a_decimal_point_not_a_separator() {
    assert_eq!(
        parse_lengths("7,5 m; 3 m", &metric()).unwrap(),
        vec![3 * M, 7_500_000]
    );
}

#[test]
fn blank_text_yields_no_lengths() {
    assert_eq!(parse_lengths("", &imperial()).unwrap(), Vec::<i64>::new());
    assert_eq!(
        parse_lengths(" ;\n ; ", &imperial()).unwrap(),
        Vec::<i64>::new()
    );
}

#[test]
fn zero_and_inexact_lengths_are_refused_never_rounded() {
    assert!(parse_lengths("0 m", &metric()).is_err());
    // 1/32 in = 793.75 µm is not a whole number of micrometres.
    let e = parse_lengths("25 ft; 1/32 in", &imperial()).unwrap_err();
    assert!(e.to_string().contains("1/32 in"), "{e}");
    // One bad entry refuses the whole text.
    assert!(parse_lengths("25 ft; banana", &imperial()).is_err());
}

#[test]
fn checked_lengths_bounds() {
    assert_eq!(checked_lengths(&[3, 1, 3, 2]).unwrap(), vec![1, 2, 3]);
    assert_eq!(checked_lengths(&[]).unwrap(), Vec::<i64>::new());
    assert!(checked_lengths(&[10, 0]).is_err());
    assert!(checked_lengths(&[-5]).is_err());
    assert!(checked_lengths(&[(1_i64 << 53) + 1]).is_err());
    assert_eq!(checked_lengths(&[1_i64 << 53]).unwrap(), vec![1_i64 << 53]);
}

// ------------------------------------------------------- create / edit

#[test]
fn ids_are_sequential_and_never_reused() {
    let mut lib = CableLibrary::new();
    assert_eq!(lib.next_number(), 1);
    let a = lib.create(&input("A", "10 ft"), &imperial()).unwrap();
    let b = lib.create(&input("B", "10 ft"), &imperial()).unwrap();
    assert_eq!((a.as_str(), b.as_str()), ("CT-001", "CT-002"));
    // A refused create does not use a number.
    assert!(lib.create(&input("a", "10 ft"), &imperial()).is_err());
    assert_eq!(lib.next_number(), 3);
    // `restore` never starts below 1, and resumes where it was saved.
    assert_eq!(CableLibrary::restore(vec![], 0).next_number(), 1);
    assert_eq!(
        CableLibrary::restore(lib.types().to_vec(), 7).next_number(),
        7
    );
}

#[test]
fn input_validation() {
    let mut lib = CableLibrary::new();
    let s = imperial();
    let mut bad = input("", "10 ft");
    assert!(lib.create(&bad, &s).is_err(), "name required");
    bad = input("   ", "10 ft");
    assert!(lib.create(&bad, &s).is_err(), "blank name");
    bad = input(&"x".repeat(61), "10 ft");
    assert!(lib.create(&bad, &s).is_err(), "name too long");
    assert!(lib.create(&input(&"x".repeat(60), "10 ft"), &s).is_ok());
    assert!(
        lib.create(&input("NoLen", ""), &s).is_err(),
        "own needs lengths"
    );
    let mut q = input("Q", "10 ft");
    q.default_quantity = 0;
    assert!(lib.create(&q, &s).is_err());
    q.default_quantity = 1000;
    assert!(lib.create(&q, &s).is_err());
    q.default_quantity = 999;
    assert!(lib.create(&q, &s).is_ok());
    let mut c = input("C", "10 ft");
    c.color = "cyan".into();
    assert!(lib.create(&c, &s).is_err());
    c.color = "  ".into();
    let id = lib.create(&c, &s).unwrap();
    assert_eq!(
        lib.types().iter().find(|t| t.type_id == id).unwrap().color,
        "#22d3ee"
    );
    let mut s2 = input("S", "10 ft");
    s2.stock = "magic".into();
    assert!(lib.create(&s2, &s).is_err());
    let mut long = input("L", "10 ft");
    long.description = "d".repeat(201);
    assert!(lib.create(&long, &s).is_err());
}

#[test]
fn an_inventory_type_keeps_no_lengths_of_its_own() {
    let mut lib = CableLibrary::new();
    let mut i = input("Ethernet", "99 ft");
    i.stock = "inventory".into();
    let id = lib.create(&i, &imperial()).unwrap();
    let t = lib.types().iter().find(|t| t.type_id == id).unwrap();
    assert_eq!(t.stock, StockSource::Inventory);
    assert!(t.lengths_um.is_empty(), "typed text is ignored, not stored");
    // With no inventory applied there is no catalog: the route stays
    // unresolved instead of falling back to invented lengths.
    assert!(catalog(lib.types(), None, "Ethernet").is_none());
}

#[test]
fn update_bumps_the_revision_and_keeps_the_id_and_archive_state() {
    let mut lib = CableLibrary::new();
    let s = imperial();
    let id = lib.create(&input("XLR", "10 ft"), &s).unwrap();
    lib.set_archived(&id, true).unwrap();
    let old = lib
        .update(&id, &input("XLR 3", "10 ft; 25 ft"), &s)
        .unwrap();
    assert_eq!(old, "XLR");
    let t = lib.types()[0].clone();
    assert_eq!((t.type_id.as_str(), t.name.as_str()), ("CT-001", "XLR 3"));
    assert!(t.archived, "an edit never un-archives");
    assert_eq!(t.revision, 3, "create=1, archive=2, edit=3");
    assert_eq!(t.lengths_um, vec![10 * FT, 25 * FT]);
    // The catalog revision names the type and revision exactly.
    let cat = catalog(lib.types(), None, "xlr 3").unwrap();
    assert_eq!(cat.revision, "LIB-CT-001-r3");
}

#[test]
fn a_refused_update_changes_nothing() {
    let mut lib = CableLibrary::new();
    let s = imperial();
    let a = lib.create(&input("A", "10 ft"), &s).unwrap();
    lib.create(&input("B", "10 ft"), &s).unwrap();
    let before = lib.types().to_vec();
    assert!(
        lib.update(&a, &input("b", "10 ft"), &s).is_err(),
        "name taken"
    );
    assert!(lib.update(&a, &input("A", "oops"), &s).is_err());
    assert!(lib.update("CT-099", &input("Z", "1 ft"), &s).is_err());
    assert_eq!(lib.types(), before.as_slice());
    // Keeping its own name is not a clash.
    assert!(lib.update(&a, &input("A", "12 ft"), &s).is_ok());
}

#[test]
fn archiving_bumps_the_revision_only_when_the_state_changes() {
    let mut lib = CableLibrary::new();
    let id = lib.create(&input("A", "10 ft"), &imperial()).unwrap();
    lib.set_archived(&id, false).unwrap();
    assert_eq!(lib.types()[0].revision, 1);
    lib.set_archived(&id, true).unwrap();
    lib.set_archived(&id, true).unwrap();
    assert_eq!(lib.types()[0].revision, 2);
    lib.set_archived(&id, false).unwrap();
    assert_eq!(lib.types()[0].revision, 3);
    assert!(lib.set_archived("CT-404", true).is_err());
}

#[test]
fn archived_types_calculate_but_are_not_assignable() {
    let mut lib = CableLibrary::new();
    let id = lib.create(&input("XLR", "10 ft"), &imperial()).unwrap();
    assert_eq!(
        assignable(lib.types(), None, " xlr ").as_deref(),
        Some("XLR")
    );
    lib.set_archived(&id, true).unwrap();
    assert_eq!(assignable(lib.types(), None, "XLR"), None);
    assert!(
        catalog(lib.types(), None, "XLR").is_some(),
        "still calculated"
    );
    assert_eq!(assignable(lib.types(), None, "Unknown"), None);
}

#[test]
fn duplicates_take_the_first_free_copy_name() {
    let mut lib = CableLibrary::new();
    let id = lib.create(&input("XLR", "10 ft"), &imperial()).unwrap();
    let c1 = lib.duplicate(&id).unwrap();
    let c2 = lib.duplicate(&id).unwrap();
    let names: Vec<&str> = lib.types().iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["XLR", "XLR (copie)", "XLR (copie 2)"]);
    assert_eq!((c1.as_str(), c2.as_str()), ("CT-002", "CT-003"));
    assert_eq!(lib.types()[1].revision, 1);
    assert!(lib.duplicate("CT-404").is_err());
}

// ----------------------------------------------------------- file merge

#[test]
fn import_adds_updates_and_leaves_identical_rows_alone() {
    let mut lib = CableLibrary::new();
    let s = imperial();
    lib.create(&input("XLR", "10 ft"), &s).unwrap();
    lib.create(&input("Cat6", "25 ft"), &s).unwrap();
    let out = lib
        .import(
            &[
                row(2, "xlr", "10 ft"), // same lengths, new case of the name
                row(3, "Cat6", "25 ft; 50 ft"),
                row(4, "HDMI", "15 ft"),
            ],
            &s,
        )
        .unwrap();
    let kinds: Vec<_> = out.iter().map(|o| o.change).collect();
    // The name differs only by case: that is a change of the name field.
    assert_eq!(
        kinds,
        [
            ImportChange::Changed,
            ImportChange::Changed,
            ImportChange::Added
        ]
    );
    assert_eq!(out[0].fields, ["nom"]);
    assert_eq!(out[1].fields, ["longueurs"]);
    assert_eq!(out[2].type_id, "CT-003");
    let again = lib.import(&[row(2, "Cat6", "25 ft; 50 ft")], &s).unwrap();
    assert_eq!(again[0].change, ImportChange::Unchanged);
    // Unchanged rows do not bump the revision.
    assert_eq!(lib.types()[1].revision, 2);
}

#[test]
fn import_never_deletes_types_absent_from_the_file() {
    let mut lib = CableLibrary::new();
    let s = imperial();
    lib.create(&input("XLR", "10 ft"), &s).unwrap();
    lib.import(&[row(2, "HDMI", "15 ft")], &s).unwrap();
    assert_eq!(lib.types().len(), 2);
}

#[test]
fn import_is_all_or_nothing_and_reports_every_bad_line() {
    let mut lib = CableLibrary::new();
    let s = imperial();
    lib.create(&input("XLR", "10 ft"), &s).unwrap();
    let before = (lib.types().to_vec(), lib.next_number());
    let errs = lib
        .import(
            &[
                row(2, "Good", "10 ft"),
                row(3, "Bad", "nonsense"),
                row(4, "good", "10 ft"),
                row(5, "", "10 ft"),
            ],
            &s,
        )
        .unwrap_err();
    assert_eq!(errs.len(), 3, "{errs:?}");
    assert!(errs[0].starts_with("ligne 3 :"), "{errs:?}");
    assert!(
        errs[1].starts_with("ligne 4 :") && errs[1].contains("ligne 2"),
        "{errs:?}"
    );
    assert!(errs[2].starts_with("ligne 5 :"), "{errs:?}");
    assert_eq!(
        (lib.types().to_vec(), lib.next_number()),
        before,
        "unchanged"
    );
}

#[test]
fn import_takes_exact_micrometre_lengths_and_the_archive_flag() {
    let mut lib = CableLibrary::new();
    let s = imperial();
    let mut r = row(2, "Fibre", "");
    r.lengths_um = Some(vec![500_000, 100_000, 100_000]);
    r.archived = Some(true);
    lib.import(&[r], &s).unwrap();
    let t = &lib.types()[0];
    assert_eq!(t.lengths_um, vec![100_000, 500_000]);
    assert!(t.archived);
    // `None` keeps an existing type's state.
    let mut keep = row(2, "Fibre", "");
    keep.lengths_um = Some(vec![100_000, 500_000]);
    let out = lib.import(&[keep], &s).unwrap();
    assert_eq!(out[0].change, ImportChange::Unchanged);
    assert!(lib.types()[0].archived);
    // Zero is refused in an exact column too.
    let mut zero = row(9, "Z", "");
    zero.lengths_um = Some(vec![0]);
    assert!(lib.import(&[zero], &s).is_err());
}

#[test]
fn accented_names_are_one_name_in_the_form_and_in_a_file() {
    // French names: « Câble Équilibré » and « câble équilibré » are one
    // type, whichever way they are entered (regression: the form folded
    // ASCII only while the file merge folded every script).
    let s = imperial();
    let mut lib = CableLibrary::new();
    lib.create(&input("Câble Équilibré", "10 ft"), &s).unwrap();
    assert!(lib.create(&input("câble équilibré", "10 ft"), &s).is_err());
    assert!(lib.find(" CÂBLE ÉQUILIBRÉ ").is_some());
    assert_eq!(lib.types().len(), 1);

    let mut file_lib = CableLibrary::new();
    let errs = file_lib
        .import(
            &[
                row(2, "Câble Équilibré", "10 ft"),
                row(3, "câble équilibré", "10 ft"),
            ],
            &s,
        )
        .unwrap_err();
    assert!(errs[0].contains("ligne 2"), "{errs:?}");

    // A later file row finds the existing type instead of adding a twin.
    let out = lib.import(&[row(2, "ÉQUILIBRÉ", "10 ft")], &s).unwrap();
    assert_eq!(out[0].change, ImportChange::Added, "different name");
    let out = lib
        .import(&[row(2, "câble équilibré", "10 ft")], &s)
        .unwrap();
    assert_eq!(out[0].change, ImportChange::Changed);
    assert_eq!(out[0].fields, ["nom"]);
    assert_eq!(lib.types().len(), 2);
}

#[test]
fn names_match_ignores_case_and_edges_in_every_script() {
    use cablepath_app_core::library::names_match;
    assert!(names_match("  XLR ", "xlr"));
    assert!(names_match("Étiré", "étiré"));
    assert!(!names_match("XLR", "XLR 3"));
    assert!(!names_match("e", "é"), "accents still distinguish names");
}
