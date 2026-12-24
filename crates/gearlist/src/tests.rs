use super::*;

fn gear() -> Gear {
    let mut g = Gear::default();
    g.add_item("M1", "Moniteur").unwrap();
    g.add_item("M2", "Moniteur").unwrap();
    g.add_item("SW", "Switch").unwrap();
    g
}

#[test]
fn a_device_goes_in_one_case_only_and_must_exist() {
    let g = gear();
    let mut l = GearList::default();
    l.add_case("c1", "Caisse 1", "Rack").unwrap();
    l.add_case("c2", "Caisse 2", "").unwrap();
    assert!(l.add_case("c1", "x", "").is_err());
    l.add_line("c1", Content::Device("M1".into()), 1, &g)
        .unwrap();
    assert!(
        l.add_line("c2", Content::Device("M1".into()), 1, &g)
            .is_err()
    );
    assert!(
        l.add_line("c2", Content::Device("ZZ".into()), 1, &g)
            .is_err()
    );
    assert!(l.add_line("c2", Content::Free("  ".into()), 1, &g).is_err());
    assert!(
        l.add_line("c2", Content::Free("Pied".into()), 0, &g)
            .is_err()
    );
    assert!(
        l.add_line("nope", Content::Free("Pied".into()), 1, &g)
            .is_err()
    );
}

#[test]
fn equipment_is_grouped_and_shows_its_case_only_when_all_agree() {
    let g = gear();
    let mut l = GearList::default();
    l.add_case("c1", "Caisse 1", "").unwrap();
    l.add_line("c1", Content::Device("M1".into()), 1, &g)
        .unwrap();
    let rows = l.merged(&g);
    let mon = rows.iter().find(|r| r.name == "Moniteur").unwrap();
    assert_eq!(mon.qty, 2);
    assert_eq!(mon.case, "", "M2 is in no case: no single case to show");
    l.add_line("c1", Content::Device("M2".into()), 1, &g)
        .unwrap();
    let rows = l.merged(&g);
    assert_eq!(
        rows.iter().find(|r| r.name == "Moniteur").unwrap().case,
        "Caisse 1"
    );
}

#[test]
fn spares_round_up_and_zero_percent_adds_nothing() {
    let g = gear();
    let mut l = GearList::default();
    l.add_bundle("b1", "XLR", "rouge", Some(10_000), 12)
        .unwrap();
    assert!(l.merged(&g).iter().all(|r| r.part != Part::Spares));
    l.set_spare_percent(10).unwrap();
    let spare = l
        .merged(&g)
        .into_iter()
        .find(|r| r.part == Part::Spares)
        .unwrap();
    assert_eq!(spare.qty, 2, "10 % of 12 = 1.2, rounded up");
    assert!(l.set_spare_percent(101).is_err());
    assert!(l.add_bundle("b2", "", "", None, 0).is_err());
}

#[test]
fn weight_total_is_stated_only_and_missing_weights_are_reported() {
    let g = gear();
    let mut l = GearList::default();
    l.add_case("c1", "A", "").unwrap();
    l.add_case("c2", "B", "").unwrap();
    l.set_weight("c1", Some(12_500)).unwrap();
    assert_eq!(l.total_weight(), (12_500, 1));
    let f = l.check(&g);
    assert!(f.iter().any(|f| f.message.contains("sans poids")));
    assert!(f.iter().any(|f| f.message.contains("aucune caisse")));
}

#[test]
fn a_deleted_device_or_a_double_assignment_is_an_error_never_dropped() {
    let mut g = gear();
    let mut l = GearList::default();
    l.add_case("c1", "A", "").unwrap();
    l.add_line("c1", Content::Device("SW".into()), 1, &g)
        .unwrap();
    // arrives later, e.g. from an import
    l.cases.push(Case {
        id: "c2".into(),
        name: "B".into(),
        kind: String::new(),
        weight_g: None,
        notes: String::new(),
        rack: None,
        lines: vec![CaseLine {
            content: Content::Device("SW".into()),
            qty: 1,
        }],
    });
    assert!(
        l.check(&g)
            .iter()
            .any(|f| f.severity == Severity::Error && f.message.contains("plusieurs"))
    );
    g.remove_item("SW");
    assert!(l.check(&g).iter().any(|f| f.message.contains("plus dans")));
}

#[test]
fn csv_guards_formulas_and_quotes() {
    let rows = vec![Row {
        part: Part::Equipment,
        name: "=cmd, \"x\"".into(),
        qty: 2,
        case: String::new(),
        note: String::new(),
    }];
    let csv = gear_list_csv(&rows);
    assert!(csv.contains("\"'=cmd, \"\"x\"\"\""), "{csv}");
    assert!(csv.starts_with("Section,"));
}

#[test]
fn the_document_round_trips_through_json() {
    let g = gear();
    let mut l = GearList::default();
    l.add_case("c1", "A", "Rack").unwrap();
    l.add_line("c1", Content::Device("SW".into()), 1, &g)
        .unwrap();
    l.add_bundle("b1", "XLR", "", None, 4).unwrap();
    let j = serde_json::to_string(&l).unwrap();
    assert_eq!(serde_json::from_str::<GearList>(&j).unwrap(), l);
    assert_eq!(
        serde_json::from_str::<GearList>("{}").unwrap(),
        GearList::default()
    );
}

#[test]
fn ranges_expand_in_order_and_bad_text_is_refused() {
    assert_eq!(
        expand_range("1-3,7, 10:11").unwrap(),
        vec![1, 2, 3, 7, 10, 11]
    );
    assert_eq!(expand_range("5").unwrap(), vec![5]);
    for bad in ["", "a", "3-1", "0-2", "1-", "1,,2", "1-99999", "1-1000"] {
        assert!(expand_range(bad).is_err(), "{bad}");
    }
}

#[test]
fn numbered_cases_are_all_or_nothing() {
    let mut l = GearList::default();
    assert_eq!(l.add_numbered_cases("Caisse", "1-3", "Malle").unwrap(), 3);
    assert_eq!(l.cases.len(), 3);
    assert!(l.add_numbered_cases("Caisse", "3-5", "").is_err());
    assert_eq!(l.cases.len(), 3, "nothing added when one id is taken");
}

#[test]
fn a_rack_becomes_a_case_and_refreshes_without_losing_its_weight() {
    use cablepath_rack::{Content as RC, Face, Placement, Racks};
    let g = gear();
    let mut racks = Racks::default();
    racks.add_rack("r1", "Baie 1", 12).unwrap();
    for (id, d, ru) in [
        ("p1", RC::Device("SW".into()), 1),
        ("p2", RC::Accessory("Tablette".into()), 3),
    ] {
        racks
            .place(
                "r1",
                Placement {
                    id: id.into(),
                    content: d,
                    face: Face::Front,
                    ru,
                    height: 1,
                    parts: 1,
                    slot: 0,
                },
                &g,
            )
            .unwrap();
    }
    let mut l = GearList::default();
    l.add_rack_case(&racks, "r1", &g).unwrap();
    l.set_weight("rack-r1", Some(40_000)).unwrap();
    assert_eq!(l.case("rack-r1").unwrap().lines.len(), 2);
    assert!(l.add_rack_case(&racks, "zz", &g).is_err());
    l.add_rack_case(&racks, "r1", &g).unwrap();
    assert_eq!(l.cases.len(), 1);
    assert_eq!(l.case("rack-r1").unwrap().weight_g, Some(40_000));
    // A device already carried elsewhere refuses the rack case.
    let mut l2 = GearList::default();
    l2.add_case("c", "C", "").unwrap();
    l2.add_line("c", Content::Device("SW".into()), 1, &g)
        .unwrap();
    assert!(l2.add_rack_case(&racks, "r1", &g).is_err());
}

#[test]
fn led_cases_pack_tiles_and_hold_the_remainder() {
    let mut l = GearList::default();
    assert_eq!(l.add_led_cases("Dalle 2.6", 25, 10, "LED").unwrap(), 3);
    let q: Vec<u32> = l.cases.iter().map(|c| c.lines[0].qty).collect();
    assert_eq!(q, vec![10, 10, 5]);
    assert!(l.add_led_cases("Dalle 2.6", 5, 10, "LED").is_err());
    assert!(l.add_led_cases("", 5, 10, "X").is_err());
    assert!(l.add_led_cases("D", 0, 10, "Y").is_err());
}

#[test]
fn licences_are_listed_checked_and_refused_when_wrong() {
    let mut g = Gear::default();
    g.add_item("srv", "Serveur 1").unwrap();
    let mut l = GearList::default();
    l.add_licence("l1", " Resolume Arena ", "srv", 2, &g).unwrap();
    assert!(l.add_licence("l1", "x", "", 1, &g).is_err(), "duplicate id");
    assert!(l.add_licence("l2", "", "", 1, &g).is_err(), "no product");
    assert!(l.add_licence("l2", "x", "", 0, &g).is_err(), "zero copies");
    assert!(l.add_licence("l2", "x", "nope", 1, &g).is_err(), "unknown device");
    let row = l.merged(&g).into_iter().find(|r| r.part == Part::Licences).unwrap();
    assert_eq!((row.name.as_str(), row.qty, row.note.as_str()), ("Resolume Arena", 2, "Serveur 1"));
    g.remove_item("srv");
    assert!(l.check(&g).iter().any(|f| f.severity == Severity::Error && f.message.contains("Resolume Arena")));
    l.remove_licence("l1");
    assert!(l.licences.is_empty());
    // An old file without licences still loads.
    let old: GearList = serde_json::from_str(r#"{"cases":[],"bundles":[],"spare_percent":0}"#).unwrap();
    assert!(old.licences.is_empty());
}
