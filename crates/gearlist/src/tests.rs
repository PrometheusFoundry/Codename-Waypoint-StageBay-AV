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
        "c1"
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
