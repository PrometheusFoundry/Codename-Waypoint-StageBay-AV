//! Cable library CSV: the writer/reader pair at the unit level (quoting,
//! round trip, hostile cells, headers in either language, conflicting
//! length columns, error ordering). SYNTHETIC data only.

use cablepath_app_core::CableLibrary;
use cablepath_app_core::library_csv::{lengths_display, parse, sort_by_line, to_csv};
use cablepath_app_dto::CableTypeInputDto;
use cablepath_domain::measure::MeasurementSettings;

const FT: i64 = 304_800;

fn input(name: &str, lengths: &str) -> CableTypeInputDto {
    CableTypeInputDto {
        name: name.into(),
        default_quantity: 1,
        stock: "own".into(),
        lengths: lengths.into(),
        ..Default::default()
    }
}

fn read(
    csv: &str,
    s: &MeasurementSettings,
) -> (Vec<cablepath_app_core::library::ImportRow>, Vec<String>) {
    parse(csv.as_bytes(), s).unwrap()
}

#[test]
fn lengths_display_follows_the_project_system() {
    let um = [FT * 25, FT * 100 + 25_400 * 6];
    assert_eq!(
        lengths_display(&um, &MeasurementSettings::IMPERIAL),
        "25' 0\"; 100' 6\""
    );
    assert_eq!(
        lengths_display(&[7_620_000], &MeasurementSettings::METRIC),
        "7.620 m"
    );
    assert_eq!(lengths_display(&[], &MeasurementSettings::IMPERIAL), "");
}

#[test]
fn awkward_text_survives_a_write_and_read() {
    let s = MeasurementSettings::IMPERIAL;
    let mut lib = CableLibrary::new();
    let mut a = input("Câble « équilibré », 3\" \"pro\"", "25 ft; 50 ft");
    a.description = "ligne 1\nligne 2; avec point-virgule".into();
    a.manufacturer = "=cmd|' /C calc'!A0".into();
    a.notes = "-5 m de réserve".into();
    a.color = "#ABCDEF".into();
    a.default_quantity = 12;
    lib.create(&a, &s).unwrap();
    let mut b = input("Fibre", "");
    b.stock = "inventory".into();
    lib.create(&b, &s).unwrap();
    lib.set_archived("CT-002", true).unwrap();

    let csv = to_csv(lib.types(), &s);
    assert!(csv.starts_with('\u{feff}'), "BOM");
    assert!(csv.contains("\r\n") && !csv.replace("\r\n", "").contains('\r'));
    // The guard is in the file, not in what is read back.
    assert!(csv.contains("'=cmd"), "{csv}");
    assert!(csv.contains("'-5 m"), "{csv}");

    let (rows, errors) = read(&csv, &s);
    assert!(errors.is_empty(), "{errors:?}");
    let mut copy = CableLibrary::new();
    copy.import(&rows, &s).unwrap();
    let (x, y) = (&lib.types()[0], &copy.types()[0]);
    assert_eq!(x.name, y.name);
    assert_eq!(x.description, y.description);
    assert_eq!(x.manufacturer, y.manufacturer);
    assert_eq!(x.notes, y.notes);
    assert_eq!(x.color, "#abcdef");
    assert_eq!(x.default_quantity, y.default_quantity);
    assert_eq!(x.lengths_um, y.lengths_um);
    assert_eq!(lib.types()[1].stock, copy.types()[1].stock);
    assert!(copy.types()[1].archived, "archive flag round-trips");
    // Re-importing an exported file changes nothing: it is idempotent.
    let out = lib.import(&rows, &s).unwrap();
    assert!(
        out.iter()
            .all(|o| o.change == cablepath_app_core::library::ImportChange::Unchanged),
        "{out:?}"
    );
}

#[test]
fn the_exact_column_wins_over_a_display_rounded_text() {
    // 1/32 in is not a whole number of µm; the text column cannot carry it
    // but longueurs_um does, and the reader never rounds.
    let s = MeasurementSettings::IMPERIAL;
    let csv = "nom,longueurs,longueurs_um\r\nFine,,\"794;25400\"\r\n";
    let (rows, errors) = read(csv, &s);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(rows[0].lengths_um.as_deref(), Some(&[794, 25_400][..]));
}

#[test]
fn a_hand_edited_text_that_disagrees_with_the_exact_column_is_refused() {
    let s = MeasurementSettings::IMPERIAL;
    let csv = "nom,longueurs,longueurs_um\r\nA,25 ft,\"3048000\"\r\n";
    let (rows, errors) = read(csv, &s);
    assert!(rows.is_empty());
    assert_eq!(errors.len(), 1);
    assert!(errors[0].starts_with("ligne 2 :"), "{errors:?}");
    // Without the exact column the text alone is used (and parsed later).
    let (rows, errors) = read("nom,longueurs\r\nA,25 ft\r\n", &s);
    assert!(errors.is_empty());
    assert_eq!(rows[0].lengths_um, None);
    assert_eq!(rows[0].input.lengths, "25 ft");
}

#[test]
fn english_headers_and_loose_values_are_understood() {
    let s = MeasurementSettings::METRIC;
    let csv = "Name;Category;Qty;Archived;Stock;Lengths\n\
               Cat6;Réseau;4;YES;own;5 m; 10 m\n";
    // `;` as the delimiter would split the lengths: quote them.
    let csv = csv.replace("5 m; 10 m", "\"5 m; 10 m\"");
    let (rows, errors) = read(&csv, &s);
    assert!(errors.is_empty(), "{errors:?}");
    let r = &rows[0];
    assert_eq!(r.input.name, "Cat6");
    assert_eq!(r.input.default_quantity, 4);
    assert_eq!(r.archived, Some(true));
    assert_eq!(r.input.stock, "own");
}

#[test]
fn bad_rows_are_reported_with_their_file_line_and_good_rows_still_read() {
    let s = MeasurementSettings::IMPERIAL;
    let csv = "nom,quantite_defaut,archive,source_longueurs\r\n\
               Good,2,non,propres\r\n\
               ,1,,\r\n\
               BadQty,two,,\r\n\
               BadArchive,1,peut-etre,\r\n\
               BadSource,1,,cloud\r\n\
               Last,,,inventaire\r\n";
    let (rows, errors) = read(csv, &s);
    let names: Vec<&str> = rows.iter().map(|r| r.input.name.as_str()).collect();
    assert_eq!(names, ["Good", "Last"]);
    assert_eq!(rows[0].archived, Some(false));
    assert_eq!(rows[1].input.default_quantity, 1, "blank quantity is 1");
    assert_eq!(rows[1].input.stock, "inventory");
    let lines: Vec<&str> = errors.iter().map(|e| &e[..8]).collect();
    assert_eq!(
        lines,
        ["ligne 3 ", "ligne 4 ", "ligne 5 ", "ligne 6 "],
        "{errors:?}"
    );
}

#[test]
fn whole_file_problems_are_errors() {
    let s = MeasurementSettings::IMPERIAL;
    assert!(parse(b"", &s).is_err(), "empty");
    assert!(
        parse("categorie,couleur\r\nA,#fff\r\n".as_bytes(), &s).is_err(),
        "no name column"
    );
    assert!(parse(b"nom,categorie\r\n", &s).is_err(), "header only");
    let big = vec![b'a'; cablepath_app_core::library_csv::MAX_BYTES + 1];
    let e = parse(&big, &s).unwrap_err();
    assert!(e[0].contains("trop gros"), "{e:?}");
}

#[test]
fn error_lines_sort_numerically_not_alphabetically() {
    let mut errs = vec![
        "ligne 10 : b".to_string(),
        "ligne 2 : a".to_string(),
        "autre".to_string(),
        "ligne 9 : c".to_string(),
    ];
    sort_by_line(&mut errs);
    assert_eq!(
        errs,
        ["autre", "ligne 2 : a", "ligne 9 : c", "ligne 10 : b"]
    );
}
