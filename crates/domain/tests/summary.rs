//! Project takeoff totals. Synthetic data only.
use cablepath_domain::*;

const M: i64 = 1_000_000;

fn seg(id: &str, um: i64) -> RouteSegment {
    RouteSegment {
        id: id.into(),
        source: SourceRef(format!("synthetic.dxf#{id}")),
        status: SegmentStatus::Measured(Length::from_um(um)),
    }
}

fn catalog() -> StockCatalog {
    StockCatalog {
        revision: "CAT-T".into(),
        lengths: [10, 30, 50]
            .iter()
            .map(|m| Length::from_um(m * M))
            .collect(),
    }
}

fn calc(id: &str, segments: Vec<RouteSegment>, cat: Option<&StockCatalog>) -> CalculationResult {
    let route = Route {
        id: id.into(),
        segments,
    };
    calculate(&CalculationInput {
        route: &route,
        rules: &[],
        slack: None,
        catalog: cat,
        policy: SelectionPolicy::SmallestAtLeastRequired,
    })
}

#[test]
fn totals_count_only_resolved_routes() {
    let cat = catalog();
    let results = [
        calc("A", vec![seg("S", 25 * M)], Some(&cat)),
        calc(
            "B",
            vec![RouteSegment {
                id: "S".into(),
                source: SourceRef("x".into()),
                status: SegmentStatus::Unresolved {
                    reason: "spline".into(),
                },
            }],
            Some(&cat),
        ),
        calc("C", vec![seg("S", 8 * M)], Some(&cat)),
        calc("D", vec![seg("S", 26 * M)], Some(&cat)),
    ];
    let s = summarize(&results);
    assert_eq!(s.route_count, 4);
    assert_eq!(s.resolved_count, 3);
    assert_eq!(s.unresolved_route_ids, vec!["B".to_string()]);
    assert_eq!(s.total_required_resolved, Some(Length::from_um(59 * M)));
    assert_eq!(
        s.stock,
        vec![
            StockLine {
                catalog_revision: "CAT-T".into(),
                length: Length::from_um(10 * M),
                count: 1
            },
            StockLine {
                catalog_revision: "CAT-T".into(),
                length: Length::from_um(30 * M),
                count: 2
            },
        ]
    );
    assert_eq!(
        s.margins,
        vec![
            RouteMargin {
                route_id: "A".into(),
                margin: Length::from_um(5 * M)
            },
            RouteMargin {
                route_id: "C".into(),
                margin: Length::from_um(2 * M)
            },
            RouteMargin {
                route_id: "D".into(),
                margin: Length::from_um(4 * M)
            },
        ]
    );
}

#[test]
fn route_without_catalog_is_unresolved_in_totals() {
    let s = summarize(&[calc("A", vec![seg("S", 25 * M)], None)]);
    assert_eq!(s.resolved_count, 0);
    assert_eq!(s.unresolved_route_ids, vec!["A".to_string()]);
    assert_eq!(s.total_required_resolved, Some(Length::ZERO));
    assert!(s.stock.is_empty() && s.margins.is_empty());
}

#[test]
fn total_above_exact_cap_is_refused() {
    let big = StockCatalog {
        revision: "BIG".into(),
        lengths: vec![Length::from_um(MAX_EXACT_UM)],
    };
    let half = MAX_EXACT_UM / 2 + 1;
    let s = summarize(&[
        calc("A", vec![seg("S", half)], Some(&big)),
        calc("B", vec![seg("S", half)], Some(&big)),
    ]);
    assert_eq!(s.resolved_count, 2);
    assert_eq!(s.total_required_resolved, None);
}

#[test]
fn empty_project_has_zero_totals() {
    let s = summarize(&[]);
    assert_eq!((s.route_count, s.resolved_count), (0, 0));
    assert_eq!(s.total_required_resolved, Some(Length::ZERO));
}
