//! Golden tests: expected values derived by hand. Synthetic data only.

use cablepath_domain::Length;
use cablepath_rigging::camera::*;
use cablepath_rigging::load::*;
use cablepath_rigging::projector::*;
use cablepath_rigging::*;

fn mm(v: i64) -> Length {
    Length::from_mm(v).unwrap()
}

fn lens() -> Lens {
    Lens {
        name: "Synthetic 1.5-2.0".into(),
        throw_min_milli: 1500,
        throw_max_milli: 2000,
        shift_up_milli: Some(500),
        shift_down_milli: Some(300),
        shift_side_milli: Some(100),
        source: "synthetic".into(),
    }
}

#[test]
fn throw_distance_for_a_4m_image() {
    // 4000 mm wide: 6000 mm at 1.5:1, 8000 mm at 2.0:1.
    let r = throw_range_for_width(&lens(), mm(4000)).unwrap();
    assert_eq!(r.distance_min, mm(6000));
    assert_eq!(r.distance_max, mm(8000));
}

#[test]
fn width_range_at_8m() {
    // 8000/2.0 = 4000 wide, 8000/1.5 = 5333.333 mm wide; 16:9 heights 2250 and 3000.
    let r = width_range_at(&lens(), mm(8000), Aspect::SIXTEEN_NINE).unwrap();
    assert_eq!(r.width_min, mm(4000));
    assert_eq!(r.width_max.um(), 5_333_333);
    assert_eq!(r.height_min, mm(2250));
    assert_eq!(r.height_max.um(), 3_000_000);
}

#[test]
fn fit_in_and_out_of_range() {
    let ok = fit(&lens(), Aspect::SIXTEEN_NINE, mm(7500), mm(4000)).unwrap();
    assert_eq!(ok.required_throw_milli, 1875);
    assert!(ok.in_range);
    assert_eq!(ok.image_height, mm(2250));
    let short = fit(&lens(), Aspect::SIXTEEN_NINE, mm(5000), mm(4000)).unwrap();
    assert_eq!(short.required_throw_milli, 1250);
    assert!(!short.in_range);
}

#[test]
fn invalid_inputs_are_refused() {
    let mut bad = lens();
    bad.throw_max_milli = 1000;
    assert!(matches!(
        throw_range_for_width(&bad, mm(1000)),
        Err(Unresolved::Invalid(_))
    ));
    assert!(fit(&lens(), Aspect { w: 0, h: 9 }, mm(1000), mm(1000)).is_err());
    assert!(fit(&lens(), Aspect::SIXTEEN_NINE, mm(0), mm(1000)).is_err());
}

#[test]
fn lens_shift_checks() {
    let (w, h) = (mm(4000), mm(2250));
    // Up allowed 50% of 2250 = 1125 mm.
    match check_shift(&lens(), w, h, 1_000_000, 0) {
        ShiftCheck::Within {
            margin_um,
            combined_shift_unchecked,
        } => {
            assert_eq!(margin_um, 125_000);
            assert!(!combined_shift_unchecked);
        }
        o => panic!("{o:?}"),
    }
    // Down allowed 30% = 675 mm; 700 mm is 25 mm over.
    assert_eq!(
        check_shift(&lens(), w, h, -700_000, 0),
        ShiftCheck::Exceeds {
            axis: "vertical down",
            by_um: 25_000
        }
    );
    // Side allowed 10% of 4000 = 400 mm; both axes flag the combined limit.
    match check_shift(&lens(), w, h, 500_000, 400_000) {
        ShiftCheck::Within {
            margin_um,
            combined_shift_unchecked,
        } => {
            assert_eq!(margin_um, 0);
            assert!(combined_shift_unchecked);
        }
        o => panic!("{o:?}"),
    }
    // A missing rating is unresolved, never assumed.
    let mut l = lens();
    l.shift_down_milli = None;
    assert!(matches!(
        check_shift(&l, w, h, -1, 0),
        ShiftCheck::Unresolved(Unresolved::Missing(_))
    ));
    // No offset needs no shift data.
    assert!(matches!(
        check_shift(&l, w, h, 0, 0),
        ShiftCheck::Within { .. }
    ));
}

fn cam() -> Camera {
    Camera {
        name: "Synthetic S35".into(),
        sensor_w: mm(24),
        sensor_h: mm(13),
        focal_min: mm(20),
        focal_max: mm(120),
        source: "synthetic".into(),
    }
}

#[test]
fn camera_cone_at_10m() {
    // wide: 24 x 10000 / 20 = 12000 mm by 6500 mm; tight: 2000 mm by 1083.333 mm.
    let c = cone_at(&cam(), mm(10_000)).unwrap();
    assert_eq!(c.wide.width, mm(12_000));
    assert_eq!(c.wide.height, mm(6_500));
    assert_eq!(c.tight.width, mm(2_000));
    assert_eq!(c.tight.height.um(), 1_083_333);
    assert_eq!(
        min_distance_for_width(&cam(), mm(50), mm(6_000)).unwrap(),
        mm(12_500)
    );
    assert!(min_distance_for_width(&cam(), mm(10), mm(6_000)).is_err());
    let mut bad = cam();
    bad.sensor_w = Length::ZERO;
    assert!(matches!(
        cone_at(&bad, mm(1000)),
        Err(Unresolved::Missing(_))
    ));
}

fn item(label: &str, kg: Option<i64>, qty: u32, pos_mm: i64) -> LoadItem {
    LoadItem {
        label: label.into(),
        weight_g: kg.map(|k| k * 1000),
        quantity: qty,
        position: mm(pos_mm),
        source: "synthetic".into(),
    }
}

fn hoist(label: &str, pos_mm: i64, wll_kg: Option<i64>) -> Hoist {
    Hoist {
        label: label.into(),
        position: mm(pos_mm),
        wll_g: wll_kg.map(|k| k * 1000),
    }
}

fn group(items: Vec<LoadItem>, hoists: Vec<Hoist>, factor: u32) -> Group {
    Group {
        label: "Upstage truss".into(),
        items,
        hoists,
        factor_milli: factor,
        distribution: Distribution::Statics,
    }
}

#[test]
fn two_hoists_lever_rule() {
    // 100 kg at 1 m on a 4 m span, hoists at 0 and 4 m: R2 = 25 kg, R1 = 75 kg.
    // Truss 12 kg/m x 4 m = 48 kg at 2 m: 24 kg each. Totals 148 kg; 99 and 49.
    let truss = LoadItem::truss("Truss", Some(12_000), mm(0), mm(4000), "synthetic");
    assert_eq!(truss.weight_g, Some(48_000));
    assert_eq!(truss.position, mm(2000));
    let g = group(
        vec![item("Fixture", Some(100), 1, 1000), truss],
        vec![hoist("H1", 0, Some(250)), hoist("H2", 4000, Some(60))],
        1000,
    );
    let e = estimate(&g);
    assert!(e.unresolved.is_empty());
    assert_eq!(e.total_g, 148_000);
    assert_eq!(e.reactions[0].static_g, 99_000);
    assert_eq!(e.reactions[1].static_g, 49_000);
    assert_eq!(e.reactions[0].utilisation_milli, Some(396));
    assert_eq!(e.reactions[1].utilisation_milli, Some(817));
    assert_eq!(e.reactions[1].over_wll, Some(false));
    assert!(e.notice_en.contains("not an engineering calculation"));
    assert_eq!(e.engine_version, ENGINE_VERSION);
}

#[test]
fn factor_pushes_a_hoist_over_its_rating() {
    let g = group(
        vec![item("Fixture", Some(100), 1, 1000)],
        vec![hoist("H1", 0, Some(100)), hoist("H2", 4000, Some(30))],
        1250, // 25 kg x 1.25 = 31.25 kg > 30 kg
    );
    let e = estimate(&g);
    assert_eq!(e.reactions[1].factored_g, 31_250);
    assert_eq!(e.reactions[1].over_wll, Some(true));
    assert_eq!(e.reactions[1].utilisation_milli, Some(1042));
}

#[test]
fn load_outside_the_span_flags_uplift() {
    // 10 kg at 6 m, hoists at 0 and 4 m: R2 = 15 kg, R1 = -5 kg (uplift).
    let g = group(
        vec![item("Overhang", Some(10), 1, 6000)],
        vec![hoist("H1", 0, Some(100)), hoist("H2", 4000, Some(100))],
        1000,
    );
    let e = estimate(&g);
    assert_eq!(e.reactions[0].static_g, -5_000);
    assert!(e.reactions[0].uplift);
    assert!(!e.reactions[1].uplift);
}

#[test]
fn missing_evidence_stays_unresolved() {
    let g = group(
        vec![item("Mystery", None, 1, 0)],
        vec![hoist("H1", 0, None)],
        1000,
    );
    let e = estimate(&g);
    assert!(matches!(e.unresolved[0], Unresolved::Missing(_)));
    assert!(e.reactions.is_empty());
    // No rating: the load is still reported, the check is not.
    let g = group(
        vec![item("Box", Some(5), 2, 0)],
        vec![hoist("H1", 0, None)],
        1000,
    );
    let e = estimate(&g);
    assert_eq!(e.reactions[0].static_g, 10_000);
    assert_eq!(e.reactions[0].utilisation_milli, None);
    assert_eq!(e.reactions[0].over_wll, None);
}

#[test]
fn three_hoists_need_an_engineer_unless_equal_share_is_stated() {
    let hs = vec![
        hoist("A", 0, Some(100)),
        hoist("B", 2000, Some(100)),
        hoist("C", 4000, Some(100)),
    ];
    let mut g = group(vec![item("Load", Some(100), 1, 1000)], hs, 1000);
    let e = estimate(&g);
    assert!(matches!(e.unresolved[0], Unresolved::NeedsEngineer(_)));
    assert!(e.reactions.is_empty());
    g.distribution = Distribution::EqualShare;
    let e = estimate(&g);
    assert_eq!(e.method, "equal share (assumption stated by reviewer)");
    assert_eq!(e.reactions.len(), 3);
    assert_eq!(e.reactions[0].static_g, 33_334); // 100000 g / 3, rounded up
}

#[test]
fn bad_factor_and_coincident_hoists_are_invalid() {
    let g = group(
        vec![item("L", Some(1), 1, 0)],
        vec![hoist("A", 0, None), hoist("B", 0, None)],
        900,
    );
    let e = estimate(&g);
    assert_eq!(e.unresolved.len(), 2);
    assert!(
        estimate(&group(vec![], vec![], 1000))
            .unresolved
            .iter()
            .any(|u| matches!(u, Unresolved::Missing(_)))
    );
}

#[test]
fn reaction_order_follows_hoist_order_when_hoists_are_listed_right_to_left() {
    // Same case as the lever-rule test with hoists given as H2 then H1.
    let g = group(
        vec![item("Fixture", Some(100), 1, 1000)],
        vec![hoist("H2", 4000, None), hoist("H1", 0, None)],
        1000,
    );
    let e = estimate(&g);
    assert_eq!(e.reactions[0].hoist, "H2");
    assert_eq!(e.reactions[0].static_g, 25_000);
    assert_eq!(e.reactions[1].static_g, 75_000);
}
