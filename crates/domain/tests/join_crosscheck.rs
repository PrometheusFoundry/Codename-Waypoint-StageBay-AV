//! Cross-check of ADR-0003 joins, ported from the parallel implementation in
//! PR #20 (hand-computed expectations, independent of `slack_join.rs`).
//! Adapted to this engine: joining is opt-in through
//! `SelectionPolicy::JoinFewest`, the variant field is `lengths`, and the
//! STOCK_JOINED subject is the route id. Synthetic data only.

use cablepath_domain::*;

const FT: i64 = 304_800;
/// 40 m = 131.2 ft.
const FORTY_M: i64 = 40_000_000;

fn seg(id: &str, um: i64) -> RouteSegment {
    RouteSegment {
        id: id.into(),
        source: SourceRef(format!("synthetic.dxf#{id}")),
        status: SegmentStatus::Measured(Length::from_um(um)),
    }
}

fn route(um: i64) -> Route {
    Route {
        id: "R-001".into(),
        segments: vec![seg("S", um)],
    }
}

fn ft_catalog(rev: &str, feet: &[i64]) -> StockCatalog {
    StockCatalog {
        revision: rev.into(),
        lengths: feet.iter().map(|f| Length::from_um(f * FT)).collect(),
    }
}

fn run(rt: &Route, cat: &StockCatalog) -> CalculationResult {
    calculate(&CalculationInput {
        route: rt,
        rules: &[],
        slack: None,
        catalog: Some(cat),
        policy: SelectionPolicy::JoinFewest,
    })
}

fn has(r: &CalculationResult, code: &str, sev: Severity) -> bool {
    r.findings
        .iter()
        .any(|f| f.code == code && f.severity == sev)
}

fn pieces_ft(r: &CalculationResult) -> Option<Vec<i64>> {
    match &r.stock {
        StockSelection::Joined { lengths, .. } => {
            Some(lengths.iter().map(|p| p.um() / FT).collect())
        }
        _ => None,
    }
}

#[test]
fn single_stock_that_fits_is_unchanged() {
    let cat = ft_catalog("XLR3-R1", &[10, 25, 50, 100]);
    let r = run(&route(40 * FT), &cat);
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
fn fewest_pieces_with_least_excess() {
    // 131.2 ft, max 100 -> k = 2; 100+50 = 150 is the smallest pair >= 131.2.
    let cat = ft_catalog("XLR3-R1", &[10, 25, 50, 100]);
    let r = run(&route(FORTY_M), &cat);
    assert_eq!(pieces_ft(&r), Some(vec![100, 50]));
    assert!(r.is_resolved());
}

#[test]
fn tie_prefers_longest_first() {
    // 140 ft over {50,75,100}: 75+75 and 100+50 both 150; [100,50] wins.
    let cat = ft_catalog("T", &[50, 75, 100]);
    assert_eq!(pieces_ft(&run(&route(140 * FT), &cat)), Some(vec![100, 50]));
}

#[test]
fn exactly_k_times_max() {
    let cat = ft_catalog("T", &[100]);
    assert_eq!(
        pieces_ft(&run(&route(200 * FT), &cat)),
        Some(vec![100, 100])
    );
    assert_eq!(
        pieces_ft(&run(&route(200 * FT + 1), &cat)),
        Some(vec![100, 100, 100])
    );
}

#[test]
fn cap_is_eight_pieces() {
    let cat = ft_catalog("T", &[100]);
    assert_eq!(pieces_ft(&run(&route(800 * FT), &cat)), Some(vec![100; 8]));
    let r = run(&route(800 * FT + 1), &cat);
    assert_eq!(r.stock, StockSelection::Unresolved);
    assert!(has(&r, codes::STOCK_EXCEEDS_MAX, Severity::Error));
    assert!(!has(&r, codes::STOCK_JOINED, Severity::Warning));
    assert!(!r.is_resolved());
}

#[test]
fn never_panics_near_the_limits() {
    let huge = StockCatalog {
        revision: "H".into(),
        lengths: vec![Length::from_um(i64::MAX)],
    };
    assert!(matches!(
        run(&route(FT), &huge).stock,
        StockSelection::Selected { .. }
    ));
    let tiny = StockCatalog {
        revision: "T".into(),
        lengths: vec![Length::from_um(1)],
    };
    let r = run(&route(MAX_EXACT_UM), &tiny);
    assert_eq!(r.stock, StockSelection::Unresolved);
    assert!(has(&r, codes::STOCK_EXCEEDS_MAX, Severity::Error));
    let half = StockCatalog {
        revision: "HALF".into(),
        lengths: vec![Length::from_um(MAX_EXACT_UM / 2)],
    };
    assert_eq!(
        run(&route(MAX_EXACT_UM), &half).stock,
        StockSelection::Joined {
            lengths: vec![Length::from_um(MAX_EXACT_UM / 2); 2],
            catalog_revision: "HALF".into()
        }
    );
}

#[test]
fn catalog_order_does_not_change_the_answer() {
    let a = run(&route(FORTY_M), &ft_catalog("R", &[100, 10, 50, 25, 50]));
    let b = run(&route(FORTY_M), &ft_catalog("R", &[10, 25, 50, 100]));
    assert_eq!(a.stock, b.stock);
}

#[test]
fn invalid_catalog_lengths_are_ignored_and_reported() {
    let cat = StockCatalog {
        revision: "BAD".into(),
        lengths: vec![
            Length::ZERO,
            Length::from_um(-50 * FT),
            Length::from_um(100 * FT),
            Length::from_um(50 * FT),
        ],
    };
    let r = run(&route(FORTY_M), &cat);
    assert_eq!(pieces_ft(&r), Some(vec![100, 50]));
    assert!(has(&r, codes::STOCK_CATALOG_INVALID, Severity::Error));
}

#[test]
fn join_warns_and_leaves_required_unchanged() {
    let r = run(&route(FORTY_M), &ft_catalog("XLR3-R1", &[10, 25, 50, 100]));
    assert_eq!(r.required_length, Some(Length::from_um(FORTY_M)));
    let f = r
        .findings
        .iter()
        .find(|f| f.code == codes::STOCK_JOINED)
        .expect("STOCK_JOINED");
    assert_eq!(f.severity, Severity::Warning);
    assert!(f.message.contains("1 coupler"), "{}", f.message);
}

#[test]
fn summary_counts_each_piece_and_margin() {
    let s = summarize(&[run(&route(FORTY_M), &ft_catalog("X", &[10, 25, 50, 100]))]);
    assert_eq!(s.resolved_count, 1);
    let counts: Vec<(i64, u32)> = s
        .stock
        .iter()
        .map(|l| (l.length.um() / FT, l.count))
        .collect();
    assert_eq!(counts, vec![(50, 1), (100, 1)]);
    // 150 ft = 45_720_000 um, minus 40_000_000.
    assert_eq!(s.margins[0].margin, Length::from_um(5_720_000));
}
