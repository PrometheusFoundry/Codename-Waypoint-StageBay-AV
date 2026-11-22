//! Golden tests for the measurement service (spec 7A, ADR-0004). Every
//! expected value is hand-calculated from the exact factors
//! 1 in = 25 400 um, 1 ft = 304 800 um, 1 yd = 914 400 um. Synthetic data.

use cablepath_domain::measure::*;
use cablepath_domain::*;

const M: i64 = 1_000_000;
const FT: i64 = 304_800;
const IN: i64 = 25_400;

fn um(input: &str) -> i64 {
    parse_length(input, None)
        .unwrap_or_else(|e| panic!("{input:?}: {e}"))
        .length
        .um()
}

fn err(input: &str) -> LengthParseError {
    parse_length(input, None).expect_err(input)
}

fn fmt(um: i64, f: LengthFormat) -> String {
    format_length(um, &f).text
}

// ------------------------------------------------------------- parsing

#[test]
fn metric_inputs() {
    assert_eq!(um("24.6 m"), 24_600_000);
    assert_eq!(um("24,6 m"), 24_600_000);
    assert_eq!(um("24.6m"), 24_600_000);
    assert_eq!(um("5000 mm"), 5 * M);
    assert_eq!(um("5000mm"), 5 * M);
    assert_eq!(um("2.5 cm"), 25_000);
    assert_eq!(um("0.3 km"), 300 * M);
    assert_eq!(um("10 metres"), 10 * M);
    assert_eq!(um("10 mètres"), 10 * M);
    assert_eq!(um("1.5 M"), 1_500_000);
}

#[test]
fn imperial_inputs() {
    assert_eq!(um("25 ft"), 25 * FT);
    assert_eq!(um("25'"), 25 * FT);
    assert_eq!(um("25 ft."), 25 * FT);
    assert_eq!(um("20 feet"), 20 * FT);
    assert_eq!(um("20 pieds"), 20 * FT);
    assert_eq!(um("120 in"), 120 * IN);
    assert_eq!(um("120\""), 120 * IN);
    assert_eq!(um("120 po"), 120 * IN);
    assert_eq!(um("3 yd"), 2_743_200);
    assert_eq!(um("80.71 ft"), 24_600_408);
    assert_eq!(um("3,5'"), 1_066_800);
    assert_eq!(um("3/4\""), 19_050);
}

#[test]
fn feet_and_inches_compounds() {
    // 80' 8" = 968 in = 24 587 200 um.
    for s in [
        "80' 8\"",
        "80'8\"",
        "80 ft 8 in",
        "80'-8\"",
        "80\u{2019} 8\u{201d}",
        "80\u{2032} 8\u{2033}",
        "80' 8''",
    ] {
        assert_eq!(um(s), 24_587_200, "{s}");
    }
    // 80' 8 3/8" = 968.375 in = 24 596 725 um.
    for s in [
        "80' 8 3/8\"",
        "80'-8 3/8\"",
        "80 ft 8-3/8 in",
        "80 ft 8 3/8 in",
    ] {
        assert_eq!(um(s), 24_596_725, "{s}");
    }
    assert_eq!(um("8 3/8 in"), 212_725);
    assert_eq!(um("3' 6 1/2\""), 42 * IN + IN / 2);
}

#[test]
fn bare_number_uses_the_default_unit_only_when_given() {
    assert_eq!(err("10"), LengthParseError::MissingUnit);
    let p = parse_length("10", Some(LinearUnit::Foot)).unwrap();
    assert_eq!(p.length.um(), 10 * FT);
    assert_eq!(p.unit, LinearUnit::Foot);
    let p = parse_length("10", Some(LinearUnit::Metre)).unwrap();
    assert_eq!(p.length.um(), 10 * M);
    // An explicit unit wins over the default (7A section 7).
    let p = parse_length("25 ft", Some(LinearUnit::Metre)).unwrap();
    assert_eq!(p.length.um(), 25 * FT);
    assert_eq!(p.unit, LinearUnit::Foot);
}

#[test]
fn source_text_and_unit_are_kept() {
    let p = parse_length("  80' 8 3/8\" ", None).unwrap();
    assert_eq!(p.entered, "80' 8 3/8\"");
    assert_eq!(p.unit, LinearUnit::Foot);
    assert!(p.exact);
}

#[test]
fn sub_micrometre_inputs_are_flagged_not_hidden() {
    // 1/32 in = 793.75 um -> 794 (nearest), marked inexact.
    let p = parse_length("1/32\"", None).unwrap();
    assert_eq!(p.length.um(), 794);
    assert!(!p.exact);
    // 1/16 in = 1 587.5 um -> 1 588 (half up), inexact.
    let p = parse_length("1/16 in", None).unwrap();
    assert_eq!(p.length.um(), 1_588);
    assert!(!p.exact);
    assert!(parse_length("1/8 in", None).unwrap().exact);
}

#[test]
fn ambiguous_or_wrong_inputs_are_refused() {
    assert_eq!(err(""), LengthParseError::Empty);
    assert_eq!(err("   "), LengthParseError::Empty);
    assert_eq!(err("-3 ft"), LengthParseError::Negative);
    assert_eq!(err("1 m 6 in"), LengthParseError::MixedSystems);
    assert!(matches!(err("3.5' 6\""), LengthParseError::Ambiguous(_)));
    assert!(matches!(err("4' 13\""), LengthParseError::Ambiguous(_)));
    assert!(matches!(err("4' 12\""), LengthParseError::Ambiguous(_)));
    assert!(matches!(err("80' 8"), LengthParseError::Ambiguous(_)));
    assert!(matches!(err("1 m 50 cm"), LengthParseError::Ambiguous(_)));
    assert!(matches!(err("3 ft 2 ft"), LengthParseError::Ambiguous(_)));
    assert!(matches!(err("1,500.5 m"), LengthParseError::Ambiguous(_)));
    assert_eq!(
        err("3 furlongs"),
        LengthParseError::UnknownUnit("furlongs".into())
    );
    assert!(matches!(err("ft"), LengthParseError::Malformed(_)));
    assert!(matches!(err("12 3/2 in"), LengthParseError::Malformed(_)));
    assert!(matches!(err("1/0 in"), LengthParseError::Malformed(_)));
    assert!(matches!(err("1.2.3 m"), LengthParseError::Malformed(_)));
    assert!(matches!(
        err("3 ft 2 in 1 in"),
        LengthParseError::Malformed(_)
    ));
    assert_eq!(err("10000000 km"), LengthParseError::OutOfRange);
    // Every refusal has a readable message.
    assert!(err("1 m 6 in").to_string().contains("mélangées"));
}

// ---------------------------------------------------------- formatting

#[test]
fn spec_example_24_6_m_in_every_style() {
    let x = 24_600_000;
    let f = LengthFormat::METRES_MM;
    assert_eq!(fmt(x, f), "24.600 m");
    assert!(format_length(x, &f).exact);
    assert_eq!(
        fmt(x, f.with_style(LengthStyle::Millimetres).with_decimals(0)),
        "24600 mm"
    );
    assert_eq!(
        fmt(x, f.with_style(LengthStyle::Centimetres).with_decimals(1)),
        "2460.0 cm"
    );
    // 24.6 m = 80.70866... ft = 968.50394... in.
    let n = f
        .with_rounding(Rounding::Nearest)
        .with_notation(ImperialNotation::Words);
    assert_eq!(
        fmt(x, n.with_style(LengthStyle::DecimalFeet).with_decimals(2)),
        "80.71 ft"
    );
    assert_eq!(
        fmt(x, n.with_style(LengthStyle::DecimalInches).with_decimals(2)),
        "968.50 in"
    );
    assert_eq!(
        fmt(
            x,
            n.with_style(LengthStyle::FeetDecimalInches)
                .with_decimals(1)
        ),
        "80 ft 8.5 in"
    );
    assert_eq!(
        fmt(
            x,
            n.with_style(LengthStyle::FeetFractionalInches)
                .with_fraction(8)
        ),
        "80 ft 8 1/2 in"
    );
    // Project default: 1/16 in rounded up (968.504 in -> 968 9/16 in).
    let d = format_length(x, &LengthFormat::FEET_INCHES_16);
    assert_eq!(d.text, "80' 8 9/16\"");
    assert!(!d.exact);
    assert_eq!(d.marked(), "80' 8 9/16\"\u{2191}");
}

#[test]
fn rounding_modes_apply_to_the_display_only() {
    let x = 24_600_000;
    let f = LengthFormat::METRES_MM
        .with_style(LengthStyle::DecimalFeet)
        .with_decimals(2)
        .with_notation(ImperialNotation::Words);
    assert_eq!(fmt(x, f.with_rounding(Rounding::Up)), "80.71 ft");
    assert_eq!(fmt(x, f.with_rounding(Rounding::Down)), "80.70 ft");
    assert_eq!(fmt(x, f.with_rounding(Rounding::Nearest)), "80.71 ft");
    let r = format_length(x, &f.with_rounding(Rounding::Nearest));
    assert_eq!(r.marker(), "\u{2248}");
    assert_eq!(
        format_length(x, &f.with_rounding(Rounding::Down)).marker(),
        "\u{2193}"
    );
}

#[test]
fn fraction_precisions() {
    // 968.50394 in.
    let x = 24_600_000;
    let base = LengthFormat::FEET_INCHES_16.with_rounding(Rounding::Nearest);
    assert_eq!(fmt(x, base.with_fraction(2)), "80' 8 1/2\"");
    assert_eq!(fmt(x, base.with_fraction(4)), "80' 8 1/2\"");
    assert_eq!(fmt(x, base.with_fraction(32)), "80' 8 1/2\"");
    assert_eq!(fmt(x, base.with_fraction(64)), "80' 8 1/2\"");
    // Up to 1/32: 968.50394 * 32 = 30992.13 -> 30993/32 = 968 17/32.
    assert_eq!(
        fmt(x, base.with_rounding(Rounding::Up).with_fraction(32)),
        "80' 8 17/32\""
    );
    // Fractional inches only.
    assert_eq!(
        fmt(x, base.with_style(LengthStyle::FractionalInches)),
        "968 1/2\""
    );
    assert_eq!(
        fmt(19_050, base.with_style(LengthStyle::FractionalInches)),
        "3/4\""
    );
    // Unsupported denominators fall back to 1/16.
    assert_eq!(
        fmt(x, base.with_fraction(10)),
        fmt(x, base.with_fraction(16))
    );
}

#[test]
fn carries_into_the_next_foot() {
    // 11 63/64 in rounded up to 1/16 is 12 in -> 1' 0".
    let x = 12 * IN - 100;
    assert_eq!(fmt(x, LengthFormat::FEET_INCHES_16), "1' 0\"");
    assert_eq!(fmt(0, LengthFormat::FEET_INCHES_16), "0' 0\"");
    assert_eq!(fmt(-1_588, LengthFormat::FEET_INCHES_16), "-0' 0 1/8\"");
}

#[test]
fn yards_and_kilometres() {
    let f = LengthFormat::METRES_MM.with_decimals(2);
    assert_eq!(fmt(2_743_200, f.with_style(LengthStyle::Yards)), "3.00 yd");
    assert_eq!(
        fmt(1_250 * M, f.with_style(LengthStyle::Kilometres)),
        "1.25 km"
    );
}

#[test]
fn every_style_states_its_unit() {
    for style in LengthStyle::ALL {
        for notation in [ImperialNotation::Primes, ImperialNotation::Words] {
            let t = fmt(
                12_345_678,
                LengthFormat::FEET_INCHES_16
                    .with_style(style)
                    .with_notation(notation),
            );
            assert!(
                ["mm", "cm", " m", "km", "ft", "in", "yd", "'", "\""]
                    .iter()
                    .any(|u| t.contains(u)),
                "{style:?}: {t}"
            );
        }
    }
}

#[test]
fn format_then_parse_round_trips_exactly() {
    // Deterministic pseudo-random lengths that are whole 1/16 in (for
    // feet-inches) or whole mm (for metres): text must read back exactly.
    let mut seed: u64 = 0x5EED;
    for _ in 0..2_000 {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        let sixteenths = (seed >> 20) as i64 % 3_000_000;
        // An odd number of sixteenths is k x 1 587.5 um: stored rounded half
        // up (as the parser does), so it is shown with nearest rounding.
        let x = (sixteenths * IN + 8) / 16;
        for notation in [ImperialNotation::Primes, ImperialNotation::Words] {
            let f = LengthFormat::FEET_INCHES_16
                .with_rounding(Rounding::Nearest)
                .with_notation(notation);
            let t = fmt(x, f);
            assert_eq!(um(&t), x, "{t}");
        }
        let mm = (seed >> 24) as i64 % 9_000_000_000;
        let t = fmt(mm * 1_000, LengthFormat::METRES_MM);
        assert_eq!(um(&t), mm * 1_000, "{t}");
    }
}

// ------------------------------------------------------------ settings

#[test]
fn switching_systems_never_changes_a_length() {
    let route = Length::from_um(24_600_000);
    let mut s = MeasurementSettings::METRIC;
    s.metric = s.metric.with_decimals(2);
    let metric = s.format(route.um()).text;
    assert_eq!(metric, "24.60 m");
    for _ in 0..1_000 {
        s.switch_system(MeasurementSystem::Imperial);
        assert_eq!(s.format(route.um()).text, "80' 8 9/16\"");
        s.switch_system(MeasurementSystem::Metric);
    }
    // Same text after 1 000 round trips: nothing accumulated, and the
    // user's precision survived the switches.
    assert_eq!(s.format(route.um()).text, metric);
    assert_eq!(route.um(), 24_600_000);
}

#[test]
fn input_unit_follows_the_project_system_but_explicit_units_win() {
    let imp = MeasurementSettings::IMPERIAL;
    let met = MeasurementSettings::METRIC;
    assert_eq!(imp.parse("10").unwrap().length.um(), 10 * FT);
    assert_eq!(met.parse("10").unwrap().length.um(), 10 * M);
    assert_eq!(met.parse("25 ft").unwrap().length.um(), 25 * FT);
    assert_eq!(met.parse("10 in").unwrap().length.um(), 10 * IN);
    assert_eq!(imp.parse("1.5 m").unwrap().length.um(), 1_500_000);
    assert_eq!(
        MeasurementSettings::default(),
        MeasurementSettings::IMPERIAL
    );
}

// --------------------------------------------- mixed-unit calculations

fn approved(id: &str, kind: RuleKind, len: Length) -> RoutingRule {
    RoutingRule {
        id: id.into(),
        name: id.into(),
        kind,
        length: len,
        approval: Approval::Approved {
            by: "TD".into(),
            date: "2026-11-22".into(),
        },
        revision: 1,
    }
}

fn seg_route(len: Length) -> Route {
    Route {
        id: "R-1".into(),
        segments: vec![RouteSegment {
            id: "S1".into(),
            source: SourceRef("synthetic#S1".into()),
            status: SegmentStatus::Measured(len),
        }],
    }
}

fn catalog(rev: &str, entries: &[&str]) -> StockCatalog {
    StockCatalog {
        revision: rev.into(),
        lengths: entries
            .iter()
            .map(|e| parse_length(e, None).unwrap().length)
            .collect(),
    }
}

fn required_and_stock(
    route: &Route,
    rules: &[RoutingRule],
    cat: &StockCatalog,
) -> (Option<i64>, Option<i64>) {
    let r = calculate(&CalculationInput {
        route,
        rules,
        slack: None,
        catalog: Some(cat),
        policy: SelectionPolicy::SmallestAtLeastRequired,
    });
    let stock = match &r.stock {
        StockSelection::Selected { length, .. } => Some(length.um()),
        _ => None,
    };
    (r.required_length.map(|l| l.um()), stock)
}

#[test]
fn metric_route_with_imperial_allowances() {
    // 24.6 m + 3 ft vertical + 5 ft slack = 24 600 000 + 914 400 + 1 524 000.
    let route = seg_route(parse_length("24.6 m", None).unwrap().length);
    let rules = [
        approved(
            "V",
            RuleKind::VerticalTransition,
            parse_length("3 ft", None).unwrap().length,
        ),
        approved(
            "S",
            RuleKind::Slack,
            parse_length("5 ft", None).unwrap().length,
        ),
    ];
    let cat = catalog(
        "FT",
        &["10 ft", "25 ft", "50 ft", "75 ft", "100 ft", "150 ft"],
    );
    assert_eq!(
        required_and_stock(&route, &rules, &cat),
        (Some(27_038_400), Some(100 * FT))
    );
}

#[test]
fn imperial_route_with_metric_slack() {
    // 80' 8" + 1.5 m = 24 587 200 + 1 500 000 = 26 087 200 um.
    let route = seg_route(parse_length("80' 8\"", None).unwrap().length);
    let rules = [approved(
        "S",
        RuleKind::Slack,
        parse_length("1.5 m", None).unwrap().length,
    )];
    let cat = catalog("M", &["20 m", "30 m", "50 m"]);
    assert_eq!(
        required_and_stock(&route, &rules, &cat),
        (Some(26_087_200), Some(30 * M))
    );
}

#[test]
fn spec_example_26_1_m_selects_30_m() {
    let route = seg_route(parse_length("24.6 m", None).unwrap().length);
    let rules = [approved(
        "S",
        RuleKind::Slack,
        parse_length("1.5 m", None).unwrap().length,
    )];
    let cat = catalog("M", &["20 m", "30 m", "50 m"]);
    assert_eq!(
        required_and_stock(&route, &rules, &cat),
        (Some(26_100_000), Some(30 * M))
    );
}

#[test]
fn display_rounding_never_picks_a_short_cable() {
    let cat = catalog("FT", &["50 ft", "100 ft", "150 ft"]);
    // 1 um over 100 ft: nearest-1/16 display reads 100' 0", but the
    // engine compares exact micrometres and steps up to 150 ft.
    let over = 100 * FT + 1;
    let nearest = LengthFormat::FEET_INCHES_16.with_rounding(Rounding::Nearest);
    assert_eq!(fmt(over, nearest), "100' 0\"");
    assert!(!format_length(over, &nearest).exact);
    assert_eq!(
        required_and_stock(&seg_route(Length::from_um(over)), &[], &cat).1,
        Some(150 * FT)
    );
    // Exactly 100 ft fits a 100 ft cable.
    assert_eq!(
        required_and_stock(&seg_route(Length::from_um(100 * FT)), &[], &cat).1,
        Some(100 * FT)
    );
}

#[test]
fn metric_stock_against_an_imperial_requirement() {
    // 98' 5" = 1181 in = 29 997 400 um < 30 m -> 30 m; 98' 6" = 30 022 800 -> 50 m.
    let cat = catalog("M", &["20 m", "30 m", "50 m"]);
    let a = seg_route(parse_length("98' 5\"", None).unwrap().length);
    let b = seg_route(parse_length("98' 6\"", None).unwrap().length);
    assert_eq!(required_and_stock(&a, &[], &cat).1, Some(30 * M));
    assert_eq!(required_and_stock(&b, &[], &cat).1, Some(50 * M));
}

// ----------------------------------------------------------- calibration

fn parsed(s: &str) -> ParsedLength {
    parse_length(s, None).unwrap()
}

#[test]
fn calibration_in_either_system() {
    // 240 drawing units between the points.
    for (known, expect_um_per_du) in [
        ("20 ft", 25_400.0),
        ("240 in", 25_400.0),
        ("6096 mm", 25_400.0),
        ("6.096 m", 25_400.0),
    ] {
        let c = Calibration::from_points((0.0, 0.0), (240.0, 0.0), &parsed(known)).unwrap();
        assert!(
            (c.um_per_drawing_unit() - expect_um_per_du).abs() < 1e-9,
            "{known}"
        );
        let s = DrawingScale::Calibrated(c);
        assert_eq!(s.measure(120.0), Ok(Length::from_um(10 * FT)), "{known}");
        assert_eq!(s.measure(0.0), Ok(Length::ZERO));
    }
    // 10 m over a diagonal of 3-4-5 * 1000 units -> 2 000 um per unit.
    let c = Calibration::from_points((0.0, 0.0), (3_000.0, 4_000.0), &parsed("10 m")).unwrap();
    assert_eq!(
        DrawingScale::Calibrated(c).measure(1_230.0),
        Ok(Length::from_um(2_460_000))
    );
}

#[test]
fn recalibration_changes_measurements_from_the_same_geometry() {
    let du = 500.0;
    let a = DrawingScale::Calibrated(
        Calibration::from_points((0.0, 0.0), (100.0, 0.0), &parsed("10 ft")).unwrap(),
    );
    let b = DrawingScale::Calibrated(
        Calibration::from_points((0.0, 0.0), (100.0, 0.0), &parsed("5000 mm")).unwrap(),
    );
    assert_eq!(a.measure(du), Ok(Length::from_um(50 * FT)));
    assert_eq!(b.measure(du), Ok(Length::from_um(25 * M)));
}

#[test]
fn calibration_does_not_depend_on_the_display_system() {
    let s = DrawingScale::Calibrated(
        Calibration::from_points((0.0, 0.0), (240.0, 0.0), &parsed("20 ft")).unwrap(),
    );
    let mut settings = MeasurementSettings::IMPERIAL;
    let before = s.measure(1_000.0).unwrap();
    settings.switch_system(MeasurementSystem::Metric);
    assert_eq!(s.measure(1_000.0).unwrap(), before);
    assert_eq!(settings.format(before.um()).text, "25.400 m");
}

#[test]
fn bad_calibrations_are_refused() {
    assert_eq!(
        Calibration::from_points((1.0, 1.0), (1.0, 1.0), &parsed("10 m")),
        Err(CalibrationError::DegeneratePoints)
    );
    assert_eq!(
        Calibration::from_points((0.0, 0.0), (f64::NAN, 1.0), &parsed("10 m")),
        Err(CalibrationError::DegeneratePoints)
    );
    assert_eq!(
        Calibration::from_points((0.0, 0.0), (1.0, 0.0), &parsed("0 m")),
        Err(CalibrationError::ZeroDistance)
    );
}

#[test]
fn unknown_scale_is_never_assumed() {
    let s = DrawingScale::default();
    assert!(!s.is_known());
    assert_eq!(s.measure(100.0), Err(ScaleError::Uncalibrated));
    assert!(s.describe().contains("non étalonné"));
    let u = DrawingScale::Units {
        unit: LinearUnit::Inch,
        origin: ScaleOrigin::UserConfirmed,
    };
    assert_eq!(u.measure(12.0), Ok(Length::from_um(FT)));
    assert!(u.describe().contains("1 in"));
    assert_eq!(
        DrawingScale::Units {
            unit: LinearUnit::Yard,
            origin: ScaleOrigin::FileHeader
        }
        .measure(1.0),
        Ok(Length::from_um(914_400))
    );
    let c = DrawingScale::Calibrated(
        Calibration::from_points((0.0, 0.0), (1.0, 0.0), &parsed("1 m")).unwrap(),
    );
    assert_eq!(c.measure(-1.0), Err(ScaleError::Unit(UnitError::Negative)));
    assert_eq!(
        c.measure(f64::INFINITY),
        Err(ScaleError::Unit(UnitError::NotFinite))
    );
    assert_eq!(
        c.measure(1e12),
        Err(ScaleError::Unit(UnitError::OutOfRange))
    );
}

#[test]
fn unit_table_is_exact_and_consistent() {
    for u in LinearUnit::ALL {
        assert_eq!(LinearUnit::from_symbol(u.symbol()), Some(u));
        assert_eq!(um(&format!("1 {}", u.symbol())), u.um_per_unit());
    }
    assert_eq!(
        LinearUnit::Yard.um_per_unit(),
        3 * LinearUnit::Foot.um_per_unit()
    );
    assert_eq!(
        LinearUnit::Foot.um_per_unit(),
        12 * LinearUnit::Inch.um_per_unit()
    );
    assert_eq!(
        LinearUnit::Kilometre.um_per_unit(),
        1_000 * LinearUnit::Metre.um_per_unit()
    );
}

#[test]
fn persistence_codes_round_trip_and_are_unique() {
    fn check<T: Code + PartialEq + std::fmt::Debug>() {
        for (v, c) in T::CODES {
            assert_eq!(T::from_code(c), Some(*v));
            assert_eq!(v.code(), *c);
            assert_eq!(T::CODES.iter().filter(|(_, o)| o == c).count(), 1, "{c}");
        }
        assert_eq!(T::from_code("nope"), None);
    }
    check::<LinearUnit>();
    check::<MeasurementSystem>();
    check::<LengthStyle>();
    check::<Rounding>();
    check::<ImperialNotation>();
    assert_eq!(LinearUnit::CODES.len(), LinearUnit::ALL.len());
    assert_eq!(LengthStyle::CODES.len(), LengthStyle::ALL.len());
}

#[test]
fn settings_validation() {
    assert!(MeasurementSettings::IMPERIAL.validate().is_ok());
    assert!(MeasurementSettings::METRIC.validate().is_ok());
    let mut s = MeasurementSettings::IMPERIAL;
    s.metric = s.metric.with_style(LengthStyle::DecimalFeet);
    assert!(s.validate().is_err());
    let mut s = MeasurementSettings::IMPERIAL;
    s.imperial = s.imperial.with_fraction(10);
    assert!(s.validate().is_err());
    let mut s = MeasurementSettings::METRIC;
    s.metric = s.metric.with_decimals(7);
    assert!(s.validate().is_err());
}
