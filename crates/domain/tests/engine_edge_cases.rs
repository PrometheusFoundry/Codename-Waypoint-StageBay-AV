//! Edge-case coverage for the calculation engine in `crates/domain/src/lib.rs`:
//! stock boundaries, zero/empty/duplicate input, the 2^53 um cap, slack
//! min/max edges, join ordering and summary totals. Synthetic data only; every
//! expected value is hand-calculated in the comment above its assertion.
use cablepath_domain::codes;
use cablepath_domain::*;

const M: i64 = 1_000_000; // um per metre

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
            reason: "spline".into(),
        },
    }
}

fn approved() -> Approval {
    Approval::Approved {
        by: "tech".into(),
        date: "2026-01-01".into(),
    }
}

fn rule(id: &str, um: i64, approval: Approval) -> RoutingRule {
    RoutingRule {
        id: id.into(),
        name: format!("rule {id}"),
        kind: RuleKind::Allowance,
        length: Length::from_um(um),
        approval,
        revision: 1,
    }
}

fn slack(id: &str, bp: u32, min: i64, max: i64, approval: Approval) -> SlackPolicy {
    SlackPolicy {
        id: id.into(),
        name: "Slack".into(),
        percent_bp: bp,
        min: Length::from_um(min),
        max: Length::from_um(max),
        approval,
        revision: 1,
    }
}

fn catalog(ms: &[i64]) -> StockCatalog {
    StockCatalog {
        revision: "CAT-T".into(),
        lengths: ms.iter().map(|m| Length::from_um(m * M)).collect(),
    }
}

fn catalog_um(ums: &[i64]) -> StockCatalog {
    StockCatalog {
        revision: "CAT-U".into(),
        lengths: ums.iter().map(|u| Length::from_um(*u)).collect(),
    }
}

fn run(
    segments: Vec<RouteSegment>,
    rules: &[RoutingRule],
    slack: Option<&SlackPolicy>,
    cat: Option<&StockCatalog>,
    policy: SelectionPolicy,
) -> CalculationResult {
    let route = Route {
        id: "R".into(),
        segments,
    };
    calculate(&CalculationInput {
        route: &route,
        rules,
        slack,
        catalog: cat,
        policy,
    })
}

fn simple(segments: Vec<RouteSegment>, cat: &StockCatalog) -> CalculationResult {
    run(
        segments,
        &[],
        None,
        Some(cat),
        SelectionPolicy::SmallestAtLeastRequired,
    )
}

fn has(r: &CalculationResult, code: &str) -> bool {
    r.findings.iter().any(|f| f.code == code)
}

fn selected_um(r: &CalculationResult) -> Option<i64> {
    match &r.stock {
        StockSelection::Selected { length, .. } => Some(length.um()),
        _ => None,
    }
}

// ---------- stock boundary ----------

#[test]
fn stock_exactly_equal_to_required_is_chosen_not_the_next_one() {
    // required 30 m, catalog unsorted [50, 10, 30]: 30 >= 30 -> 30 m.
    let cat = catalog(&[50, 10, 30]);
    let r = simple(vec![seg("S", 30 * M)], &cat);
    assert_eq!(r.required_length, Some(Length::from_um(30 * M)));
    assert_eq!(selected_um(&r), Some(30 * M));
    assert!(r.is_resolved());
}

#[test]
fn one_micrometre_over_a_stock_length_moves_to_the_next_never_shorter() {
    let cat = catalog(&[50, 10, 30]);
    // 30 m + 1 um > 30 m -> 50 m.
    assert_eq!(
        selected_um(&simple(vec![seg("S", 30 * M + 1)], &cat)),
        Some(50 * M)
    );
    // 30 m - 1 um <= 30 m -> 30 m (10 m is too short).
    assert_eq!(
        selected_um(&simple(vec![seg("S", 30 * M - 1)], &cat)),
        Some(30 * M)
    );
    // Smallest length is also a boundary.
    assert_eq!(
        selected_um(&simple(vec![seg("S", 10 * M)], &cat)),
        Some(10 * M)
    );
    assert_eq!(selected_um(&simple(vec![seg("S", 1)], &cat)), Some(10 * M));
}

#[test]
fn selected_stock_is_never_shorter_than_required_over_a_sweep() {
    let cat = catalog_um(&[7, 13, 100, 101, 5_000]);
    for req in [1, 6, 7, 8, 12, 13, 14, 99, 100, 101, 102, 4_999, 5_000] {
        let r = simple(vec![seg("S", req)], &cat);
        let got = selected_um(&r).unwrap_or_else(|| panic!("req {req} unresolved"));
        assert!(got >= req, "req {req} got {got}");
        // And it is the smallest such length.
        let smallest = cat
            .lengths
            .iter()
            .map(|l| l.um())
            .filter(|l| *l >= req)
            .min();
        assert_eq!(Some(got), smallest, "req {req}");
    }
}

#[test]
fn required_one_micrometre_above_longest_stock_is_unresolved_without_join_policy() {
    let cat = catalog(&[10, 30, 50]);
    let r = simple(vec![seg("S", 50 * M + 1)], &cat);
    assert_eq!(r.stock, StockSelection::Unresolved);
    assert!(has(&r, codes::STOCK_EXCEEDS_MAX));
    assert!(!r.is_resolved());
    // The required length is still reported: it is evidence, not a stock pick.
    assert_eq!(r.required_length, Some(Length::from_um(50 * M + 1)));
}

#[test]
fn duplicate_catalog_lengths_do_not_change_the_pick() {
    let cat = catalog(&[30, 30, 50, 50]);
    assert_eq!(
        selected_um(&simple(vec![seg("S", 31 * M)], &cat)),
        Some(50 * M)
    );
}

// ---------- catalog validity ----------

#[test]
fn missing_and_empty_catalog_never_invent_a_stock_length() {
    let none = run(
        vec![seg("S", M)],
        &[],
        None,
        None,
        SelectionPolicy::SmallestAtLeastRequired,
    );
    assert_eq!(none.stock, StockSelection::Unresolved);
    assert!(has(&none, codes::STOCK_CATALOG_MISSING));
    assert!(!none.is_resolved());

    let empty = StockCatalog {
        revision: "E".into(),
        lengths: vec![],
    };
    let r = simple(vec![seg("S", M)], &empty);
    assert_eq!(r.stock, StockSelection::Unresolved);
    assert!(has(&r, codes::STOCK_CATALOG_MISSING));
}

#[test]
fn zero_and_negative_catalog_lengths_are_ignored_and_flagged() {
    // [0, -5, 30 m]: 0 and -5 are ignored; 10 m needs 30 m.
    let cat = catalog_um(&[0, -5, 30 * M]);
    let r = simple(vec![seg("S", 10 * M)], &cat);
    assert_eq!(selected_um(&r), Some(30 * M));
    assert!(has(&r, codes::STOCK_CATALOG_INVALID));
    assert!(!r.is_resolved(), "invalid catalog is an Error finding");
}

#[test]
fn all_invalid_catalog_selects_nothing() {
    let cat = catalog_um(&[0, -1]);
    let r = simple(vec![seg("S", 1)], &cat);
    assert_eq!(r.stock, StockSelection::Unresolved);
    assert!(has(&r, codes::STOCK_CATALOG_INVALID));
    assert!(!has(&r, codes::STOCK_EXCEEDS_MAX));
}

// ---------- empty / zero / duplicate / unresolved ----------

#[test]
fn empty_route_is_unresolved_with_no_lengths() {
    let cat = catalog(&[10]);
    let r = simple(vec![], &cat);
    assert!(has(&r, codes::ROUTE_EMPTY));
    assert_eq!(r.measured_path, None);
    assert_eq!(r.required_length, None);
    assert_eq!(r.stock, StockSelection::Unresolved);
    assert!(r.contributions.is_empty());
    assert!(!r.is_resolved());
    assert_eq!(r.engine_version, ENGINE_VERSION);
}

#[test]
fn empty_route_with_approved_rules_still_gets_no_length() {
    let rules = [rule("A", 5 * M, approved())];
    let r = run(
        vec![],
        &rules,
        None,
        Some(&catalog(&[10])),
        SelectionPolicy::SmallestAtLeastRequired,
    );
    assert_eq!(r.required_length, None);
    assert_eq!(r.measured_path, None);
}

#[test]
fn zero_length_segment_warns_but_does_not_block_other_segments() {
    let cat = catalog(&[10]);
    let r = simple(vec![seg("A", 0), seg("B", 4 * M)], &cat);
    assert!(has(&r, codes::SEGMENT_ZERO_LENGTH));
    assert_eq!(r.measured_path, Some(Length::from_um(4 * M)));
    assert_eq!(r.required_length, Some(Length::from_um(4 * M)));
    assert_eq!(r.contributions.len(), 2, "the zero term stays visible");
    assert!(r.is_resolved(), "a zero segment is only a warning");
}

#[test]
fn all_zero_route_is_an_error_and_not_filled_by_rules_or_slack() {
    // Segments sum to 0; approved rule 5 m and a 10 % slack must NOT turn
    // an unmeasured route into a 5 m cable.
    let rules = [rule("A", 5 * M, approved())];
    let pol = slack("SL", 1_000, 0, 100 * M, approved());
    let r = run(
        vec![seg("A", 0), seg("B", 0)],
        &rules,
        Some(&pol),
        Some(&catalog(&[10])),
        SelectionPolicy::SmallestAtLeastRequired,
    );
    assert!(has(&r, codes::ROUTE_NO_LENGTH));
    assert_eq!(r.measured_path, Some(Length::ZERO));
    assert_eq!(r.required_length, None);
    assert_eq!(r.stock, StockSelection::Unresolved);
    assert!(!r.is_resolved());
}

#[test]
fn duplicate_segment_ids_block_the_result() {
    let r = simple(vec![seg("A", M), seg("A", M)], &catalog(&[10]));
    assert!(has(&r, codes::SEGMENT_DUPLICATE));
    assert_eq!(r.measured_path, None);
    assert_eq!(r.required_length, None);
    assert_eq!(r.stock, StockSelection::Unresolved);
}

#[test]
fn identical_geometry_with_distinct_ids_is_summed_as_given() {
    // Duplicate points (two segments of equal length and equal source text)
    // with distinct ids are two measurements: 2 x 3 m = 6 m.
    let a = seg("A", 3 * M);
    let mut b = seg("B", 3 * M);
    b.source = a.source.clone();
    let r = simple(vec![a, b], &catalog(&[10]));
    assert_eq!(r.required_length, Some(Length::from_um(6 * M)));
}

#[test]
fn one_unresolved_segment_blocks_everything_and_is_listed() {
    let rules = [rule("A", 5 * M, approved())];
    let r = run(
        vec![seg("A", 3 * M), unresolved("B"), seg("C", 2 * M)],
        &rules,
        None,
        Some(&catalog(&[100])),
        SelectionPolicy::JoinFewest,
    );
    assert_eq!(r.measured_path, None);
    assert_eq!(r.required_length, None);
    assert_eq!(r.stock, StockSelection::Unresolved);
    assert_eq!(r.unresolved_segments.len(), 1);
    assert_eq!(r.unresolved_segments[0].segment_id, "B");
    assert_eq!(r.unresolved_segments[0].reason, "spline");
    assert!(has(&r, codes::SEGMENT_UNRESOLVED));
    // The unresolved segment contributes no term (no filled-in length).
    assert!(r.contributions.iter().all(|c| !c.label.contains('B')));
    assert!(!r.is_resolved());
}

#[test]
fn unresolved_segments_are_listed_in_route_order() {
    let r = run(
        vec![unresolved("Z"), seg("M", M), unresolved("A")],
        &[],
        None,
        None,
        SelectionPolicy::SmallestAtLeastRequired,
    );
    let ids: Vec<_> = r
        .unresolved_segments
        .iter()
        .map(|u| u.segment_id.as_str())
        .collect();
    assert_eq!(ids, ["Z", "A"]);
}

#[test]
fn negative_segment_length_is_an_error_and_blocks() {
    let r = simple(vec![seg("A", -1), seg("B", 5 * M)], &catalog(&[10]));
    assert!(has(&r, codes::NEGATIVE_LENGTH));
    assert_eq!(r.required_length, None);
}

// ---------- 2^53 cap ----------

#[test]
fn sum_exactly_at_the_cap_is_allowed() {
    // 2^52 + 2^52 = 2^53 (the cap itself is allowed).
    let half = MAX_EXACT_UM / 2;
    let r = run(
        vec![seg("A", half), seg("B", half)],
        &[],
        None,
        None,
        SelectionPolicy::SmallestAtLeastRequired,
    );
    assert_eq!(r.measured_path, Some(Length::from_um(MAX_EXACT_UM)));
    assert_eq!(r.required_length, Some(Length::from_um(MAX_EXACT_UM)));
    assert!(!has(&r, codes::ARITHMETIC_OVERFLOW));
}

#[test]
fn sum_one_micrometre_over_the_cap_overflows_and_stays_none() {
    let half = MAX_EXACT_UM / 2;
    let r = run(
        vec![seg("A", half), seg("B", half), seg("C", 1)],
        &[],
        None,
        Some(&catalog(&[10])),
        SelectionPolicy::JoinFewest,
    );
    assert!(has(&r, codes::ARITHMETIC_OVERFLOW));
    assert_eq!(r.measured_path, None);
    assert_eq!(r.required_length, None);
    assert_eq!(r.stock, StockSelection::Unresolved);
    assert!(!r.is_resolved());
}

#[test]
fn single_segment_above_the_cap_overflows() {
    let r = run(
        vec![seg("A", MAX_EXACT_UM + 1)],
        &[],
        None,
        None,
        SelectionPolicy::SmallestAtLeastRequired,
    );
    assert!(has(&r, codes::ARITHMETIC_OVERFLOW));
    assert_eq!(r.measured_path, None);
}

#[test]
fn i64_max_segments_do_not_panic_in_the_sum() {
    // checked_add must catch i64::MAX + i64::MAX; no panic, no wrap.
    let r = run(
        vec![seg("A", i64::MAX), seg("B", i64::MAX)],
        &[],
        None,
        None,
        SelectionPolicy::SmallestAtLeastRequired,
    );
    assert!(has(&r, codes::ARITHMETIC_OVERFLOW));
    assert_eq!(r.required_length, None);
}

#[test]
fn rules_pushing_the_total_over_the_cap_keep_the_path_but_null_the_total() {
    let rules = [rule("A", 2, approved())];
    let r = run(
        vec![seg("S", MAX_EXACT_UM - 1)],
        &rules,
        None,
        Some(&catalog(&[10])),
        SelectionPolicy::SmallestAtLeastRequired,
    );
    // (2^53 - 1) + 2 = 2^53 + 1 > cap.
    assert_eq!(r.measured_path, Some(Length::from_um(MAX_EXACT_UM - 1)));
    assert_eq!(r.required_length, None);
    assert!(has(&r, codes::ARITHMETIC_OVERFLOW));
    assert_eq!(r.stock, StockSelection::Unresolved);
}

#[test]
fn huge_required_with_huge_catalog_selects_exactly() {
    let cat = catalog_um(&[MAX_EXACT_UM]);
    let r = simple(vec![seg("S", MAX_EXACT_UM)], &cat);
    assert_eq!(selected_um(&r), Some(MAX_EXACT_UM));
}

#[test]
fn join_search_handles_i64_max_catalog_entry_without_panic() {
    // required 2^53 fits in one piece of i64::MAX; no join arithmetic overflow.
    let cat = catalog_um(&[i64::MAX]);
    let r = simple(vec![seg("S", MAX_EXACT_UM)], &cat);
    assert_eq!(selected_um(&r), Some(i64::MAX));
    let r = run(
        vec![seg("S", MAX_EXACT_UM)],
        &[],
        None,
        Some(&catalog_um(&[1, i64::MAX])),
        SelectionPolicy::JoinFewest,
    );
    assert_eq!(selected_um(&r), Some(i64::MAX));
}

#[test]
fn join_search_with_tiny_pieces_and_huge_required_is_refused_not_looped() {
    // 2^53 um with 1 um pieces would need 2^53 pieces: > 8 -> exceeds max.
    let r = run(
        vec![seg("S", MAX_EXACT_UM)],
        &[],
        None,
        Some(&catalog_um(&[1])),
        SelectionPolicy::JoinFewest,
    );
    assert_eq!(r.stock, StockSelection::Unresolved);
    assert!(has(&r, codes::STOCK_EXCEEDS_MAX));
}

// ---------- unit conversion edges ----------

#[test]
fn length_from_units_rejects_bad_floats_and_keeps_negative_zero() {
    assert_eq!(
        length_from_units(f64::NAN, LinearUnit::Metre),
        Err(UnitError::NotFinite)
    );
    assert_eq!(
        length_from_units(f64::INFINITY, LinearUnit::Metre),
        Err(UnitError::NotFinite)
    );
    assert_eq!(
        length_from_units(f64::NEG_INFINITY, LinearUnit::Metre),
        Err(UnitError::NotFinite)
    );
    assert_eq!(
        length_from_units(-1e-9, LinearUnit::Millimetre),
        Err(UnitError::Negative)
    );
    // -0.0 is not < 0.0: a zero length, not an error.
    assert_eq!(length_from_units(-0.0, LinearUnit::Metre), Ok(Length::ZERO));
}

#[test]
fn length_from_units_cap_boundary() {
    // 9e9 m = 9e15 um <= 2^53 (9 007 199 254 740 992): accepted.
    assert_eq!(
        length_from_units(9.0e9, LinearUnit::Metre),
        Ok(Length::from_um(9_000_000_000_000_000))
    );
    // 1e10 m = 1e16 um > 2^53: refused.
    assert_eq!(
        length_from_units(1.0e10, LinearUnit::Metre),
        Err(UnitError::OutOfRange)
    );
    // 1 inch = 25 400 um, exact.
    assert_eq!(
        length_from_units(1.0, LinearUnit::Inch),
        Ok(Length::from_um(25_400))
    );
    // 3 ft = 914 400 um = 1 yd.
    assert_eq!(
        length_from_units(3.0, LinearUnit::Foot),
        length_from_units(1.0, LinearUnit::Yard)
    );
}

#[test]
fn length_from_mm_overflow_is_none() {
    assert_eq!(Length::from_mm(1), Some(Length::from_um(1_000)));
    assert_eq!(Length::from_mm(i64::MAX), None);
    assert_eq!(Length::from_mm(i64::MIN), None);
    assert_eq!(Length::from_mm(0), Some(Length::ZERO));
}

// ---------- rules ----------

#[test]
fn rules_need_both_approver_and_date_and_are_excluded_otherwise() {
    let rules = [
        rule("P", M, Approval::Pending),
        rule(
            "B",
            M,
            Approval::Approved {
                by: "  ".into(),
                date: "d".into(),
            },
        ),
        rule(
            "D",
            M,
            Approval::Approved {
                by: "x".into(),
                date: "\t".into(),
            },
        ),
        rule("OK", 2 * M, approved()),
    ];
    let r = run(
        vec![seg("S", 10 * M)],
        &rules,
        None,
        Some(&catalog(&[30])),
        SelectionPolicy::SmallestAtLeastRequired,
    );
    // Only the approved 2 m rule counts: 10 + 2 = 12 m.
    assert_eq!(r.required_length, Some(Length::from_um(12 * M)));
    let n = r
        .findings
        .iter()
        .filter(|f| f.code == codes::RULE_NOT_APPROVED)
        .count();
    assert_eq!(n, 3);
    assert!(r.is_resolved(), "unapproved rules are warnings only");
}

#[test]
fn contributions_keep_segments_then_rules_then_slack_in_input_order() {
    let rules = [rule("R2", 2, approved()), rule("R1", 1, approved())];
    let pol = slack("SL", 10_000, 0, 1_000_000, approved());
    let r = run(
        vec![seg("S2", 20), seg("S1", 10)],
        &rules,
        Some(&pol),
        Some(&catalog(&[1])),
        SelectionPolicy::SmallestAtLeastRequired,
    );
    let ids: Vec<String> = r
        .contributions
        .iter()
        .map(|c| match &c.source {
            ContributionSource::Segment { segment_id, .. } => segment_id.clone(),
            ContributionSource::Rule { rule_id, .. } => rule_id.clone(),
        })
        .collect();
    assert_eq!(ids, ["S2", "S1", "R2", "R1", "SL"]);
}

#[test]
fn duplicate_rule_ids_block_even_when_unapproved_first() {
    let rules = [rule("A", M, approved()), rule("A", M, approved())];
    let r = run(
        vec![seg("S", M)],
        &rules,
        None,
        Some(&catalog(&[10])),
        SelectionPolicy::SmallestAtLeastRequired,
    );
    assert!(has(&r, codes::RULE_DUPLICATE));
    assert_eq!(r.required_length, None);
}

#[test]
fn approved_negative_rule_is_an_error_and_unapproved_negative_is_only_excluded() {
    let neg_ok = [rule("N", -5, approved())];
    let r = run(
        vec![seg("S", M)],
        &neg_ok,
        None,
        Some(&catalog(&[10])),
        SelectionPolicy::SmallestAtLeastRequired,
    );
    assert!(has(&r, codes::NEGATIVE_LENGTH));
    assert_eq!(r.required_length, None);

    let neg_pending = [rule("N", -5, Approval::Pending)];
    let r = run(
        vec![seg("S", M)],
        &neg_pending,
        None,
        Some(&catalog(&[10])),
        SelectionPolicy::SmallestAtLeastRequired,
    );
    assert!(!has(&r, codes::NEGATIVE_LENGTH));
    assert_eq!(r.required_length, Some(Length::from_um(M)));
}

// ---------- slack percentage min / max edges ----------

fn slack_run(path: i64, pol: &SlackPolicy) -> CalculationResult {
    run(
        vec![seg("S", path)],
        &[],
        Some(pol),
        Some(&catalog_um(&[i64::MAX])),
        SelectionPolicy::SmallestAtLeastRequired,
    )
}

fn slack_term(r: &CalculationResult) -> Option<Length> {
    r.contributions
        .iter()
        .find(|c| {
            matches!(
                &c.source,
                ContributionSource::Rule {
                    kind: RuleKind::Slack,
                    ..
                }
            )
        })
        .map(|c| c.length)
}

#[test]
fn slack_between_bounds_is_the_percentage_of_the_path() {
    // 1 000 000 um x 1 000 bp (10 %) = 100 000 um; bounds [0, 1 000 000].
    let pol = slack("SL", 1_000, 0, 1_000_000, approved());
    let r = slack_run(M, &pol);
    assert_eq!(slack_term(&r), Some(Length::from_um(100_000)));
    assert_eq!(r.required_length, Some(Length::from_um(1_100_000)));
}

#[test]
fn slack_below_min_is_raised_to_min_and_labelled() {
    // 5 % of 1 m = 50 000 um < min 100 000 -> 100 000.
    let pol = slack("SL", 500, 100_000, 400_000, approved());
    let r = slack_run(M, &pol);
    assert_eq!(slack_term(&r), Some(Length::from_um(100_000)));
    let label = &r.contributions.last().unwrap().label;
    assert!(label.contains("relevé au min"), "{label}");
}

#[test]
fn slack_above_max_is_capped_and_labelled() {
    // 50 % of 1 m = 500 000 um > max 200 000 -> 200 000.
    let pol = slack("SL", 5_000, 0, 200_000, approved());
    let r = slack_run(M, &pol);
    assert_eq!(slack_term(&r), Some(Length::from_um(200_000)));
    let label = &r.contributions.last().unwrap().label;
    assert!(label.contains("plafonné au max"), "{label}");
}

#[test]
fn slack_exactly_at_min_or_max_carries_no_bound_note() {
    // 10 % of 1 m = 100 000: equal to min and to max -> unchanged, no suffix.
    let pol = slack("SL", 1_000, 100_000, 100_000, approved());
    let r = slack_run(M, &pol);
    assert_eq!(slack_term(&r), Some(Length::from_um(100_000)));
    let label = &r.contributions.last().unwrap().label;
    assert!(
        !label.contains("relevé") && !label.contains("plafonné"),
        "{label}"
    );
}

#[test]
fn slack_zero_percent_with_zero_min_adds_a_zero_term() {
    let pol = slack("SL", 0, 0, 100, approved());
    let r = slack_run(M, &pol);
    assert_eq!(slack_term(&r), Some(Length::ZERO));
    assert_eq!(r.required_length, Some(Length::from_um(M)));
}

#[test]
fn slack_zero_percent_still_honours_a_minimum() {
    let pol = slack("SL", 0, 250, 1_000, approved());
    let r = slack_run(M, &pol);
    assert_eq!(slack_term(&r), Some(Length::from_um(250)));
    assert_eq!(r.required_length, Some(Length::from_um(M + 250)));
}

#[test]
fn slack_one_hundred_percent_doubles_the_path() {
    // 10 000 bp is the allowed maximum (100 %).
    let pol = slack("SL", 10_000, 0, 10 * M, approved());
    let r = slack_run(M, &pol);
    assert_eq!(slack_term(&r), Some(Length::from_um(M)));
    assert_eq!(r.required_length, Some(Length::from_um(2 * M)));
}

#[test]
fn slack_above_one_hundred_percent_is_invalid() {
    let pol = slack("SL", 10_001, 0, 10 * M, approved());
    let r = slack_run(M, &pol);
    assert!(has(&r, codes::SLACK_POLICY_INVALID));
    assert_eq!(r.required_length, None);
}

#[test]
fn slack_min_above_max_or_negative_bound_is_invalid() {
    for pol in [
        slack("SL", 100, 10, 5, approved()),
        slack("SL", 100, -1, 5, approved()),
        slack("SL", 100, 0, -1, approved()),
    ] {
        let r = slack_run(M, &pol);
        assert!(has(&r, codes::SLACK_POLICY_INVALID), "{pol:?}");
        assert_eq!(r.required_length, None);
    }
}

#[test]
fn slack_rounds_up_to_the_next_micrometre() {
    // 1 um x 1 bp = 0.0001 um -> rounds up to 1 um.
    let pol = slack("SL", 1, 0, 1_000_000, approved());
    assert_eq!(slack_term(&slack_run(1, &pol)), Some(Length::from_um(1)));
    // 10 000 001 um x 1 bp = 1 000.0001 -> 1 001 um (ceil).
    assert_eq!(
        slack_term(&slack_run(10_000_001, &pol)),
        Some(Length::from_um(1_001))
    );
    // 10 000 000 um x 1 bp = exactly 1 000 -> 1 000 (no spurious +1).
    assert_eq!(
        slack_term(&slack_run(10_000_000, &pol)),
        Some(Length::from_um(1_000))
    );
}

#[test]
fn unapproved_slack_is_excluded_with_a_warning() {
    let pol = slack("SL", 1_000, 0, M, Approval::Pending);
    let r = slack_run(M, &pol);
    assert_eq!(slack_term(&r), None);
    assert!(has(&r, codes::RULE_NOT_APPROVED));
    assert_eq!(r.required_length, Some(Length::from_um(M)));
}

#[test]
fn slack_id_clashing_with_a_rule_id_is_a_duplicate() {
    let rules = [rule("SL", 5, approved())];
    let pol = slack("SL", 1_000, 0, M, approved());
    let r = run(
        vec![seg("S", M)],
        &rules,
        Some(&pol),
        Some(&catalog_um(&[i64::MAX])),
        SelectionPolicy::SmallestAtLeastRequired,
    );
    assert!(has(&r, codes::RULE_DUPLICATE));
    assert_eq!(r.required_length, None);
}

#[test]
fn slack_on_a_path_at_the_cap_overflows_instead_of_wrapping() {
    // path = 2^53; 100 % slack = 2^53; total 2^54 > cap.
    let pol = slack("SL", 10_000, 0, i64::MAX, approved());
    let r = run(
        vec![seg("S", MAX_EXACT_UM)],
        &[],
        Some(&pol),
        None,
        SelectionPolicy::SmallestAtLeastRequired,
    );
    assert_eq!(r.measured_path, Some(Length::from_um(MAX_EXACT_UM)));
    assert_eq!(r.required_length, None);
    assert!(has(&r, codes::ARITHMETIC_OVERFLOW));
}

#[test]
fn slack_is_not_applied_to_rules_only_to_the_measured_path() {
    // path 1 m, rule 1 m, 10 % slack = 0.1 m of the PATH (not of 2 m).
    let rules = [rule("A", M, approved())];
    let pol = slack("SL", 1_000, 0, 10 * M, approved());
    let r = run(
        vec![seg("S", M)],
        &rules,
        Some(&pol),
        Some(&catalog_um(&[i64::MAX])),
        SelectionPolicy::SmallestAtLeastRequired,
    );
    assert_eq!(slack_term(&r), Some(Length::from_um(100_000)));
    assert_eq!(r.required_length, Some(Length::from_um(2_100_000)));
}

// ---------- join pieces ----------

fn join(req_m: i64, ms: &[i64]) -> CalculationResult {
    run(
        vec![seg("S", req_m * M)],
        &[],
        None,
        Some(&catalog(ms)),
        SelectionPolicy::JoinFewest,
    )
}

fn pieces_m(r: &CalculationResult) -> Vec<i64> {
    r.stock.pieces().iter().map(|l| l.um() / M).collect()
}

#[test]
fn join_prefers_a_single_cable_when_one_is_long_enough() {
    let r = join(40, &[10, 30, 50]);
    assert_eq!(selected_um(&r), Some(50 * M));
    assert!(!has(&r, codes::STOCK_JOINED));
}

#[test]
fn join_orders_pieces_longest_first_and_warns() {
    // 120 m, catalog [10,30,50]: n = ceil(120/50) = 3; 50+50+30 = 130 is the
    // smallest total >= 120 (50+50+10 = 110 and 50+30+30 = 110 are short).
    let r = join(120, &[10, 30, 50]);
    assert_eq!(pieces_m(&r), vec![50, 50, 30]);
    assert!(has(&r, codes::STOCK_JOINED));
    assert!(r.is_resolved(), "a join is a warning, not an error");
}

#[test]
fn join_exact_multiple_of_the_longest_piece() {
    // 100 m = 50 + 50 exactly.
    assert_eq!(pieces_m(&join(100, &[10, 30, 50])), vec![50, 50]);
}

#[test]
fn join_picks_smallest_total_with_fewest_pieces() {
    // 60 m, catalog [30,40]: two pieces; 30+30 = 60 (total 60) beats 40+30 = 70.
    assert_eq!(pieces_m(&join(60, &[30, 40])), vec![30, 30]);
    // 65 m: 30+30 = 60 is short; 40+30 = 70 beats 40+40 = 80 -> [40, 30].
    assert_eq!(pieces_m(&join(65, &[30, 40])), vec![40, 30]);
    // 7 m, catalog [3,5]: 5+3 = 8 (3+3 = 6 short, 5+5 = 10 bigger).
    assert_eq!(pieces_m(&join(7, &[3, 5])), vec![5, 3]);
}

#[test]
fn join_with_a_single_catalog_length_repeats_it() {
    // 21 m of 7 m cable = three pieces.
    assert_eq!(pieces_m(&join(21, &[7])), vec![7, 7, 7]);
}

#[test]
fn join_at_exactly_max_pieces_is_allowed_and_one_more_is_refused() {
    assert_eq!(MAX_JOIN_PIECES, 8);
    // 400 m = 8 x 50 m.
    let r = join(400, &[10, 50]);
    assert_eq!(pieces_m(&r), vec![50; 8]);
    assert!(has(&r, codes::STOCK_JOINED));
    // 400 m + 1 um needs a 9th piece.
    let r = run(
        vec![seg("S", 400 * M + 1)],
        &[],
        None,
        Some(&catalog(&[10, 50])),
        SelectionPolicy::JoinFewest,
    );
    assert_eq!(r.stock, StockSelection::Unresolved);
    assert!(has(&r, codes::STOCK_EXCEEDS_MAX));
    assert!(!has(&r, codes::STOCK_JOINED));
}

#[test]
fn join_pieces_are_never_shorter_in_total_than_required() {
    let cat = catalog_um(&[3, 5, 11]);
    for req in 12..=60 {
        let r = run(
            vec![seg("S", req)],
            &[],
            None,
            Some(&cat),
            SelectionPolicy::JoinFewest,
        );
        let pieces = r.stock.pieces();
        let total: i64 = pieces.iter().map(|l| l.um()).sum();
        assert!(total >= req, "req {req} total {total}");
        assert!(pieces.len() <= MAX_JOIN_PIECES as usize);
        assert!(
            pieces.windows(2).all(|w| w[0] >= w[1]),
            "req {req} not longest-first: {pieces:?}"
        );
    }
}

#[test]
fn join_ignores_zero_catalog_entries() {
    // [0, 30]: 0 would make "infinite pieces"; it must be ignored, not used.
    let cat = catalog_um(&[0, 30 * M]);
    let r = run(
        vec![seg("S", 50 * M)],
        &[],
        None,
        Some(&cat),
        SelectionPolicy::JoinFewest,
    );
    assert_eq!(pieces_m(&r), vec![30, 30]);
    assert!(has(&r, codes::STOCK_CATALOG_INVALID));
}

#[test]
fn smallest_at_least_policy_never_joins() {
    let r = run(
        vec![seg("S", 120 * M)],
        &[],
        None,
        Some(&catalog(&[10, 30, 50])),
        SelectionPolicy::SmallestAtLeastRequired,
    );
    assert_eq!(r.stock, StockSelection::Unresolved);
    assert!(has(&r, codes::STOCK_EXCEEDS_MAX));
}

// ---------- determinism ----------

#[test]
fn calculation_is_deterministic_and_independent_of_segment_order() {
    let cat = catalog(&[10, 30, 50]);
    let a = simple(
        vec![seg("A", 3 * M), seg("B", 4 * M), seg("C", 5 * M)],
        &cat,
    );
    let a2 = simple(
        vec![seg("A", 3 * M), seg("B", 4 * M), seg("C", 5 * M)],
        &cat,
    );
    assert_eq!(a, a2);
    let rev = simple(
        vec![seg("C", 5 * M), seg("B", 4 * M), seg("A", 3 * M)],
        &cat,
    );
    assert_eq!(a.required_length, rev.required_length);
    assert_eq!(a.stock, rev.stock);
}

// ---------- summarize ----------

#[test]
fn summary_of_no_routes_is_empty_and_zero() {
    let s = summarize(&[]);
    assert_eq!(s.route_count, 0);
    assert_eq!(s.resolved_count, 0);
    assert!(s.unresolved_route_ids.is_empty());
    assert_eq!(s.total_required_resolved, Some(Length::ZERO));
    assert!(s.stock.is_empty());
    assert!(s.margins.is_empty());
}

#[test]
fn summary_of_only_unresolved_routes_has_no_numbers() {
    let a = run(
        vec![unresolved("S")],
        &[],
        None,
        Some(&catalog(&[10])),
        SelectionPolicy::SmallestAtLeastRequired,
    );
    let b = run(
        vec![],
        &[],
        None,
        None,
        SelectionPolicy::SmallestAtLeastRequired,
    );
    let s = summarize(&[a, b]);
    assert_eq!(s.route_count, 2);
    assert_eq!(s.resolved_count, 0);
    assert_eq!(
        s.unresolved_route_ids,
        vec!["R".to_string(), "R".to_string()]
    );
    assert_eq!(s.total_required_resolved, Some(Length::ZERO));
    assert!(s.stock.is_empty() && s.margins.is_empty());
}

#[test]
fn summary_margin_is_zero_at_an_exact_stock_length() {
    let cat = catalog(&[10, 30]);
    let r = simple(vec![seg("S", 30 * M)], &cat);
    let s = summarize(&[r]);
    assert_eq!(s.margins.len(), 1);
    assert_eq!(s.margins[0].margin, Length::ZERO);
    assert_eq!(s.total_required_resolved, Some(Length::from_um(30 * M)));
}

#[test]
fn summary_counts_every_joined_piece_and_its_margin() {
    // 120 m -> [50, 50, 30] = 130 m supplied: margin 10 m; 3 pieces in 2 lines.
    let r = join(120, &[10, 30, 50]);
    let s = summarize(&[r]);
    assert_eq!(s.resolved_count, 1);
    assert_eq!(s.margins[0].margin, Length::from_um(10 * M));
    let lines: Vec<(i64, u32)> = s
        .stock
        .iter()
        .map(|l| (l.length.um() / M, l.count))
        .collect();
    // BTreeMap order: ascending length within one catalog revision.
    assert_eq!(lines, vec![(30, 1), (50, 2)]);
}

#[test]
fn summary_groups_by_catalog_revision_then_length() {
    let c1 = StockCatalog {
        revision: "A".into(),
        lengths: vec![Length::from_um(10 * M)],
    };
    let c2 = StockCatalog {
        revision: "B".into(),
        lengths: vec![Length::from_um(10 * M)],
    };
    let results = [
        simple(vec![seg("S", M)], &c2),
        simple(vec![seg("S", M)], &c1),
        simple(vec![seg("S", 2 * M)], &c1),
    ];
    let s = summarize(&results);
    let lines: Vec<(&str, i64, u32)> = s
        .stock
        .iter()
        .map(|l| (l.catalog_revision.as_str(), l.length.um() / M, l.count))
        .collect();
    assert_eq!(lines, vec![("A", 10, 2), ("B", 10, 1)]);
    assert_eq!(s.total_required_resolved, Some(Length::from_um(4 * M)));
}

#[test]
fn summary_route_with_a_catalog_error_is_listed_unresolved_even_with_a_required_length() {
    // Zero catalog entry => STOCK_CATALOG_INVALID (Error): not resolved, so it
    // contributes no totals even though stock was selected.
    let cat = catalog_um(&[0, 10 * M]);
    let r = simple(vec![seg("S", M)], &cat);
    assert!(r.required_length.is_some());
    assert!(!r.is_resolved());
    let s = summarize(&[r]);
    assert_eq!(s.resolved_count, 0);
    assert_eq!(s.unresolved_route_ids.len(), 1);
    assert_eq!(s.total_required_resolved, Some(Length::ZERO));
    assert!(s.stock.is_empty());
}

#[test]
fn summary_total_over_the_cap_is_refused_and_stays_refused() {
    // Route 1 required exactly 2^53; route 2 adds 1 -> 2^53 + 1 > cap -> None;
    // a later small route cannot bring it back to Some.
    let big = catalog_um(&[MAX_EXACT_UM]);
    let r1 = simple(vec![seg("S", MAX_EXACT_UM)], &big);
    let r2 = simple(vec![seg("S", 1)], &big);
    let r3 = simple(vec![seg("S", 1)], &big);
    assert!(r1.is_resolved() && r2.is_resolved());
    let s = summarize(&[r1.clone(), r2, r3]);
    assert_eq!(s.resolved_count, 3);
    assert_eq!(s.total_required_resolved, None);
    // Stock and margins are still reported per route.
    assert_eq!(s.margins.len(), 3);

    // Exactly at the cap is still fine.
    let s = summarize(&[r1]);
    assert_eq!(
        s.total_required_resolved,
        Some(Length::from_um(MAX_EXACT_UM))
    );
}

#[test]
fn summary_preserves_input_order_for_margins_and_unresolved_ids() {
    let cat = catalog(&[10]);
    let mk = |id: &str, um: i64| {
        let route = Route {
            id: id.into(),
            segments: vec![seg("S", um)],
        };
        calculate(&CalculationInput {
            route: &route,
            rules: &[],
            slack: None,
            catalog: Some(&cat),
            policy: SelectionPolicy::SmallestAtLeastRequired,
        })
    };
    let results = [mk("Z", M), mk("TOO-LONG", 11 * M), mk("A", 2 * M)];
    let s = summarize(&results);
    let ids: Vec<&str> = s.margins.iter().map(|m| m.route_id.as_str()).collect();
    assert_eq!(ids, ["Z", "A"]);
    assert_eq!(s.unresolved_route_ids, vec!["TOO-LONG".to_string()]);
    // margins: 10 - 1 = 9 m and 10 - 2 = 8 m.
    assert_eq!(s.margins[0].margin, Length::from_um(9 * M));
    assert_eq!(s.margins[1].margin, Length::from_um(8 * M));
}
