//! One line per physical cable (ADR-0015 §1, §2, §5). SYNTHETIC data only.

use cablepath_needs::*;

fn trace(id: &str, from: &str, to: &str, ty: &str, um: i64) -> Trace {
    let o = |s: &str| (!s.is_empty()).then(|| s.to_string());
    Trace {
        route_id: id.into(),
        from: o(from),
        to: o(to),
        cable_type: o(ty),
        connector: None,
        department: None,
        measured_um: (um > 0).then_some(um),
    }
}

fn sheet(id: &str, from: &str, to: &str, ty: &str, qty: &str) -> SheetLine {
    SheetLine {
        cable_id: id.into(),
        from: from.into(),
        to: to.into(),
        cable_type: ty.into(),
        quantity: qty.into(),
        ..Default::default()
    }
}

fn link(label: &str, from: &[&str], to: &[&str], connector: &str, signal: &str) -> DesignLink {
    DesignLink {
        label: label.into(),
        from: from.iter().map(|s| s.to_string()).collect(),
        to: to.iter().map(|s| s.to_string()).collect(),
        connector: connector.into(),
        signal: signal.into(),
        ..Default::default()
    }
}

fn numbered(number: &str, l: DesignLink) -> DesignLink {
    DesignLink {
        number: number.into(),
        ..l
    }
}

fn codes(p: &Plan) -> Vec<&'static str> {
    p.findings.iter().map(|f| f.code()).collect()
}

#[test]
fn the_same_cable_in_three_sources_is_counted_once() {
    let p = plan(&Inputs {
        traces: vec![trace("C-001", "RACK-01", "PJ-01", "SDI", 10)],
        sheet: vec![sheet("V12", "Projector 1", "Rack", "sdi", "")],
        links: vec![link(
            "P1",
            &["RACK-01"],
            &["PJ-01", "Projecteur 1"],
            "BNC",
            "SDI",
        )],
        ..Default::default()
    });
    // The sheet line uses other names and no link: it stays apart, and said.
    assert_eq!(p.cables.len(), 2);
    assert_eq!(codes(&p), ["POSSIBLE_DOUBLE"]);

    let mut s = sheet("V12", "Projector 1", "Rack", "sdi", "");
    s.routes = vec!["C-001".into()];
    let p = plan(&Inputs {
        traces: vec![trace("C-001", "RACK-01", "PJ-01", "SDI", 10)],
        sheet: vec![s],
        links: vec![link(
            "P1",
            &["RACK-01"],
            &["PJ-01", "Projecteur 1"],
            "BNC",
            "SDI",
        )],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 1);
    let c = &p.cables[0];
    assert_eq!(c.trace.as_deref(), Some("C-001"));
    assert_eq!(c.sheet.as_deref(), Some("V12"));
    assert_eq!(c.links, ["P1"]);
    assert_eq!(c.category, Category::Sdi);
    assert!(p.findings.is_empty(), "{:?}", p.findings);
}

#[test]
fn ends_match_in_either_direction_without_case_or_extra_spaces() {
    let p = plan(&Inputs {
        traces: vec![trace("C-001", "pj-01", "Rack  01", "SDI", 10)],
        links: vec![link("P1", &["ID7", "RACK 01"], &["PJ-01"], "BNC", "SDI")],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 1);
}

#[test]
fn the_highest_count_wins_and_the_three_numbers_are_shown() {
    let four = (1..=4)
        .map(|n| link(&format!("P{n}"), &["SW"], &["WALL"], "BNC", "SDI"))
        .collect();
    let p = plan(&Inputs {
        traces: vec![trace("C-001", "SW", "WALL", "SDI", 10)],
        sheet: vec![sheet("S1", "SW", "WALL", "SDI", "3")],
        links: four,
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 4);
    assert_eq!(
        p.findings,
        [Finding::CountMismatch {
            from: "SW".into(),
            to: "WALL".into(),
            category: Category::Sdi,
            diagram: 4,
            sheet: 3,
            traced: 1,
            counted: 4,
        }]
    );
}

#[test]
fn equal_counts_raise_nothing() {
    let p = plan(&Inputs {
        sheet: vec![sheet("S1", "SW", "WALL", "SDI", "2")],
        links: vec![
            link("P1", &["SW"], &["WALL"], "BNC", "SDI"),
            link("P2", &["SW"], &["WALL"], "BNC", "SDI"),
        ],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 2);
    assert!(p.findings.is_empty());
}

#[test]
fn another_category_between_the_same_ends_is_another_cable() {
    let p = plan(&Inputs {
        traces: vec![trace("C-001", "SW", "PJ", "SDI", 10)],
        links: vec![link("P1", &["SW"], &["PJ"], "RJ45", "Ethernet")],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 2);
}

#[test]
fn a_trace_without_a_type_takes_the_category_of_the_diagram() {
    let p = plan(&Inputs {
        traces: vec![trace("C-001", "SW", "PJ", "", 10)],
        links: vec![link("P1", &["SW"], &["PJ"], "BNC", "SDI")],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 1);
    assert_eq!(p.cables[0].category, Category::Sdi);
    assert_eq!(p.cables[0].cable_type, None);
}

#[test]
fn records_without_both_ends_never_match_by_ends() {
    let p = plan(&Inputs {
        traces: vec![trace("C-001", "", "PJ", "SDI", 10)],
        sheet: vec![sheet("S1", "", "PJ", "SDI", "")],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 2);
}

#[test]
fn patches_with_one_cable_number_are_one_multicore() {
    let links = (1..=8)
        .map(|n| {
            numbered(
                "SNK-1",
                link(
                    &format!("P{n}"),
                    &["STAGEBOX"],
                    &["FOH"],
                    "XLR 3",
                    "Audio symétrique",
                ),
            )
        })
        .collect();
    let p = plan(&Inputs {
        links,
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 1);
    assert_eq!(p.cables[0].id, "SNK-1");
    assert_eq!(p.cables[0].links.len(), 8);
}

#[test]
fn a_cable_number_joins_records_with_other_end_names() {
    let p = plan(&Inputs {
        traces: vec![trace("C-001", "A", "B", "SDI", 10)],
        sheet: vec![sheet("V7", "X", "Y", "SDI", "")],
        links: vec![
            numbered("c-001", link("P1", &["Q"], &["R"], "BNC", "SDI")),
            numbered("V7", link("P2", &["S"], &["T"], "BNC", "SDI")),
        ],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 2);
    assert_eq!(p.cables.iter().filter(|c| c.links.len() == 1).count(), 2);
    // Joined, but the ends do not agree: worth a look.
    assert_eq!(codes(&p), ["NUMBER_ENDS_DIFFER", "NUMBER_ENDS_DIFFER"]);
}

#[test]
fn an_explicit_link_between_two_categories_is_reported() {
    let p = plan(&Inputs {
        traces: vec![trace("C-001", "A", "B", "HDMI", 10)],
        links: vec![numbered("C-001", link("P1", &["A"], &["B"], "BNC", "SDI"))],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 1);
    // The trace's type is the operator's: it wins.
    assert_eq!(p.cables[0].category, Category::Hdmi);
    assert_eq!(codes(&p), ["TYPE_CONFLICT"]);
}

#[test]
fn a_quantity_makes_that_many_cables_and_the_untraced_ones_share_the_path() {
    let mut s = sheet("S1", "SW", "WALL", "SDI", "3");
    s.routes = vec!["C-001".into()];
    s.length = "100'".into();
    let p = plan(&Inputs {
        traces: vec![trace("C-001", "X1", "X2", "SDI", 10)],
        sheet: vec![s],
        ..Default::default()
    });
    let ids: Vec<&str> = p.cables.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["C-001", "S1#2", "S1#3"]);
    assert_eq!(p.cables[0].path_of, None);
    assert_eq!(p.cables[1].path_of.as_deref(), Some("C-001"));
    assert_eq!(p.cables[2].path_of.as_deref(), Some("C-001"));
    assert!(
        p.cables
            .iter()
            .all(|c| c.sheet_length.as_deref() == Some("100'"))
    );
}

#[test]
fn one_route_linked_to_two_sheet_lines_is_two_cables_on_one_path() {
    let line = |id: &str| SheetLine {
        routes: vec!["C-001".into()],
        ..sheet(id, "SW", "WALL", "SDI", "")
    };
    let p = plan(&Inputs {
        traces: vec![trace("C-001", "SW", "WALL", "SDI", 10)],
        sheet: vec![line("S1"), line("S2")],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 2);
    assert_eq!(p.cables[0].trace.as_deref(), Some("C-001"));
    assert_eq!(p.cables[1].trace, None);
    assert_eq!(p.cables[1].path_of.as_deref(), Some("C-001"));
}

#[test]
fn a_shared_path_prefers_the_same_category_then_the_longest() {
    let p = plan(&Inputs {
        traces: vec![
            trace("C-001", "SW", "PJ", "SDI", 10),
            trace("C-002", "SW", "PJ", "SDI", 30),
            trace("C-003", "SW", "PJ", "Cat6", 90),
        ],
        links: vec![
            link("P1", &["SW"], &["PJ"], "BNC", "SDI"),
            link("P2", &["SW"], &["PJ"], "BNC", "SDI"),
            link("P3", &["SW"], &["PJ"], "BNC", "SDI"),
            link("P4", &["SW"], &["PJ"], "USB-C", "USB"),
        ],
        ..Default::default()
    });
    let of = |l: &str| p.cables.iter().find(|c| c.links == [l]).unwrap();
    assert_eq!(of("P3").path_of.as_deref(), Some("C-002"));
    assert_eq!(of("P4").path_of.as_deref(), Some("C-003"));
}

#[test]
fn an_unmeasured_trace_is_a_cable_but_never_a_path() {
    let p = plan(&Inputs {
        traces: vec![trace("C-001", "SW", "PJ", "SDI", 0)],
        links: vec![
            link("P1", &["SW"], &["PJ"], "BNC", "SDI"),
            link("P2", &["SW"], &["PJ"], "BNC", "SDI"),
        ],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 2);
    assert!(p.cables.iter().all(|c| c.path_of.is_none()));
}

#[test]
fn an_unreadable_or_huge_quantity_counts_one_and_is_reported() {
    let p = plan(&Inputs {
        sheet: vec![
            sheet("S1", "A", "B", "SDI", "deux"),
            sheet("S2", "A", "C", "SDI", "40000"),
            sheet("S3", "A", "D", "SDI", "0"),
        ],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 2);
    // A zero is what the sheet asks for, and is never silent.
    assert_eq!(
        codes(&p),
        [
            "QUANTITY_UNREADABLE",
            "QUANTITY_UNREADABLE",
            "QUANTITY_ZERO"
        ]
    );
}

#[test]
fn cables_only_on_the_diagram_and_only_elsewhere_may_be_the_same() {
    let p = plan(&Inputs {
        traces: vec![trace("C-001", "RACK", "PJ1", "SDI", 10)],
        links: vec![link("P1", &["Switcher"], &["Projector"], "BNC", "SDI")],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 2);
    assert_eq!(
        p.findings,
        [Finding::PossibleDouble {
            category: Category::Sdi,
            diagram: 1,
            sheet: 0,
            traced: 1,
            led: 0,
        }]
    );
}

#[test]
fn a_link_inside_one_rack_is_not_a_possible_double() {
    let mut l = link("P1", &["Switcher"], &["Router"], "BNC", "SDI");
    l.rack = Some("R1".into());
    let p = plan(&Inputs {
        traces: vec![trace("C-001", "RACK", "PJ1", "SDI", 10)],
        links: vec![l],
        ..Default::default()
    });
    assert!(p.findings.is_empty());
    assert_eq!(p.cables[1].rack.as_deref(), Some("R1"));
}

#[test]
fn the_department_follows_the_order_of_the_adr() {
    let d = |s: &str| Some(s.to_string());
    let dep = |i: Inputs| {
        let p = plan(&i);
        assert_eq!(p.cables.len(), 1);
        (p.cables[0].department.clone(), p.cables[0].department_from)
    };
    let base = link("P1", &["A"], &["B"], "BNC", "SDI");
    let mut t = trace("C-001", "A", "B", "SDI", 10);
    let mut s = sheet("S1", "A", "B", "SDI", "");
    t.department = d("lighting");
    s.department = d("audio");
    let l = DesignLink {
        from_department: d("scenic"),
        to_department: d("scenic"),
        ..base.clone()
    };
    let all = Inputs {
        traces: vec![t.clone()],
        sheet: vec![s.clone()],
        links: vec![l.clone()],
        ..Default::default()
    };
    assert_eq!(dep(all.clone()), (d("lighting"), DepartmentFrom::Trace));
    let mut no_trace = all.clone();
    no_trace.traces.clear();
    assert_eq!(dep(no_trace.clone()), (d("audio"), DepartmentFrom::Sheet));
    let mut only_link = no_trace;
    only_link.sheet.clear();
    assert_eq!(dep(only_link), (d("scenic"), DepartmentFrom::Devices));
    let one = |l: DesignLink| Inputs {
        links: vec![l],
        ..Default::default()
    };
    // Devices of two departments: the signal, then the category.
    let two = DesignLink {
        to_department: d("video"),
        from_department: d("audio"),
        signal_department: d("audio"),
        ..base.clone()
    };
    assert_eq!(dep(one(two)), (d("audio"), DepartmentFrom::Signal));
    assert_eq!(dep(one(base)), (d("video"), DepartmentFrom::Category));
    // A power cable is electrical even between two video devices.
    let power = DesignLink {
        from_department: d("video"),
        to_department: d("video"),
        ..link("P1", &["A"], &["B"], "powerCON", "Alimentation")
    };
    assert_eq!(dep(one(power)), (d("electrical"), DepartmentFrom::Power));
    assert_eq!(
        dep(one(link("P1", &["A"], &["B"], "RJ45", "Ethernet"))),
        (None, DepartmentFrom::Nothing)
    );
}

#[test]
fn matching_prefers_a_cable_of_the_same_department() {
    let mut a = trace("C-001", "R", "S", "Cat6", 10);
    let mut v = trace("C-002", "R", "S", "Cat6", 20);
    a.department = Some("audio".into());
    v.department = Some("video".into());
    let l = DesignLink {
        signal_department: Some("video".into()),
        ..link("P1", &["R"], &["S"], "RJ45", "Ethernet")
    };
    let p = plan(&Inputs {
        traces: vec![a, v],
        links: vec![l],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 2);
    assert!(p.cables[0].links.is_empty());
    assert_eq!(p.cables[1].links, ["P1"]);
}

#[test]
fn led_wall_cables_are_listed_as_they_are() {
    let p = plan(&Inputs {
        led: vec![LedCable {
            key: "d:0:1".into(),
            from: "XD 1A".into(),
            to: "1.1".into(),
            cable_type: "Cat".into(),
            category: Category::Network,
            department: "video".into(),
        }],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 1);
    let c = &p.cables[0];
    assert_eq!(
        (c.id.as_str(), c.led.as_deref()),
        ("LED d:0:1", Some("d:0:1"))
    );
    assert_eq!(c.department.as_deref(), Some("video"));
    assert_eq!(c.department_from, DepartmentFrom::LedWall);
}

#[test]
fn the_same_inputs_give_the_same_plan() {
    let i = Inputs {
        traces: vec![
            trace("C-001", "A", "B", "SDI", 10),
            trace("C-002", "A", "B", "", 10),
        ],
        sheet: vec![sheet("S1", "B", "A", "SDI", "4")],
        links: vec![link("P1", &["A"], &["B"], "BNC", "SDI")],
        ..Default::default()
    };
    let (a, b) = (plan(&i), plan(&i));
    assert_eq!(a.cables, b.cables);
    assert_eq!(a.findings, b.findings);
}

fn flow(l: DesignLink) -> DesignLink {
    DesignLink {
        origin: Origin::SignalFlow,
        ..l
    }
}

fn ids(p: &Plan) -> Vec<&str> {
    p.cables.iter().map(|c| c.id.as_str()).collect()
}

#[test]
fn one_number_on_patches_between_other_devices_is_two_cables() {
    let p = plan(&Inputs {
        links: vec![
            numbered("1", link("P1", &["A"], &["B"], "BNC", "SDI")),
            numbered("1", link("P2", &["C"], &["D"], "BNC", "SDI")),
        ],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 2);
    assert_ne!(p.cables[0].id, p.cables[1].id);
    assert_eq!(codes(&p), ["NUMBER_ENDS_DIFFER"]);
}

#[test]
fn a_number_never_joins_two_places_and_two_types() {
    // Sheet line 1 is an audio cable elsewhere; the patch "1" is not it.
    let p = plan(&Inputs {
        sheet: vec![sheet("1", "FOH", "STAGE", "XLR3", "")],
        links: vec![numbered("1", link("P1", &["CAM"], &["SW"], "BNC", "SDI"))],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 2);
    assert_ne!(p.cables[0].id, p.cables[1].id);
    assert_eq!(codes(&p), ["NUMBER_ENDS_DIFFER"]);
}

#[test]
fn a_patch_and_a_signal_flow_link_are_two_views_of_one_cable() {
    let patch = |l: &str| link(l, &["SW"], &["PJ"], "BNC", "SDI");
    let p = plan(&Inputs {
        links: vec![patch("P1"), flow(numbered("V1", patch("F1")))],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 1);
    assert_eq!(p.cables[0].id, "V1");
    assert!(p.findings.is_empty(), "{:?}", p.findings);
    // The higher of the two views.
    let p = plan(&Inputs {
        links: vec![patch("P1"), patch("P2"), flow(patch("F1"))],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 2);
}

#[test]
fn sources_that_give_other_types_between_the_same_ends_are_reported() {
    let p = plan(&Inputs {
        sheet: vec![sheet("S1", "SW", "PJ", "P4", "")],
        links: vec![link("P1", &["SW"], &["PJ"], "BNC", "SDI")],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 2);
    assert_eq!(
        p.findings,
        [Finding::TypesDiffer {
            from: "SW".into(),
            to: "PJ".into(),
            diagram: 1,
            sheet: 1,
            traced: 0,
            counted: 2,
        }]
    );
    // One source that knows both types is no doubt at all.
    let p = plan(&Inputs {
        traces: vec![trace("C-001", "SW", "PJ", "SDI", 10)],
        links: vec![
            link("P1", &["SW"], &["PJ"], "BNC", "SDI"),
            link("P2", &["SW"], &["PJ"], "RJ45", "Ethernet"),
        ],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 2);
    assert!(p.findings.is_empty(), "{:?}", p.findings);
}

#[test]
fn a_sheet_type_may_be_known_by_its_connector() {
    let mut s = sheet("S1", "SW", "PJ", "House cable", "");
    s.connector = Some("BNC".into());
    let p = plan(&Inputs {
        sheet: vec![s],
        links: vec![link("P1", &["SW"], &["PJ"], "BNC", "SDI")],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 1);
    assert_eq!(p.cables[0].category, Category::Sdi);
}

#[test]
fn sheet_only_and_trace_only_cables_may_be_the_same() {
    let p = plan(&Inputs {
        traces: vec![trace("C-001", "RACK-01", "PJ-01", "", 10)],
        sheet: vec![sheet("V1", "Projector 1", "Rack", "SDI", "")],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 2);
    // The trace has no type: it can be any cable of the sheet.
    assert_eq!(
        p.findings,
        [Finding::PossibleDouble {
            category: Category::Unknown,
            diagram: 0,
            sheet: 1,
            traced: 1,
            led: 0,
        }]
    );
}

#[test]
fn led_wall_cables_on_the_diagram_may_be_doubles() {
    let led = LedCable {
        key: "d:0:1".into(),
        category: Category::Network,
        ..Default::default()
    };
    let p = plan(&Inputs {
        links: vec![link("P1", &["PROC"], &["XD"], "RJ45", "Ethernet")],
        led: vec![led.clone()],
        ..Default::default()
    });
    assert_eq!(
        p.findings,
        [Finding::PossibleDouble {
            category: Category::Network,
            diagram: 1,
            sheet: 0,
            traced: 0,
            led: 1,
        }]
    );
    let p = plan(&Inputs {
        led: vec![led],
        ..Default::default()
    });
    assert!(p.findings.is_empty());
}

#[test]
fn accents_and_dashes_do_not_split_a_name_but_another_number_does() {
    let one = |a: &str, b: &str| {
        plan(&Inputs {
            sheet: vec![sheet("S1", a, "PJ", "SDI", "")],
            links: vec![link("P1", &[b], &["PJ"], "BNC", "SDI")],
            ..Default::default()
        })
        .cables
        .len()
    };
    assert_eq!(one("Régie", "regie"), 1);
    assert_eq!(one("Re\u{301}gie", "Régie"), 1);
    assert_eq!(one("RACK-01", "rack 01"), 1);
    assert_eq!(one("RACK-01", "RACK-1"), 2);
    assert_eq!(one("RACK-01", "RACK-011"), 2);
}

#[test]
fn an_untraced_piece_follows_the_longest_linked_route() {
    let mut s = sheet("S1", "SW", "WALL", "SDI", "3");
    s.routes = vec!["C-001".into(), "C-002".into()];
    let p = plan(&Inputs {
        traces: vec![
            trace("C-001", "A", "B", "SDI", 10),
            trace("C-002", "A", "B", "SDI", 30),
        ],
        sheet: vec![s],
        ..Default::default()
    });
    assert_eq!(p.cables[2].path_of.as_deref(), Some("C-002"));
}

#[test]
fn a_name_carried_by_two_devices_never_lends_a_path() {
    let p = plan(&Inputs {
        traces: vec![trace("C-001", "SW", "X1", "SDI", 10)],
        links: vec![
            link("P1", &["SW"], &["X1", "Projector"], "BNC", "SDI"),
            link("P2", &["SW"], &["X2", "Projector"], "BNC", "SDI"),
        ],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 2);
    assert_eq!(p.cables[1].links, ["P2"]);
    assert_eq!(p.cables[1].path_of, None);
    assert_eq!(
        p.findings.iter().find(|f| f.code() == "AMBIGUOUS_NAME"),
        Some(&Finding::AmbiguousName {
            name: "Projector".into()
        })
    );
}

#[test]
fn the_sheet_count_is_the_quantity_it_states() {
    let mut s = sheet("S1", "SW", "PJ", "SDI", "1");
    s.routes = vec!["C-001".into(), "C-002".into()];
    let i = |s: SheetLine| Inputs {
        traces: vec![
            trace("C-001", "SW", "PJ", "SDI", 10),
            trace("C-002", "SW", "PJ", "SDI", 10),
        ],
        sheet: vec![s],
        ..Default::default()
    };
    let p = plan(&i(s.clone()));
    assert_eq!(p.cables.len(), 2);
    assert!(
        matches!(
            p.findings[..],
            [Finding::CountMismatch {
                sheet: 1,
                traced: 2,
                counted: 2,
                ..
            }]
        ),
        "{:?}",
        p.findings
    );
    // A blank quantity states nothing: its routes say how many.
    s.quantity.clear();
    assert!(plan(&i(s)).findings.is_empty());
}

#[test]
fn typed_records_are_matched_before_untyped_ones() {
    let i = |traces| Inputs {
        traces,
        sheet: vec![
            sheet("S1", "A", "B", "SDI", ""),
            sheet("S2", "A", "B", "HDMI", ""),
        ],
        ..Default::default()
    };
    let (any, sdi) = (
        trace("C-001", "A", "B", "", 10),
        trace("C-002", "A", "B", "SDI", 10),
    );
    for t in [vec![any.clone(), sdi.clone()], vec![sdi, any]] {
        let p = plan(&i(t));
        assert_eq!(ids(&p), ["C-002", "C-001"]);
        assert_eq!(p.cables[1].category, Category::Hdmi);
    }
}

#[test]
fn a_signal_word_alone_does_not_split_a_cable_the_patch_describes() {
    let p = plan(&Inputs {
        links: vec![
            link("P1", &["SW"], &["PJ"], "RJ45", "Données LED"),
            flow(numbered(
                "V1",
                link("F1", &["SW"], &["PJ"], "", "Données LED"),
            )),
        ],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 1);
    assert_eq!(p.cables[0].category, Category::Network);
    assert!(p.findings.is_empty(), "{:?}", p.findings);
}

#[test]
fn a_signal_word_that_joins_another_type_is_said() {
    let timecode = |n: &str| flow(numbered(n, link(n, &["SW"], &["PJ"], "", "Timecode")));
    let p = plan(&Inputs {
        traces: vec![trace("C-001", "SW", "PJ", "SDI", 10)],
        links: vec![timecode("V1")],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 1);
    assert_eq!(
        p.findings,
        [Finding::TypeConflict {
            id: "C-001".into(),
            used: Category::Sdi,
            diagram: Category::Other("Timecode".into()),
        }]
    );
    // It takes the cable of that name when there is one.
    let p = plan(&Inputs {
        sheet: vec![
            sheet("A-1", "SW", "PJ", "SDI", "1"),
            sheet("A-2", "SW", "PJ", "Timecode", "1"),
        ],
        links: vec![timecode("V1")],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 2);
    assert_eq!(p.cables[1].links, ["V1"]);
}

#[test]
fn a_signal_word_under_other_names_is_compared_with_every_type() {
    let p = plan(&Inputs {
        links: vec![
            link("P1", &["PROC"], &["XD"], "RJ45", "Données LED"),
            flow(link("F1", &["PRC"], &["XD1"], "", "Données LED")),
        ],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 2);
    assert_eq!(codes(&p), ["POSSIBLE_DOUBLE"]);
}

#[test]
fn the_two_views_of_the_design_are_compared_like_two_sources() {
    // Other types between the same ends.
    let p = plan(&Inputs {
        links: vec![
            link("P1", &["SW"], &["PJ"], "DVI-D", "HDMI/DVI"),
            flow(link("F1", &["SW"], &["PJ"], "", "HDMI/DVI")),
        ],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 2);
    assert_eq!(codes(&p), ["TYPES_DIFFER"]);
    // Other names.
    let p = plan(&Inputs {
        links: vec![
            link("P1", &["Switcher"], &["Projector"], "BNC", "SDI"),
            flow(numbered("V1", link("F1", &["SW"], &["VP"], "", "SDI"))),
        ],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 2);
    assert_eq!(
        p.findings,
        [Finding::PossibleDouble {
            category: Category::Sdi,
            diagram: 2,
            sheet: 0,
            traced: 0,
            led: 0,
        }]
    );
}

#[test]
fn a_number_goes_first_to_the_link_whose_ends_agree() {
    let far = |l: &str| numbered("C-001", link(l, &["C"], &["D"], "BNC", "SDI"));
    let near = |l: &str| numbered("C-001", link(l, &["A"], &["B"], "BNC", "SDI"));
    for links in [vec![far("P1"), near("P2")], vec![near("P1"), far("P2")]] {
        let p = plan(&Inputs {
            traces: vec![trace("C-001", "A", "B", "SDI", 10)],
            links,
            ..Default::default()
        });
        assert_eq!(p.cables.len(), 2);
        assert_eq!(codes(&p), ["NUMBER_ENDS_DIFFER"]);
    }
}

#[test]
fn a_zero_quantity_says_how_many_cables_its_routes_keep() {
    let mut s = sheet("S1", "A", "B", "SDI", "0");
    s.routes = vec!["C-001".into()];
    let p = plan(&Inputs {
        traces: vec![trace("C-001", "A", "B", "SDI", 10)],
        sheet: vec![s, sheet("S2", "A", "C", "SDI", "0")],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 1);
    let zero = |id: &str, kept| Finding::QuantityZero {
        cable_id: id.into(),
        kept,
    };
    assert_eq!(p.findings, [zero("S1", 1), zero("S2", 0)]);
}

#[test]
fn an_unlisted_type_is_one_category_however_it_is_written() {
    let p = plan(&Inputs {
        traces: vec![trace("C-001", "CAM", "CCU", "Triax", 10)],
        sheet: vec![sheet("V1", "CAM", "CCU", "TRIAX", "")],
        links: vec![flow(link("F1", &["CAM"], &["CCU"], "", " triax "))],
        ..Default::default()
    });
    assert_eq!(p.cables.len(), 1);
    assert!(p.findings.is_empty(), "{:?}", p.findings);
    let [a, b] = ["Triax", "TRIAX"].map(|n| Category::Other(n.into()));
    assert_eq!(a.key(), b.key());
}
