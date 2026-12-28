use super::*;

fn gear(ids: &[&str]) -> Gear {
    let mut g = Gear::default();
    for i in ids {
        g.add_item(i, i).unwrap();
    }
    g
}

fn dev(id: &str, d: &str, ru: u16, h: u16) -> Placement {
    Placement {
        id: id.into(),
        content: Content::Device(d.into()),
        face: Face::Front,
        ru,
        height: h,
        parts: 1,
        slot: 0,
    }
}

fn one_rack() -> Racks {
    let mut r = Racks::default();
    r.add_rack("r1", "Baie 1", 12).unwrap();
    r
}

#[test]
fn rack_height_is_bounded_and_ids_unique() {
    let mut r = one_rack();
    assert!(r.add_rack("r1", "x", 4).is_err());
    assert!(r.add_rack("r2", "x", 0).is_err());
    assert!(r.add_rack("r3", "x", MAX_UNITS + 1).is_err());
    assert!(r.add_rack(" ", "x", 4).is_err());
}

#[test]
fn placing_refuses_overlap_out_of_range_and_unknown_device() {
    let g = gear(&["a", "b"]);
    let mut r = one_rack();
    r.place("r1", dev("p1", "a", 1, 2), &g).unwrap(); // U1-2
    assert!(r.place("r1", dev("p2", "b", 2, 1), &g).is_err()); // overlap U2
    assert!(r.place("r1", dev("p2", "b", 12, 2), &g).is_err()); // U12-13
    assert!(r.place("r1", dev("p2", "b", 0, 1), &g).is_err());
    assert!(r.place("r1", dev("p2", "nope", 5, 1), &g).is_err());
    assert!(r.place("r1", dev("p1", "b", 5, 1), &g).is_err()); // id reused
    r.place("r1", dev("p2", "b", 3, 1), &g).unwrap(); // adjacent is fine
    assert_eq!(r.racks[0].used_units(), 3);
    assert_eq!(r.racks[0].free_runs(), vec![(4, 12)]);
}

#[test]
fn halves_share_a_row_but_a_half_and_a_third_can_collide() {
    let g = gear(&["a", "b", "c", "d"]);
    let mut r = one_rack();
    let mut a = dev("p1", "a", 1, 1);
    a.parts = 2;
    a.slot = 0;
    let mut b = dev("p2", "b", 1, 1);
    b.parts = 2;
    b.slot = 1;
    r.place("r1", a, &g).unwrap();
    r.place("r1", b, &g).unwrap();
    let mut c = dev("p3", "c", 1, 1);
    c.parts = 3;
    c.slot = 1; // middle third overlaps both halves
    assert!(r.place("r1", c, &g).is_err());
    let mut bad = dev("p4", "d", 2, 1);
    bad.parts = 3;
    bad.slot = 3;
    assert!(r.place("r1", bad, &g).is_err());
    let mut bad = dev("p4", "d", 2, 1);
    bad.parts = 6;
    assert!(r.place("r1", bad, &g).is_err());
}

#[test]
fn front_and_rear_do_not_clash_but_full_depth_clashes_with_both() {
    let g = gear(&["a", "b", "c"]);
    let mut r = one_rack();
    r.place("r1", dev("p1", "a", 1, 1), &g).unwrap();
    let mut rear = dev("p2", "b", 1, 1);
    rear.face = Face::Rear;
    r.place("r1", rear, &g).unwrap();
    let mut both = dev("p3", "c", 1, 1);
    both.face = Face::Both;
    assert!(r.place("r1", both, &g).is_err());
}

#[test]
fn a_device_is_placed_once_across_racks_and_unplaced_lists_the_rest() {
    let g = gear(&["a", "b"]);
    let mut r = one_rack();
    r.add_rack("r2", "Baie 2", 6).unwrap();
    r.place("r1", dev("p1", "a", 1, 1), &g).unwrap();
    assert!(r.place("r2", dev("p9", "a", 1, 1), &g).is_err());
    assert_eq!(r.unplaced(&g), vec!["b"]);
    assert_eq!(r.find_device("a").unwrap().0.id, "r1");
}

#[test]
fn accessories_need_no_equipment_item() {
    let g = gear(&[]);
    let mut r = one_rack();
    r.place(
        "r1",
        Placement {
            id: "acc".into(),
            content: Content::Accessory("Panneau vide".into()),
            face: Face::Front,
            ru: 4,
            height: 1,
            parts: 1,
            slot: 0,
        },
        &g,
    )
    .unwrap();
    assert!(r.check(&g).is_empty());
}

#[test]
fn move_is_all_or_nothing_and_can_change_rack() {
    let g = gear(&["a", "b"]);
    let mut r = one_rack();
    r.add_rack("r2", "Baie 2", 4).unwrap();
    r.place("r1", dev("p1", "a", 1, 2), &g).unwrap();
    r.place("r2", dev("p2", "b", 1, 1), &g).unwrap();
    assert!(r.move_to("r1", "p1", "r2", 1, Face::Front, 0).is_err());
    assert_eq!(r.rack("r1").unwrap().placements.len(), 1); // untouched
    assert!(r.move_to("r1", "p1", "r2", 4, Face::Front, 0).is_err()); // U4-5 out
    r.move_to("r1", "p1", "r2", 2, Face::Front, 0).unwrap();
    assert!(r.rack("r1").unwrap().placements.is_empty());
    assert_eq!(r.rack("r2").unwrap().placements.len(), 2);
    // moving within the same rack over its own old position is allowed
    r.move_to("r2", "p1", "r2", 3, Face::Front, 0).unwrap();
}

#[test]
fn resize_refuses_to_cut_a_placement() {
    let g = gear(&["a"]);
    let mut r = one_rack();
    r.place("r1", dev("p1", "a", 9, 2), &g).unwrap();
    assert!(r.resize("r1", 9).is_err());
    r.resize("r1", 10).unwrap();
}

#[test]
fn check_reports_what_arrives_after_the_fact() {
    // as if loaded from a file or after an item was deleted
    let mut r = one_rack();
    let rack = &mut r.racks[0];
    rack.placements.push(dev("p1", "a", 1, 3));
    rack.placements.push(dev("p2", "gone", 2, 1));
    rack.placements.push(dev("p3", "a", 20, 1));
    let g = gear(&["a"]);
    let f = r.check(&g);
    assert!(f.iter().any(|x| x.message.contains("chevauchent")));
    assert!(f.iter().any(|x| x.message.contains("Hors baie")));
    assert!(f.iter().any(|x| x.message.contains("plac\u{e9} 2 fois")));
    assert!(
        f.iter()
            .any(|x| x.severity == Severity::Warning && x.message.contains("plus dans"))
    );
    assert_eq!(f[0].severity, Severity::Error);
}

#[test]
fn csv_lists_top_down_with_model_and_neutralises_formulas() {
    let mut g = gear(&["a", "b"]);
    g.items[0].mfr = "Maker".into();
    g.items[0].model = "X1".into();
    g.items[1].name = "=evil".into();
    let mut r = one_rack();
    r.place("r1", dev("p1", "a", 1, 1), &g).unwrap();
    let mut half = dev("p2", "b", 5, 2);
    half.parts = 2;
    half.slot = 1;
    r.place("r1", half, &g).unwrap();
    let csv = rack_list_csv(&r, &g);
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines.len(), 3);
    assert!(lines[1].starts_with("Baie 1,5,6,Avant,2/2,'=evil"));
    assert!(lines[2].ends_with("a,Maker X1"));
}

#[test]
fn json_round_trip_and_defaults() {
    let g = gear(&["a"]);
    let mut r = one_rack();
    r.place("r1", dev("p1", "a", 1, 1), &g).unwrap();
    let s = serde_json::to_string(&r).unwrap();
    assert_eq!(serde_json::from_str::<Racks>(&s).unwrap(), r);
    let bare: Racks = serde_json::from_str(
        r#"{"racks":[{"id":"x","name":"x","units":4,"placements":[{"id":"p","content":{"kind":"accessory","value":"s"},"face":"front","ru":1,"height":1}]}]}"#,
    )
    .unwrap();
    assert_eq!(bare.racks[0].placements[0].parts, 1);
}

fn three_racks() -> Racks {
    let mut r = Racks::default();
    for (id, u) in [("a", 12), ("b", 6), ("c", 4)] {
        r.add_rack(id, id, u).unwrap();
    }
    r
}

fn stack_ids(r: &Racks) -> Vec<Vec<&str>> {
    r.stacks()
        .iter()
        .map(|s| s.iter().map(|k| k.id.as_str()).collect())
        .collect()
}

#[test]
fn racks_stack_in_one_column_listed_bottom_to_top() {
    let mut r = three_racks();
    r.stack("c", Some("b")).unwrap();
    r.stack("b", Some("a")).unwrap();
    assert_eq!(stack_ids(&r), vec![vec!["a", "b", "c"]]);
    assert_eq!(r.units_in_stack("c"), 22);
    r.stack("b", None).unwrap(); // b keeps what stands on it
    assert_eq!(stack_ids(&r), vec![vec!["a"], vec!["b", "c"]]);
}

#[test]
fn stacking_refuses_itself_a_cycle_an_unknown_rack_and_a_second_rack_on_top() {
    let mut r = three_racks();
    assert!(r.stack("a", Some("a")).is_err());
    assert!(r.stack("a", Some("nope")).is_err());
    assert!(r.stack("nope", Some("a")).is_err());
    r.stack("b", Some("a")).unwrap();
    assert!(r.stack("a", Some("b")).is_err());
    assert!(r.stack("c", Some("a")).is_err());
    r.stack("b", Some("a")).unwrap(); // saying it again is fine
}

#[test]
fn removing_a_middle_rack_sets_the_upper_one_on_the_lower_one() {
    let mut r = three_racks();
    r.stack("b", Some("a")).unwrap();
    r.stack("c", Some("b")).unwrap();
    r.remove_rack("b");
    assert_eq!(stack_ids(&r), vec![vec!["a", "c"]]);
}

#[test]
fn a_broken_stack_from_a_file_is_reported_and_still_lists_every_rack() {
    let mut r = three_racks();
    r.racks[0].on = Some("b".into());
    r.racks[1].on = Some("a".into()); // cycle
    r.racks[2].on = Some("gone".into());
    let msgs: Vec<String> = r.check(&gear(&[])).into_iter().map(|f| f.message).collect();
    assert!(msgs.iter().any(|m| m.contains("cycle")), "{msgs:?}");
    assert!(msgs.iter().any(|m| m.contains("gone")), "{msgs:?}");
    let mut all: Vec<&str> = stack_ids(&r).into_iter().flatten().collect();
    all.sort();
    assert_eq!(all, vec!["a", "b", "c"]);
}

#[test]
fn a_stack_survives_the_json_round_trip_and_old_files_have_none() {
    let mut r = three_racks();
    r.stack("b", Some("a")).unwrap();
    let j = serde_json::to_string(&r).unwrap();
    assert_eq!(serde_json::from_str::<Racks>(&j).unwrap(), r);
    let old = r#"{"racks":[{"id":"x","name":"x","units":4}]}"#;
    assert_eq!(
        serde_json::from_str::<Racks>(old).unwrap().racks[0].on,
        None
    );
}
