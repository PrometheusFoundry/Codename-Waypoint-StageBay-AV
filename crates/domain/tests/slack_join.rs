//! Golden tests for ADR-0003: percentage slack with a min/max per cable type,
//! and "join the fewest cables" when a run is longer than the longest stock
//! length. Written by GIDEON before the implementation. Synthetic data only.

use cablepath_domain::*;

/// One foot in micrometres (exact: 304.8 mm).
const FT: i64 = 304_800;

fn seg(id: &str, um: i64) -> RouteSegment {
    RouteSegment {
        id: id.into(),
        source: SourceRef(format!("synthetic.dxf#{id}")),
        status: SegmentStatus::Measured(Length::from_um(um)),
    }
}

fn route(segments: Vec<RouteSegment>) -> Route {
    Route {
        id: "C-001".into(),
        segments,
    }
}

fn approved() -> Approval {
    Approval::Approved {
        by: "TD".into(),
        date: "2026-11-20".into(),
    }
}

/// 10 %, min 3 ft, max 15 ft.
fn slack(approval: Approval) -> SlackPolicy {
    SlackPolicy {
        id: "SLK-SDI".into(),
        name: "Mou SDI".into(),
        percent_bp: 1_000,
        min: Length::from_um(3 * FT),
        max: Length::from_um(15 * FT),
        approval,
        revision: 2,
    }
}

/// Feet reels: 25, 50, 75, 100, 150.
fn feet_catalog() -> StockCatalog {
    StockCatalog {
        revision: "INV-T/SDI".into(),
        lengths: [25, 50, 75, 100, 150]
            .iter()
            .map(|f| Length::from_um(f * FT))
            .collect(),
    }
}

fn calc(
    route: &Route,
    slack: Option<&SlackPolicy>,
    catalog: Option<&StockCatalog>,
    policy: SelectionPolicy,
) -> CalculationResult {
    calculate(&CalculationInput {
        route,
        rules: &[],
        slack,
        catalog,
        policy,
    })
}

fn codes_of(r: &CalculationResult) -> Vec<&'static str> {
    r.findings.iter().map(|f| f.code).collect()
}

// --- Percentage slack ---

#[test]
fn slack_percent_between_min_and_max() {
    // 80 ft measured, 10 % = 8 ft (between 3 and 15).
    let r = route(vec![seg("S1", 80 * FT)]);
    let s = slack(approved());
    let res = calc(&r, Some(&s), None, SelectionPolicy::SmallestAtLeastRequired);
    assert_eq!(res.measured_path, Some(Length::from_um(80 * FT)));
    assert_eq!(res.required_length, Some(Length::from_um(88 * FT)));
    let last = res.contributions.last().unwrap();
    assert_eq!(last.length, Length::from_um(8 * FT));
    assert_eq!(
        last.source,
        ContributionSource::Rule {
            rule_id: "SLK-SDI".into(),
            kind: RuleKind::Slack,
            revision: 2,
        }
    );
    assert!(
        last.label.contains("10 %"),
        "label shows the rate: {}",
        last.label
    );
}

#[test]
fn slack_percent_is_raised_to_the_minimum() {
    // 10 ft measured, 10 % = 1 ft -> min 3 ft.
    let r = route(vec![seg("S1", 10 * FT)]);
    let res = calc(
        &r,
        Some(&slack(approved())),
        None,
        SelectionPolicy::SmallestAtLeastRequired,
    );
    assert_eq!(res.required_length, Some(Length::from_um(13 * FT)));
    assert!(res.contributions.last().unwrap().label.contains("min"));
}

#[test]
fn slack_percent_is_capped_at_the_maximum() {
    // 400 ft measured, 10 % = 40 ft -> max 15 ft.
    let r = route(vec![seg("S1", 400 * FT)]);
    let res = calc(
        &r,
        Some(&slack(approved())),
        None,
        SelectionPolicy::SmallestAtLeastRequired,
    );
    assert_eq!(res.required_length, Some(Length::from_um(415 * FT)));
    assert!(res.contributions.last().unwrap().label.contains("max"));
}

#[test]
fn slack_percent_rounds_up_to_the_micrometre() {
    // 1 um * 10 % = 0.1 um -> 1 um (never down). No min/max in the way.
    let r = route(vec![seg("S1", 1)]);
    let mut s = slack(approved());
    s.min = Length::ZERO;
    let res = calc(&r, Some(&s), None, SelectionPolicy::SmallestAtLeastRequired);
    assert_eq!(res.required_length, Some(Length::from_um(2)));
}

#[test]
fn unapproved_slack_is_excluded_with_a_warning() {
    let r = route(vec![seg("S1", 80 * FT)]);
    let res = calc(
        &r,
        Some(&slack(Approval::Pending)),
        None,
        SelectionPolicy::SmallestAtLeastRequired,
    );
    assert_eq!(res.required_length, Some(Length::from_um(80 * FT)));
    assert!(codes_of(&res).contains(&codes::RULE_NOT_APPROVED));
}

#[test]
fn slack_with_min_above_max_is_an_error_and_no_length() {
    let r = route(vec![seg("S1", 80 * FT)]);
    let mut s = slack(approved());
    s.min = Length::from_um(20 * FT);
    let res = calc(&r, Some(&s), None, SelectionPolicy::SmallestAtLeastRequired);
    assert_eq!(res.required_length, None);
    assert!(codes_of(&res).contains(&codes::SLACK_POLICY_INVALID));
    assert!(!res.is_resolved());
}

#[test]
fn slack_is_never_applied_to_an_unresolved_route() {
    let r = route(vec![
        seg("S1", 80 * FT),
        RouteSegment {
            id: "S2".into(),
            source: SourceRef("synthetic.dxf#S2".into()),
            status: SegmentStatus::Unresolved {
                reason: "spline".into(),
            },
        },
    ]);
    let res = calc(
        &r,
        Some(&slack(approved())),
        None,
        SelectionPolicy::SmallestAtLeastRequired,
    );
    assert_eq!(res.required_length, None);
    assert!(
        !res.contributions
            .iter()
            .any(|c| matches!(c.source, ContributionSource::Rule { .. }))
    );
}

// --- Join the fewest cables ---

#[test]
fn join_fewest_uses_one_cable_when_one_is_long_enough() {
    let r = route(vec![seg("S1", 60 * FT)]);
    let res = calc(&r, None, Some(&feet_catalog()), SelectionPolicy::JoinFewest);
    assert_eq!(
        res.stock,
        StockSelection::Selected {
            length: Length::from_um(75 * FT),
            catalog_revision: "INV-T/SDI".into(),
        }
    );
    assert!(!codes_of(&res).contains(&codes::STOCK_JOINED));
}

#[test]
fn join_fewest_picks_two_cables_with_the_smallest_total() {
    // 210 ft > 150 ft: two cables. Smallest total >= 210 with two pieces is
    // 225 (150 + 75); longest pieces first.
    let r = route(vec![seg("S1", 210 * FT)]);
    let res = calc(&r, None, Some(&feet_catalog()), SelectionPolicy::JoinFewest);
    assert_eq!(
        res.stock,
        StockSelection::Joined {
            lengths: vec![Length::from_um(150 * FT), Length::from_um(75 * FT)],
            catalog_revision: "INV-T/SDI".into(),
        }
    );
    assert!(res.is_resolved(), "a join is a warning, not an error");
    let joined = res
        .findings
        .iter()
        .find(|f| f.code == codes::STOCK_JOINED)
        .expect("join is reported");
    assert_eq!(joined.severity, Severity::Warning);
    assert_eq!(joined.subject, "C-001");
}

#[test]
fn join_fewest_prefers_fewer_cables_over_a_smaller_total() {
    // 290 ft: two cables (150 + 150 = 300) beat three (e.g. 100+100+100).
    let r = route(vec![seg("S1", 290 * FT)]);
    let res = calc(&r, None, Some(&feet_catalog()), SelectionPolicy::JoinFewest);
    assert_eq!(
        res.stock,
        StockSelection::Joined {
            lengths: vec![Length::from_um(150 * FT); 2],
            catalog_revision: "INV-T/SDI".into(),
        }
    );
}

#[test]
fn join_fewest_ties_prefer_longer_pieces_first() {
    // 175 ft with two pieces: 150+25 = 175 and 100+75 = 175 tie; the
    // sequence with the longer first piece wins (150 + 25).
    let r = route(vec![seg("S1", 175 * FT)]);
    let res = calc(&r, None, Some(&feet_catalog()), SelectionPolicy::JoinFewest);
    assert_eq!(
        res.stock,
        StockSelection::Joined {
            lengths: vec![Length::from_um(150 * FT), Length::from_um(25 * FT)],
            catalog_revision: "INV-T/SDI".into(),
        }
    );
}

#[test]
fn join_fewest_includes_slack_in_the_required_length() {
    // 140 ft + 10 % (14 ft) = 154 ft > 150 ft: two cables, 150 + 25.
    let r = route(vec![seg("S1", 140 * FT)]);
    let res = calc(
        &r,
        Some(&slack(approved())),
        Some(&feet_catalog()),
        SelectionPolicy::JoinFewest,
    );
    assert_eq!(res.required_length, Some(Length::from_um(154 * FT)));
    assert_eq!(
        res.stock,
        StockSelection::Joined {
            lengths: vec![Length::from_um(150 * FT), Length::from_um(25 * FT)],
            catalog_revision: "INV-T/SDI".into(),
        }
    );
}

#[test]
fn join_fewest_refuses_more_than_the_piece_limit() {
    let over = (MAX_JOIN_PIECES as i64) * 150 * FT + 1;
    let r = route(vec![seg("S1", over)]);
    let res = calc(&r, None, Some(&feet_catalog()), SelectionPolicy::JoinFewest);
    assert_eq!(res.stock, StockSelection::Unresolved);
    assert!(codes_of(&res).contains(&codes::STOCK_EXCEEDS_MAX));
    assert!(!res.is_resolved());
}

#[test]
fn smallest_policy_still_refuses_runs_longer_than_the_catalog() {
    let r = route(vec![seg("S1", 210 * FT)]);
    let res = calc(
        &r,
        None,
        Some(&feet_catalog()),
        SelectionPolicy::SmallestAtLeastRequired,
    );
    assert_eq!(res.stock, StockSelection::Unresolved);
    assert!(codes_of(&res).contains(&codes::STOCK_EXCEEDS_MAX));
}

#[test]
fn summary_counts_every_joined_piece_and_the_margin_over_the_total() {
    let r = route(vec![seg("S1", 210 * FT)]);
    let res = calc(&r, None, Some(&feet_catalog()), SelectionPolicy::JoinFewest);
    let s = summarize(&[res]);
    assert_eq!(s.resolved_count, 1);
    assert_eq!(
        s.stock,
        vec![
            StockLine {
                catalog_revision: "INV-T/SDI".into(),
                length: Length::from_um(75 * FT),
                count: 1,
            },
            StockLine {
                catalog_revision: "INV-T/SDI".into(),
                length: Length::from_um(150 * FT),
                count: 1,
            },
        ]
    );
    assert_eq!(s.margins[0].margin, Length::from_um(15 * FT));
}

#[test]
fn join_search_is_deterministic_and_fast_on_a_large_catalog() {
    // 20 lengths, a run needing the full piece limit; must finish quickly.
    let cat = StockCatalog {
        revision: "BIG".into(),
        lengths: (1..=20).map(|i| Length::from_um(i * 7 * FT + 13)).collect(),
    };
    let max = 20 * 7 * FT + 13;
    let r = route(vec![seg("S1", max * (MAX_JOIN_PIECES as i64 - 1) + 5 * FT)]);
    let a = calc(&r, None, Some(&cat), SelectionPolicy::JoinFewest);
    let b = calc(&r, None, Some(&cat), SelectionPolicy::JoinFewest);
    assert_eq!(a, b);
    let StockSelection::Joined { lengths, .. } = &a.stock else {
        panic!("expected a join, got {:?}", a.stock);
    };
    assert_eq!(lengths.len(), MAX_JOIN_PIECES as usize);
    let total: i64 = lengths.iter().map(|l| l.um()).sum();
    assert!(total >= a.required_length.unwrap().um());
}
