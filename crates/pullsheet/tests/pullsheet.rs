//! Pull sheet adapter on SYNTHETIC sheets only.

use cablepath_pullsheet::*;

const SHEET: &str = "Câble,De,À,Type de câble,Longueur,Notes\r\n\
SDI-001,RACK-01,PJ-01,SDI,\"25'\",via passerelle\r\n\
XLR-002,RACK-01,SPK-L,XLR3,40 m,\r\n\
\r\n\
,RACK-01,SPK-R,XLR3,,sans numéro\r\n\
SDI-001,RACK-02,PJ-02,SDI,,doublon\r\n\
HDMI-003,\"RACK-01, baie 2\",MON-01,HDMI,,\"note \"\"citée\"\"\"\r\n";

#[test]
fn maps_french_headers_and_keeps_rows_as_text() {
    let s = parse(SHEET.as_bytes(), None).unwrap();
    assert!(s.auto_mapped);
    assert_eq!(s.delimiter, Some(','));
    assert_eq!(s.encoding, "UTF-8");
    assert_eq!(
        s.mapping,
        ColumnMapping {
            cable_id: 0,
            from: 1,
            to: 2,
            cable_type: Some(3),
            length: Some(4),
            notes: Some(5),
            ..Default::default()
        }
    );
    let ids: Vec<_> = s.rows.iter().map(|r| r.cable_id.as_str()).collect();
    assert_eq!(ids, ["SDI-001", "XLR-002", "HDMI-003"]);
    assert_eq!(
        s.rows[0].length_raw, "25'",
        "kept verbatim, never converted"
    );
    assert_eq!(s.rows[2].from, "RACK-01, baie 2");
    assert_eq!(s.rows[2].notes, "note \"citée\"");
    assert_eq!(s.rows[2].row, 7);
    // Blank line skipped; missing id and duplicate id reported, not merged.
    assert_eq!(s.issues.len(), 2);
    assert_eq!(s.issues[0].row, 5);
    assert!(s.issues[1].message.contains("double"));
    assert!(s.revision.starts_with("PS-") && s.revision.len() == 15);
}

#[test]
fn reads_semicolon_windows_1252_from_french_excel() {
    // "N° câble;Départ;Arrivée;Type" in Windows-1252.
    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend_from_slice(b"N\xb0 c\xe2ble;D\xe9part;Arriv\xe9e;Type\r\n");
    bytes.extend_from_slice(b"C1;R\xe9gie;Sc\xe8ne;XLR3\r\n");
    let s = parse(&bytes, None).unwrap();
    assert_eq!(s.encoding, "Windows-1252");
    assert_eq!(s.delimiter, Some(';'));
    assert_eq!(s.rows[0].from, "Régie");
    assert_eq!(s.rows[0].to, "Scène");
    assert_eq!(s.rows[0].cable_type, "XLR3");
}

#[test]
fn tab_separated_and_english_headers() {
    let s = parse(b"Cable ID\tFrom\tTo\tComments\nA1\tX\tY\thello\n", None).unwrap();
    assert_eq!(s.delimiter, Some('\t'));
    assert_eq!(s.rows[0].notes, "hello");
    assert_eq!(s.mapping.cable_type, None);
}

#[test]
fn missing_required_columns_is_an_error_naming_them() {
    let e = parse(b"Foo,Bar\n1,2\n", None).unwrap_err();
    let PullSheetError::MissingColumns(m) = &e else {
        panic!("{e:?}")
    };
    assert_eq!(m.len(), 3);
    assert!(e.to_string().contains("Départ"));
}

#[test]
fn an_explicit_mapping_is_used_and_checked() {
    let m = ColumnMapping {
        cable_id: 1,
        from: 0,
        to: 2,
        ..Default::default()
    };
    let s = parse(b"a,b,c\nX,ID-1,Y\n", Some(&m)).unwrap();
    assert!(!s.auto_mapped);
    assert_eq!(s.rows[0].cable_id, "ID-1");
    let bad = ColumnMapping { to: 9, ..m };
    assert!(matches!(
        parse(b"a,b,c\n", Some(&bad)),
        Err(PullSheetError::BadMapping(_))
    ));
}

#[test]
fn empty_and_unterminated_files_are_errors() {
    assert_eq!(parse(b"", None), Err(PullSheetError::Empty));
    assert!(matches!(
        parse(b"Cable,De,A\n\"x,y,z\n", None),
        Err(PullSheetError::UnterminatedQuote { .. })
    ));
}

#[test]
fn diff_by_cable_id() {
    let a = parse(SHEET.as_bytes(), None).unwrap().rows;
    let mut b = a.clone();
    b.remove(1);
    b[0].to = "PJ-02".into();
    b.push(SheetRow {
        row: 9,
        cable_id: "NEW".into(),
        from: "A".into(),
        to: "B".into(),
        cable_type: String::new(),
        ..Default::default()
    });
    let d = diff(&a, &b);
    assert_eq!(d.len(), 3);
    assert!(matches!(&d[0], LineChange::Changed { after, .. } if after.to == "PJ-02"));
    assert!(matches!(&d[1], LineChange::Added(r) if r.cable_id == "NEW"));
    assert!(matches!(&d[2], LineChange::Removed(r) if r.cable_id == "XLR-002"));
    assert!(diff(&a, &a).is_empty());
}

#[test]
fn optional_columns_are_mapped_and_kept_verbatim() {
    let csv = "Item #;Désignation;Qté;De;À;Type;Événement;Salle;Système;Notes\n\
               1;Micro pupitre;2;FOH;Scène;XLR3;Gala;517A;Audio;\n\
               2;Vidéo;deux;FOH;PJ;SDI;Gala;517A;Vidéo;x\n";
    let s = parse(csv.as_bytes(), None).unwrap();
    let m = &s.mapping;
    assert_eq!(
        (
            m.cable_id,
            m.description,
            m.quantity,
            m.from,
            m.to,
            m.cable_type
        ),
        (0, Some(1), Some(2), 3, 4, Some(5))
    );
    assert_eq!(
        (m.event, m.room, m.system, m.notes),
        (Some(6), Some(7), Some(8), Some(9))
    );
    let r = &s.rows[1];
    assert_eq!(
        (
            r.description.as_str(),
            r.quantity_raw.as_str(),
            r.event.as_str(),
            r.room.as_str(),
            r.system.as_str()
        ),
        ("Vidéo", "deux", "Gala", "517A", "Vidéo")
    );
    // A change in an optional column is a change of the line.
    let mut b = s.rows.clone();
    b[0].quantity_raw = "3".into();
    assert!(matches!(
        &diff(&s.rows, &b)[..],
        [LineChange::Changed { .. }]
    ));
}
