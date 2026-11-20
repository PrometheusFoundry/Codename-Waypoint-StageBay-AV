//! Golden tests for the calculation core. Written by GIDEON before the
//! implementation; FORGE must make them pass without editing this file.
//! All data is synthetic.

use cablepath_domain::*;

const M: i64 = 1_000_000;

fn seg(id: &str, um: i64) -> RouteSegment {
    RouteSegment {
        id: id.into(),
        source: SourceRef(format!("synthetic.dxf#{id}")),
        status: SegmentStatus::Measured(Length::from_um(um)),
    }
}

fn unresolved(id: &str) -> RouteSegment {
    RouteSegment {
        id: id.into(),
        source: SourceRef(format!("synthetic.dxf#{id}")),
        status: SegmentStatus::Unresolved {
            reason: "spline not supported".into(),
        },
    }
}

fn rule(id: &str, kind: RuleKind, um: i64, approved: bool) -> RoutingRule {
    RoutingRule {
        id: id.into(),
        name: format!("rule {id}"),
        kind,
        length: Length::from_um(um),
        approval: if approved {
            Approval::Approved {
                by: "TD".into(),
                date: "2026-10-24".into(),
            }
        } else {
            Approval::Pending
        },
        revision: 1,
    }
}

fn catalog() -> StockCatalog {
    StockCatalog {
        revision: "CAT-2026-01".into(),
        lengths: [10, 15, 20, 25, 30, 50]
            .iter()
            .map(|m| Length::from_um(m * M))
            .collect(),
    }
}

fn route(segments: Vec<RouteSegment>) -> Route {
    Route {
        id: "R-001".into(),
        segments,
    }
}

fn run(route: &Route, rules: &[RoutingRule], cat: Option<&StockCatalog>) -> CalculationResult {
    calculate(&CalculationInput {
        route,
        rules,
        catalog: cat,
        policy: SelectionPolicy::SmallestAtLeastRequired,
    })
}

fn has(r: &CalculationResult, code: &str, sev: Severity) -> bool {
    r.findings
        .iter()
        .any(|f| f.code == code && f.severity == sev)
}

fn selected(r: &CalculationResult) -> Option<i64> {
    match &r.stock {
        StockSelection::Selected { length, .. } => Some(length.um()),
        StockSelection::Joined { .. } | StockSelection::Unresolved => None,
    }
}

/// The implementation plan's worked example.
fn plan_example() -> (Route, Vec<RoutingRule>) {
    (
        route(vec![seg("S1", 12_400_000), seg("S2", 6_000_000)]),
        vec![
            rule("RISE", RuleKind::VerticalTransition, 6 * M, true),
            rule("SLACK", RuleKind::Slack, 1_500_000, true),
        ],
    )
}

#[test]
fn plan_worked_example_selects_30m() {
    let (rt, rules) = plan_example();
    let cat = catalog();
    let r = run(&rt, &rules, Some(&cat));
    assert_eq!(r.engine_version, ENGINE_VERSION);
    assert_eq!(r.route_id, "R-001");
    assert_eq!(r.measured_path, Some(Length::from_um(18_400_000)));
    assert_eq!(r.required_length, Some(Length::from_um(25_900_000)));
    assert_eq!(
        r.stock,
        StockSelection::Selected {
            length: Length::from_um(30 * M),
            catalog_revision: "CAT-2026-01".into()
        }
    );
    assert!(
        r.findings.iter().all(|f| f.severity != Severity::Error),
        "{:?}",
        r.findings
    );
    assert!(r.is_resolved());
}

#[test]
fn contributions_are_ordered_and_traceable() {
    let (rt, rules) = plan_example();
    let r = run(&rt, &rules, Some(&catalog()));
    let lens: Vec<i64> = r.contributions.iter().map(|c| c.length.um()).collect();
    assert_eq!(lens, vec![12_400_000, 6_000_000, 6 * M, 1_500_000]);
    assert_eq!(
        r.contributions[0].source,
        ContributionSource::Segment {
            segment_id: "S1".into(),
            source: SourceRef("synthetic.dxf#S1".into())
        }
    );
    assert_eq!(
        r.contributions[2].source,
        ContributionSource::Rule {
            rule_id: "RISE".into(),
            kind: RuleKind::VerticalTransition,
            revision: 1
        }
    );
    let sum: i64 = lens.iter().sum();
    assert_eq!(Some(Length::from_um(sum)), r.required_length);
}

#[test]
fn exact_catalog_length_is_selected() {
    let rt = route(vec![seg("S1", 25 * M)]);
    let r = run(&rt, &[], Some(&catalog()));
    assert_eq!(selected(&r), Some(25 * M));
}

#[test]
fn one_micrometre_over_steps_up() {
    let rt = route(vec![seg("S1", 25 * M + 1)]);
    let r = run(&rt, &[], Some(&catalog()));
    assert_eq!(selected(&r), Some(30 * M));
}

#[test]
fn unsorted_catalog_still_selects_smallest_sufficient() {
    let cat = StockCatalog {
        revision: "X".into(),
        lengths: [50, 20, 30, 10]
            .iter()
            .map(|m| Length::from_um(m * M))
            .collect(),
    };
    let rt = route(vec![seg("S1", 21 * M)]);
    let r = run(&rt, &[], Some(&cat));
    assert_eq!(selected(&r), Some(30 * M));
}

#[test]
fn unresolved_segment_blocks_the_total() {
    let rt = route(vec![seg("S1", 5 * M), unresolved("S2")]);
    let r = run(&rt, &[], Some(&catalog()));
    assert_eq!(r.measured_path, None);
    assert_eq!(r.required_length, None);
    assert_eq!(r.stock, StockSelection::Unresolved);
    assert!(
        r.findings
            .iter()
            .any(|f| f.code == codes::SEGMENT_UNRESOLVED
                && f.severity == Severity::Error
                && f.subject == "S2")
    );
    assert!(!r.is_resolved());
}

#[test]
fn pending_rule_is_excluded_and_flagged() {
    let rt = route(vec![seg("S1", 10 * M)]);
    let rules = vec![
        rule("SLACK", RuleKind::Slack, 2 * M, true),
        rule("LOOP", RuleKind::ServiceLoop, 3 * M, false),
    ];
    let r = run(&rt, &rules, Some(&catalog()));
    assert_eq!(r.required_length, Some(Length::from_um(12 * M)));
    assert_eq!(r.contributions.len(), 2);
    assert!(r.findings.iter().any(|f| f.code == codes::RULE_NOT_APPROVED
        && f.severity == Severity::Warning
        && f.subject == "LOOP"));
    assert_eq!(selected(&r), Some(15 * M));
    assert!(r.is_resolved());
}

#[test]
fn missing_catalog_keeps_required_but_stock_unresolved() {
    let (rt, rules) = plan_example();
    let r = run(&rt, &rules, None);
    assert_eq!(r.required_length, Some(Length::from_um(25_900_000)));
    assert_eq!(r.stock, StockSelection::Unresolved);
    assert!(has(&r, codes::STOCK_CATALOG_MISSING, Severity::Error));
    assert!(!r.is_resolved());
}

#[test]
fn empty_catalog_counts_as_missing() {
    let cat = StockCatalog {
        revision: "EMPTY".into(),
        lengths: vec![],
    };
    let rt = route(vec![seg("S1", M)]);
    let r = run(&rt, &[], Some(&cat));
    assert_eq!(r.stock, StockSelection::Unresolved);
    assert!(has(&r, codes::STOCK_CATALOG_MISSING, Severity::Error));
}

#[test]
fn required_above_catalog_max_is_an_error() {
    // ADR-0003: up to 8 x max the engine joins; above that it stays an error.
    // Catalog max is 50 m, so 8 x 50 m = 400 m; 400 m + 1 um needs 9 pieces.
    let rt = route(vec![seg("S1", 400 * M + 1)]);
    let r = run(&rt, &[], Some(&catalog()));
    assert_eq!(r.required_length, Some(Length::from_um(400 * M + 1)));
    assert_eq!(r.stock, StockSelection::Unresolved);
    assert!(has(&r, codes::STOCK_EXCEEDS_MAX, Severity::Error));
    assert!(!r.is_resolved());
}

#[test]
fn empty_route_is_an_error() {
    let rt = route(vec![]);
    let r = run(
        &rt,
        &[rule("SLACK", RuleKind::Slack, M, true)],
        Some(&catalog()),
    );
    assert!(has(&r, codes::ROUTE_EMPTY, Severity::Error));
    assert_eq!(r.required_length, None);
    assert_eq!(r.stock, StockSelection::Unresolved);
}

#[test]
fn duplicate_segment_id_is_an_error() {
    let rt = route(vec![seg("S1", M), seg("S1", M)]);
    let r = run(&rt, &[], Some(&catalog()));
    assert!(has(&r, codes::SEGMENT_DUPLICATE, Severity::Error));
    assert!(!r.is_resolved());
}

#[test]
fn duplicate_rule_id_is_an_error() {
    let rt = route(vec![seg("S1", M)]);
    let rules = vec![
        rule("A", RuleKind::Slack, M, true),
        rule("A", RuleKind::Allowance, M, true),
    ];
    let r = run(&rt, &rules, Some(&catalog()));
    assert!(has(&r, codes::RULE_DUPLICATE, Severity::Error));
    assert!(!r.is_resolved());
}

#[test]
fn zero_length_segment_is_a_warning_only() {
    let rt = route(vec![seg("S1", 3 * M), seg("S2", 0)]);
    let r = run(&rt, &[], Some(&catalog()));
    assert!(
        r.findings
            .iter()
            .any(|f| f.code == codes::SEGMENT_ZERO_LENGTH
                && f.severity == Severity::Warning
                && f.subject == "S2")
    );
    assert_eq!(selected(&r), Some(10 * M));
    assert!(r.is_resolved());
}

#[test]
fn negative_lengths_are_rejected() {
    let rt = route(vec![seg("S1", 3 * M), seg("S2", -1)]);
    let r = run(&rt, &[], Some(&catalog()));
    assert!(has(&r, codes::NEGATIVE_LENGTH, Severity::Error));
    assert_eq!(r.required_length, None);

    let rt = route(vec![seg("S1", 3 * M)]);
    let r = run(
        &rt,
        &[rule("NEG", RuleKind::Allowance, -M, true)],
        Some(&catalog()),
    );
    assert!(
        r.findings
            .iter()
            .any(|f| f.code == codes::NEGATIVE_LENGTH && f.subject == "NEG")
    );
    assert_eq!(r.required_length, None);
    assert!(!r.is_resolved());
}

#[test]
fn overflow_is_reported_not_wrapped() {
    let rt = route(vec![seg("S1", i64::MAX), seg("S2", 1)]);
    let r = run(&rt, &[], Some(&catalog()));
    assert!(has(&r, codes::ARITHMETIC_OVERFLOW, Severity::Error));
    assert_eq!(r.measured_path, None);
    assert_eq!(r.required_length, None);
    assert_eq!(r.stock, StockSelection::Unresolved);
}

/// 2^53 um: the largest length every consumer (including a JS number in the
/// UI) holds exactly. Sums above it are refused, never rounded (PR #1 M2,
/// user decision 2026-11-17).
const MAX_EXACT: i64 = 1 << 53;

#[test]
fn measured_path_at_exact_cap_is_kept() {
    let rt = route(vec![seg("S1", MAX_EXACT - 1), seg("S2", 1)]);
    let r = run(&rt, &[], None);
    assert_eq!(r.measured_path, Some(Length::from_um(MAX_EXACT)));
    assert_eq!(r.required_length, Some(Length::from_um(MAX_EXACT)));
    assert!(!has(&r, codes::ARITHMETIC_OVERFLOW, Severity::Error));
}

#[test]
fn measured_path_above_cap_is_refused() {
    let rt = route(vec![seg("S1", MAX_EXACT), seg("S2", 1)]);
    let r = run(&rt, &[], Some(&catalog()));
    assert!(has(&r, codes::ARITHMETIC_OVERFLOW, Severity::Error));
    assert_eq!(r.measured_path, None);
    assert_eq!(r.required_length, None);
    assert_eq!(r.stock, StockSelection::Unresolved);
    assert!(!r.is_resolved());
}

#[test]
fn single_segment_above_cap_is_refused() {
    let rt = route(vec![seg("S1", MAX_EXACT + 1)]);
    let r = run(&rt, &[], None);
    assert!(has(&r, codes::ARITHMETIC_OVERFLOW, Severity::Error));
    assert_eq!(r.measured_path, None);
}

#[test]
fn rules_pushing_total_above_cap_keep_measured_path_only() {
    let rt = route(vec![seg("S1", MAX_EXACT)]);
    let rules = [rule("A", RuleKind::Slack, 1, true)];
    let r = run(&rt, &rules, Some(&catalog()));
    assert_eq!(r.measured_path, Some(Length::from_um(MAX_EXACT)));
    assert_eq!(r.required_length, None);
    assert!(has(&r, codes::ARITHMETIC_OVERFLOW, Severity::Error));
    assert_eq!(r.stock, StockSelection::Unresolved);
}

#[test]
fn calculation_is_deterministic() {
    let (rt, mut rules) = plan_example();
    rules.push(rule("P", RuleKind::Allowance, M, false));
    let cat = catalog();
    let a = run(&rt, &rules, Some(&cat));
    let b = run(&rt, &rules, Some(&cat));
    assert_eq!(a, b);
}

#[test]
fn unit_conversion_is_exact() {
    assert_eq!(
        length_from_units(1.0, LinearUnit::Foot),
        Ok(Length::from_um(304_800))
    );
    assert_eq!(
        length_from_units(12.5, LinearUnit::Inch),
        Ok(Length::from_um(317_500))
    );
    assert_eq!(
        length_from_units(2.0, LinearUnit::Centimetre),
        Ok(Length::from_um(20_000))
    );
    assert_eq!(
        length_from_units(12.4, LinearUnit::Metre),
        Ok(Length::from_um(12_400_000))
    );
    // Arc length from the synthetic edge-case fixture (see fixtures/synthetic/dxf/EXPECTED.md).
    assert_eq!(
        length_from_units(16283.185307179586, LinearUnit::Millimetre),
        Ok(Length::from_um(16_283_185))
    );
    // 0.0006 mm = 0.6 um rounds to 1 um.
    assert_eq!(
        length_from_units(0.0006, LinearUnit::Millimetre),
        Ok(Length::from_um(1))
    );
    assert_eq!(length_from_units(0.0, LinearUnit::Metre), Ok(Length::ZERO));
    assert_eq!(length_from_units(-0.0, LinearUnit::Metre), Ok(Length::ZERO));
}

#[test]
fn unit_conversion_rejects_bad_values() {
    assert_eq!(
        length_from_units(f64::NAN, LinearUnit::Metre),
        Err(UnitError::NotFinite)
    );
    assert_eq!(
        length_from_units(f64::INFINITY, LinearUnit::Metre),
        Err(UnitError::NotFinite)
    );
    assert_eq!(
        length_from_units(-1.0, LinearUnit::Millimetre),
        Err(UnitError::Negative)
    );
    assert_eq!(
        length_from_units(1e300, LinearUnit::Metre),
        Err(UnitError::OutOfRange)
    );
}

// --- Added after CRITIC review DT-008 ---

#[test]
fn all_zero_route_is_unresolved() {
    let rt = route(vec![seg("S1", 0)]);
    let r = run(&rt, &[], Some(&catalog()));
    assert!(has(&r, codes::ROUTE_NO_LENGTH, Severity::Error));
    assert_eq!(r.required_length, None);
    assert_eq!(r.stock, StockSelection::Unresolved);
    assert!(!r.is_resolved());
}

#[test]
fn non_positive_catalog_entries_are_flagged_and_ignored() {
    let cat = StockCatalog {
        revision: "BAD".into(),
        lengths: vec![
            Length::ZERO,
            Length::from_um(-5 * M),
            Length::from_um(10 * M),
        ],
    };
    let rt = route(vec![seg("S1", M)]);
    let r = run(&rt, &[], Some(&cat));
    assert!(has(&r, codes::STOCK_CATALOG_INVALID, Severity::Error));
    assert_eq!(selected(&r), Some(10 * M));
    assert!(!r.is_resolved());

    let cat = StockCatalog {
        revision: "BAD2".into(),
        lengths: vec![Length::from_um(-5 * M)],
    };
    let r = run(&rt, &[], Some(&cat));
    assert!(has(&r, codes::STOCK_CATALOG_INVALID, Severity::Error));
    assert!(!has(&r, codes::STOCK_EXCEEDS_MAX, Severity::Error));
    assert_eq!(r.stock, StockSelection::Unresolved);
}

#[test]
fn approval_without_approver_or_date_counts_as_pending() {
    let rt = route(vec![seg("S1", 10 * M)]);
    let mut r1 = rule("SLACK", RuleKind::Slack, 2 * M, true);
    r1.approval = Approval::Approved {
        by: " ".into(),
        date: "2026-10-24".into(),
    };
    let mut r2 = rule("LOOP", RuleKind::ServiceLoop, 3 * M, true);
    r2.approval = Approval::Approved {
        by: "TD".into(),
        date: "".into(),
    };
    let r = run(&rt, &[r1, r2], Some(&catalog()));
    assert_eq!(r.required_length, Some(Length::from_um(10 * M)));
    assert!(
        r.findings
            .iter()
            .any(|f| f.code == codes::RULE_NOT_APPROVED && f.subject == "SLACK")
    );
    assert!(
        r.findings
            .iter()
            .any(|f| f.code == codes::RULE_NOT_APPROVED && f.subject == "LOOP")
    );
}

#[test]
fn unit_conversion_refuses_values_beyond_exact_f64_range() {
    // Above 2^53 um an f64 can no longer hold every micrometre exactly.
    assert_eq!(
        length_from_units(9_007_199_254_741.0, LinearUnit::Millimetre),
        Err(UnitError::OutOfRange)
    );
    assert_eq!(
        length_from_units(9.3e15, LinearUnit::Millimetre),
        Err(UnitError::OutOfRange)
    );
    assert!(length_from_units(1_000_000.0, LinearUnit::Metre).is_ok());
}

#[test]
fn from_mm_is_checked() {
    assert_eq!(Length::from_mm(2), Some(Length::from_um(2_000)));
    assert_eq!(Length::from_mm(i64::MAX), None);
}

#[test]
fn unresolved_segments_are_listed_in_route_order() {
    let rt = route(vec![
        seg("S1", 12_400_000),
        unresolved("S2"),
        seg("S3", 1_000_000),
        unresolved("S4"),
    ]);
    let r = run(&rt, &[], None);
    let got: Vec<(&str, &str, &str)> = r
        .unresolved_segments
        .iter()
        .map(|u| {
            (
                u.segment_id.as_str(),
                u.source.0.as_str(),
                u.reason.as_str(),
            )
        })
        .collect();
    assert_eq!(
        got,
        vec![
            ("S2", "synthetic.dxf#S2", "spline not supported"),
            ("S4", "synthetic.dxf#S4", "spline not supported"),
        ]
    );
    // Unresolved segments are never contributions and never counted.
    assert_eq!(r.contributions.len(), 2);
    assert_eq!(r.required_length, None);
}

#[test]
fn fully_measured_route_has_no_unresolved_segments() {
    let (rt, rules) = plan_example();
    let cat = catalog();
    assert!(run(&rt, &rules, Some(&cat)).unresolved_segments.is_empty());
}

// ---- ADR-0003: joining stock cables (synthetic catalogs in feet) ----------

const FT: i64 = 304_800;

fn ft_catalog(rev: &str, feet: &[i64]) -> StockCatalog {
    StockCatalog {
        revision: rev.into(),
        lengths: feet.iter().map(|f| Length::from_um(f * FT)).collect(),
    }
}

fn pieces(r: &CalculationResult) -> Option<Vec<i64>> {
    match &r.stock {
        StockSelection::Joined { pieces, .. } => Some(pieces.iter().map(|p| p.um() / FT).collect()),
        _ => None,
    }
}

// 40 m = 40_000_000 um = 131.2 ft (131' 2 13/16").
const FORTY_M: i64 = 40_000_000;

#[test]
fn join_single_stock_that_fits_is_unchanged() {
    // XLR3 {10,25,50,100}, required 40 ft: 50 ft is the smallest >= 40 ft.
    let cat = ft_catalog("XLR3-R1", &[10, 25, 50, 100]);
    let r = run(&route(vec![seg("S", 40 * FT)]), &[], Some(&cat));
    assert_eq!(
        r.stock,
        StockSelection::Selected {
            length: Length::from_um(50 * FT),
            catalog_revision: "XLR3-R1".into()
        }
    );
    assert!(!has(&r, codes::STOCK_JOINED, Severity::Warning));
    assert!(r.is_resolved());
}

#[test]
fn join_fewest_pieces_with_least_excess() {
    // required 40_000_000 um = 131.2 ft; max = 100 ft, so k = ceil(131.2/100) = 2.
    // Pairs >= 131.2: 100+50 = 150, 100+100 = 200. 100+25 = 125 < 131.2.
    // Smallest sum = 150 -> [100, 50], 1 joint.
    let cat = ft_catalog("XLR3-R1", &[10, 25, 50, 100]);
    let r = run(&route(vec![seg("S", FORTY_M)]), &[], Some(&cat));
    assert_eq!(pieces(&r), Some(vec![100, 50]));
    assert!(r.is_resolved());
}

#[test]
fn join_tie_prefers_fewer_short_pieces() {
    // catalog {50,75,100}, required 140 ft; max 100, k = 2.
    // Sums >= 140: 75+75 = 150, 100+50 = 150, 100+75 = 175, 100+100 = 200.
    // Smallest = 150 twice. Longest-first lexicographic: [100,50] > [75,75].
    let cat = ft_catalog("T", &[50, 75, 100]);
    let r = run(&route(vec![seg("S", 140 * FT)]), &[], Some(&cat));
    assert_eq!(pieces(&r), Some(vec![100, 50]));
}

#[test]
fn join_exactly_k_times_max() {
    // catalog {100}, required 200 ft: k = 2, only 100+100 = 200 >= 200.
    let cat = ft_catalog("T", &[100]);
    let r = run(&route(vec![seg("S", 200 * FT)]), &[], Some(&cat));
    assert_eq!(pieces(&r), Some(vec![100, 100]));
    // One micrometre more needs k = 3: [100,100,100].
    let r = run(&route(vec![seg("S", 200 * FT + 1)]), &[], Some(&cat));
    assert_eq!(pieces(&r), Some(vec![100, 100, 100]));
}

#[test]
fn join_cap_is_eight_pieces() {
    // catalog {100}: 800 ft needs exactly 8 pieces (allowed); 800 ft + 1 um needs 9.
    let cat = ft_catalog("T", &[100]);
    let r = run(&route(vec![seg("S", 800 * FT)]), &[], Some(&cat));
    assert_eq!(pieces(&r), Some(vec![100; 8]));
    let r = run(&route(vec![seg("S", 800 * FT + 1)]), &[], Some(&cat));
    assert_eq!(r.stock, StockSelection::Unresolved);
    assert!(has(&r, codes::STOCK_EXCEEDS_MAX, Severity::Error));
    assert!(!has(&r, codes::STOCK_JOINED, Severity::Warning));
    assert!(!r.is_resolved());
}

#[test]
fn join_never_panics_near_i64_max() {
    // A huge stock length that fits: a single piece, no arithmetic on it.
    let huge = StockCatalog {
        revision: "H".into(),
        lengths: vec![Length::from_um(i64::MAX)],
    };
    let r = run(&route(vec![seg("S", FT)]), &[], Some(&huge));
    assert!(matches!(r.stock, StockSelection::Selected { .. }));
    // Required at the exact cap with 1 um stock: k would be 2^53 > 8.
    let tiny = StockCatalog {
        revision: "T".into(),
        lengths: vec![Length::from_um(1)],
    };
    let r = run(&route(vec![seg("S", MAX_EXACT_UM)]), &[], Some(&tiny));
    assert_eq!(r.stock, StockSelection::Unresolved);
    assert!(has(&r, codes::STOCK_EXCEEDS_MAX, Severity::Error));
    // Required at the exact cap, stock 2^52 + big: sums stay exact, no wrap.
    let half = StockCatalog {
        revision: "HALF".into(),
        lengths: vec![Length::from_um(MAX_EXACT_UM / 2), Length::from_um(i64::MAX)],
    };
    let r = run(&route(vec![seg("S", MAX_EXACT_UM)]), &[], Some(&half));
    assert!(matches!(r.stock, StockSelection::Selected { .. }));
    let half = StockCatalog {
        revision: "HALF".into(),
        lengths: vec![Length::from_um(MAX_EXACT_UM / 2)],
    };
    let r = run(&route(vec![seg("S", MAX_EXACT_UM)]), &[], Some(&half));
    assert_eq!(
        r.stock,
        StockSelection::Joined {
            pieces: vec![Length::from_um(MAX_EXACT_UM / 2); 2],
            catalog_revision: "HALF".into()
        }
    );
}

#[test]
fn join_is_deterministic() {
    let cat = ft_catalog("XLR3-R1", &[100, 10, 50, 25, 50]);
    let rt = route(vec![seg("S", FORTY_M)]);
    let a = run(&rt, &[], Some(&cat));
    let b = run(&rt, &[], Some(&cat));
    assert_eq!(a, b);
    // The order of the catalog does not change the answer.
    let cat2 = ft_catalog("XLR3-R1", &[10, 25, 50, 100]);
    assert_eq!(a.stock, run(&rt, &[], Some(&cat2)).stock);
}

#[test]
fn join_ignores_invalid_catalog_lengths() {
    // Zero and negative lengths are ignored (and reported), as before.
    let cat = StockCatalog {
        revision: "BAD".into(),
        lengths: vec![
            Length::ZERO,
            Length::from_um(-50 * FT),
            Length::from_um(100 * FT),
            Length::from_um(50 * FT),
        ],
    };
    let r = run(&route(vec![seg("S", FORTY_M)]), &[], Some(&cat));
    assert_eq!(pieces(&r), Some(vec![100, 50]));
    assert!(has(&r, codes::STOCK_CATALOG_INVALID, Severity::Error));
}

#[test]
fn join_warns_and_leaves_required_unchanged() {
    let cat = ft_catalog("XLR3-R1", &[10, 25, 50, 100]);
    let r = run(&route(vec![seg("S", FORTY_M)]), &[], Some(&cat));
    assert_eq!(r.required_length, Some(Length::from_um(FORTY_M)));
    assert_eq!(r.measured_path, Some(Length::from_um(FORTY_M)));
    let f = r
        .findings
        .iter()
        .find(|f| f.code == codes::STOCK_JOINED)
        .expect("STOCK_JOINED");
    assert_eq!(f.severity, Severity::Warning);
    assert_eq!(f.subject, "XLR3-R1");
    assert!(f.message.contains("30480000") && f.message.contains("15240000"));
    assert!(f.message.contains("1 joint"), "{}", f.message);
    assert!(r.is_resolved());
    assert_eq!(
        r.stock,
        StockSelection::Joined {
            pieces: vec![Length::from_um(100 * FT), Length::from_um(50 * FT)],
            catalog_revision: "XLR3-R1".into()
        }
    );
}

#[test]
fn join_summary_counts_each_piece_and_margin() {
    let cat = ft_catalog("XLR3-R1", &[10, 25, 50, 100]);
    let rt = route(vec![seg("S", FORTY_M)]);
    let results = [run(&rt, &[], Some(&cat))];
    let s = summarize(&results);
    assert_eq!(s.resolved_count, 1);
    assert_eq!(
        s.stock,
        vec![
            StockLine {
                catalog_revision: "XLR3-R1".into(),
                length: Length::from_um(50 * FT),
                count: 1
            },
            StockLine {
                catalog_revision: "XLR3-R1".into(),
                length: Length::from_um(100 * FT),
                count: 1
            },
        ]
    );
    // margin = 150 ft - 40_000_000 um = 45_720_000 - 40_000_000 = 5_720_000 um.
    assert_eq!(
        s.margins,
        vec![RouteMargin {
            route_id: "R-001".into(),
            margin: Length::from_um(5_720_000)
        }]
    );
}
