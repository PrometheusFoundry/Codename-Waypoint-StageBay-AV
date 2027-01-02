//! Header line and manual column mapping (spec §9, stage 9d). SYNTHETIC
//! data only.

use cablepath_pullsheet::{ColumnMapping, PullSheetError, ReadOptions, parse, read};

const TITLED: &[u8] =
    "Feuille de tirage · Gala;;\nRévision 3;;\n\nCâble;De;À\nA1;RACK-01;PJ-01\nA2;RACK-01;SPK-L\n"
        .as_bytes();

#[test]
fn a_title_above_the_header_is_skipped() {
    let s = read(TITLED, &ReadOptions::default()).unwrap();
    assert_eq!(s.header_line, 4);
    assert!(s.missing.is_empty() && s.ambiguous.is_empty());
    assert!(s.auto_mapped);
    let rows: Vec<_> = s
        .rows
        .iter()
        .map(|r| (r.row, r.cable_id.as_str()))
        .collect();
    assert_eq!(rows, [(5, "A1"), (6, "A2")]);
    // The first lines as read (the blank line is not one), for the review.
    let lines: Vec<usize> = s.head.iter().map(|(l, _)| *l).collect();
    assert_eq!(lines, [1, 2, 4, 5, 6]);
    // `parse` (strict) finds the same header.
    assert_eq!(parse(TITLED, None).unwrap().rows, s.rows);
}

#[test]
fn the_operator_can_name_the_header_line() {
    let at = |line| {
        read(
            TITLED,
            &ReadOptions {
                header_line: Some(line),
                ..Default::default()
            },
        )
    };
    // A title line maps nothing: what is missing is listed, no rows.
    let s = at(2).unwrap();
    assert_eq!(s.header_line, 2);
    assert_eq!(s.missing.len(), 3, "{:?}", s.missing);
    assert!(s.rows.is_empty());
    assert_eq!(at(4).unwrap().rows.len(), 2);
    // A blank or absent line is refused, never guessed.
    for line in [3, 40] {
        let e = at(line).unwrap_err();
        assert!(matches!(e, PullSheetError::BadMapping(_)), "{e:?}");
        assert!(
            e.to_string().contains(&format!("ligne d'en-tête {line}")),
            "{e}"
        );
    }
}

#[test]
fn unknown_headers_return_the_first_lines_to_map_by_hand() {
    let csv = b"Ref,Alpha,Omega,Kind\nX-1,RACK-01,PJ-01,SDI\nX-2,RACK-01,SPK-L,XLR\n";
    let s = read(csv, &ReadOptions::default()).unwrap();
    assert_eq!(s.header_line, 1);
    assert_eq!(s.headers, ["Ref", "Alpha", "Omega", "Kind"]);
    assert_eq!(s.missing.len(), 3);
    assert!(s.rows.is_empty());
    assert_eq!(s.head.len(), 3);
    assert!(matches!(
        parse(csv, None),
        Err(PullSheetError::MissingColumns(_))
    ));
    // Mapped by hand: read as given, never re-guessed.
    let m = ColumnMapping {
        cable_id: 0,
        from: 1,
        to: 2,
        cable_type: Some(3),
        ..Default::default()
    };
    let s = read(
        csv,
        &ReadOptions {
            header_line: Some(1),
            mapping: Some(m.clone()),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(!s.auto_mapped && s.missing.is_empty());
    assert_eq!(s.mapping, m);
    let rows: Vec<_> = s
        .rows
        .iter()
        .map(|r| (r.cable_id.as_str(), r.to.as_str(), r.cable_type.as_str()))
        .collect();
    assert_eq!(rows, [("X-1", "PJ-01", "SDI"), ("X-2", "SPK-L", "XLR")]);
}

#[test]
fn a_column_used_for_two_fields_is_refused() {
    let m = ColumnMapping {
        cable_id: 0,
        from: 1,
        to: 1,
        ..Default::default()
    };
    let e = read(
        b"a,b,c\nX,Y,Z\n",
        &ReadOptions {
            mapping: Some(m),
            ..Default::default()
        },
    )
    .unwrap_err();
    assert_eq!(
        e.to_string(),
        "correspondance de colonnes invalide : colonne B choisie pour origine et pour destination"
    );
}

#[test]
fn another_candidate_column_is_reported_for_confirmation() {
    let s = read(
        "Câble,Item #,De,À,Notes,Notes\nC1,I1,X,Y,n1,n2\n".as_bytes(),
        &ReadOptions::default(),
    )
    .unwrap();
    assert_eq!(s.rows[0].cable_id, "I1");
    assert_eq!(
        s.ambiguous,
        [
            "n° de câble : « Item # » (colonne B) retenue ; « Câble » (colonne A) possible aussi",
            "notes : « Notes » (colonne E) retenue ; « Notes » (colonne F) possible aussi",
        ]
    );
    // A given mapping is the operator's: nothing left to confirm.
    let given = read(
        "Câble,Item #,De,À\nC1,I1,X,Y\n".as_bytes(),
        &ReadOptions {
            mapping: Some(ColumnMapping {
                cable_id: 0,
                from: 2,
                to: 3,
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(given.ambiguous.is_empty());
    assert_eq!(given.rows[0].cable_id, "C1");
}

#[test]
fn a_workbook_sheet_without_known_headers_is_offered_for_mapping() {
    let xlsx = include_bytes!("fixtures/synthetic-pull.xlsx");
    let s = read(
        xlsx,
        &ReadOptions {
            sheet: Some("Notes".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(s.sheet.as_deref(), Some("Notes"));
    assert_eq!(s.sheets, ["Tirage", "Notes", "Résumé"]);
    assert!(!s.missing.is_empty() && s.rows.is_empty());
    assert!(!s.head.is_empty());
}

/// Headers as rental companies and venues write them: none of these may read as zero cables.
#[test]
fn common_header_wordings_map_without_a_manual_choice() {
    let cases: [(&str, &str); 12] = [
        (
            "Cable ID;Type;Source Location;Destination Location;Length",
            ";",
        ),
        ("Label,Type,From Location,To Location,Length", ","),
        ("Label,Type,Loc A,Loc B,Length", ","),
        ("Tag,Type,Start,End,Length", ","),
        ("Numéro,Type,De,Vers,Longueur", ","),
        ("Line,Signal,From,To,Length", ","),
        ("Cable Name,Type,From,To,Length", ","),
        ("Run,Type,From,To,Length", ","),
        (
            "Cable #,Cable Type,From (Source),To (Dest),Length (ft)",
            ",",
        ),
        ("Cable #,Cable Type,From Device,To Device,Length", ","),
        (
            "Cable #,Type,Source Equipment,Destination Equipment,Length",
            ",",
        ),
        ("Cable #,Type,Origine,Destination,Longueur", ","),
    ];
    for (header, d) in cases {
        let csv = format!("{header}\nC1{d}XLR{d}Stage{d}FOH{d}50\n");
        let s = read(csv.as_bytes(), &ReadOptions::default()).unwrap();
        assert!(s.missing.is_empty(), "{header}: {:?}", s.missing);
        assert_eq!(s.rows.len(), 1, "{header}");
        assert_eq!(
            (s.rows[0].from.as_str(), s.rows[0].to.as_str()),
            ("Stage", "FOH"),
            "{header}"
        );
    }
}

#[test]
fn a_quantity_to_pull_column_is_never_the_destination() {
    let csv = b"Cable #,Type,Qty to pull,From,To\nC1,XLR,2,Stage,FOH\n";
    let s = read(csv, &ReadOptions::default()).unwrap();
    assert_eq!(
        (s.rows[0].from.as_str(), s.rows[0].to.as_str()),
        ("Stage", "FOH")
    );
}

#[test]
fn with_no_mappable_line_the_guess_is_the_line_naming_the_most_columns() {
    // A title block, then a header that lacks the origin and the destination.
    let csv = b"ACME Productions,Gala 2027\nPrepared by: crew\nCable #,Type,Length\nC1,XLR,50\n";
    let s = read(csv, &ReadOptions::default()).unwrap();
    assert_eq!(s.header_line, 3);
    assert_eq!(s.missing.len(), 2, "{:?}", s.missing);
}
