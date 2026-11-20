//! DTO serialisation tests and UI fixture generation. All data is synthetic.
//! Regenerate the committed fixtures with `UPDATE_FIXTURES=1 cargo test -p cablepath-app-dto`.

use cablepath_app_dto::CalculationResultDto;
use cablepath_domain::*;
use serde_json::json;
use std::path::PathBuf;

const M: i64 = 1_000_000;

fn measured(id: &str, um: i64) -> RouteSegment {
    RouteSegment {
        id: id.into(),
        source: SourceRef(format!("synthetic.dxf#{id}")),
        status: SegmentStatus::Measured(Length::from_um(um)),
    }
}

fn rule(id: &str, name: &str, kind: RuleKind, um: i64, approved: bool) -> RoutingRule {
    RoutingRule {
        id: id.into(),
        name: name.into(),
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

fn run(route: &Route, rules: &[RoutingRule]) -> CalculationResultDto {
    let cat = catalog();
    let r = calculate(&CalculationInput {
        route,
        rules,
        slack: None,
        catalog: Some(&cat),
        policy: SelectionPolicy::SmallestAtLeastRequired,
    });
    CalculationResultDto::from(&r)
}

fn resolved_dto() -> CalculationResultDto {
    let route = Route {
        id: "R-001".into(),
        segments: vec![measured("S1", 12_400_000), measured("S2", 6_000_000)],
    };
    let rules = [
        rule(
            "V1",
            "Vertical rise",
            RuleKind::VerticalTransition,
            6 * M,
            true,
        ),
        rule("SL1", "Slack", RuleKind::Slack, 1_500_000, true),
    ];
    run(&route, &rules)
}

fn unresolved_dto() -> CalculationResultDto {
    let route = Route {
        id: "R-002".into(),
        segments: vec![
            measured("S1", 12_400_000),
            RouteSegment {
                id: "S2".into(),
                source: SourceRef("synthetic.dxf#S2".into()),
                status: SegmentStatus::Unresolved {
                    reason: "spline not supported".into(),
                },
            },
        ],
    };
    let rules = [
        rule(
            "V1",
            "Vertical rise",
            RuleKind::VerticalTransition,
            6 * M,
            true,
        ),
        rule("AL1", "Pending allowance", RuleKind::Allowance, M, false),
    ];
    run(&route, &rules)
}

fn to_json(dto: &CalculationResultDto) -> String {
    let mut s = serde_json::to_string_pretty(dto).unwrap();
    s.push('\n');
    s
}

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../apps/desktop-ui/fixtures")
        .join(name)
}

#[test]
fn resolved_result_serialises_to_contract_shape() {
    let v = serde_json::to_value(resolved_dto()).unwrap();
    assert_eq!(
        v,
        json!({
            "engine_version": ENGINE_VERSION,
            "route_id": "R-001",
            "contributions": [
                {"label": "segment S1",
                 "source": {"type": "Segment", "segment_id": "S1", "source": "synthetic.dxf#S1"},
                 "length_um": 12_400_000},
                {"label": "segment S2",
                 "source": {"type": "Segment", "segment_id": "S2", "source": "synthetic.dxf#S2"},
                 "length_um": 6_000_000},
                {"label": "Vertical rise",
                 "source": {"type": "Rule", "rule_id": "V1", "kind": "VerticalTransition", "revision": 1},
                 "length_um": 6_000_000},
                {"label": "Slack",
                 "source": {"type": "Rule", "rule_id": "SL1", "kind": "Slack", "revision": 1},
                 "length_um": 1_500_000}
            ],
            "unresolved_segments": [],
            "measured_path_um": 18_400_000,
            "required_length_um": 25_900_000,
            "stock": {"type": "Selected", "length_um": 30_000_000, "catalog_revision": "CAT-2026-01"},
            "findings": [],
            "resolved": true
        })
    );
}

#[test]
fn unresolved_result_serialises_nulls_and_findings() {
    let v = serde_json::to_value(unresolved_dto()).unwrap();
    assert_eq!(
        v,
        json!({
            "engine_version": ENGINE_VERSION,
            "route_id": "R-002",
            "contributions": [
                {"label": "segment S1",
                 "source": {"type": "Segment", "segment_id": "S1", "source": "synthetic.dxf#S1"},
                 "length_um": 12_400_000},
                {"label": "Vertical rise",
                 "source": {"type": "Rule", "rule_id": "V1", "kind": "VerticalTransition", "revision": 1},
                 "length_um": 6_000_000}
            ],
            "unresolved_segments": [
                {"segment_id": "S2", "source": "synthetic.dxf#S2", "reason": "spline not supported"}
            ],
            "measured_path_um": null,
            "required_length_um": null,
            "stock": {"type": "Unresolved"},
            "findings": [
                {"severity": "Error", "code": "SEGMENT_UNRESOLVED", "subject": "S2",
                 "message": "segment could not be measured: spline not supported"},
                {"severity": "Warning", "code": "RULE_NOT_APPROVED", "subject": "AL1",
                 "message": "rule has no complete approval (approver and date) and was excluded"}
            ],
            "resolved": false
        })
    );
}

#[test]
fn fixtures_match_fresh_output() {
    let cases = [
        ("resolved.json", to_json(&resolved_dto())),
        ("unresolved.json", to_json(&unresolved_dto())),
    ];
    let update = std::env::var_os("UPDATE_FIXTURES").is_some();
    for (name, fresh) in cases {
        let path = fixture_path(name);
        if update {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, &fresh).unwrap();
        }
        let committed = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("missing fixture {}: {e}", path.display()));
        assert_eq!(
            committed, fresh,
            "{name} drifted; run UPDATE_FIXTURES=1 cargo test -p cablepath-app-dto"
        );
    }
}

fn invalid_catalog_dto() -> CalculationResultDto {
    let route = Route {
        id: "R-003".into(),
        segments: vec![measured("S1", 12_400_000), measured("S2", 6_000_000)],
    };
    let cat = StockCatalog {
        revision: "CAT-BAD".into(),
        lengths: vec![Length::from_um(0), Length::from_um(30 * M)],
    };
    let r = calculate(&CalculationInput {
        route: &route,
        rules: &[],
        slack: None,
        catalog: Some(&cat),
        policy: SelectionPolicy::SmallestAtLeastRequired,
    });
    CalculationResultDto::from(&r)
}

#[test]
fn invalid_catalog_result_has_numbers_but_is_not_resolved() {
    let d = invalid_catalog_dto();
    assert_eq!(d.required_length_um, Some(18_400_000));
    assert!(!d.resolved);
    assert!(d.findings.iter().any(|f| f.code == "STOCK_CATALOG_INVALID"));
}

#[test]
fn invalid_catalog_fixture_matches_fresh_output() {
    let fresh = to_json(&invalid_catalog_dto());
    let path = fixture_path("stock-invalid.json");
    if std::env::var_os("UPDATE_FIXTURES").is_some() {
        std::fs::write(&path, &fresh).unwrap();
    }
    let committed = std::fs::read_to_string(&path).expect("missing stock-invalid.json");
    assert_eq!(
        committed, fresh,
        "run UPDATE_FIXTURES=1 cargo test -p cablepath-app-dto"
    );
}

#[test]
fn missing_length_keys_are_a_deserialize_error_but_null_is_fine() {
    let mut v = serde_json::to_value(unresolved_dto()).unwrap();
    assert!(serde_json::from_value::<CalculationResultDto>(v.clone()).is_ok());
    for key in ["measured_path_um", "required_length_um"] {
        let mut m = v.clone();
        m.as_object_mut().unwrap().remove(key);
        assert!(
            serde_json::from_value::<CalculationResultDto>(m).is_err(),
            "{key} missing must fail"
        );
    }
    v.as_object_mut().unwrap().remove("unresolved_segments");
    assert!(serde_json::from_value::<CalculationResultDto>(v).is_err());
}

#[test]
fn source_file_dto_requires_an_explicit_stored_path() {
    use cablepath_app_dto::SourceFileDto;
    let base = r#""id":"SRC-1","sha256":"ab","original_name":"a.csv","original_path":"C:/a.csv","policy":"link","media_type":"text/csv","size_bytes":3,"registered_at":"2026-11-17T00:00:00Z","newly_registered":true"#;
    let missing = format!("{{{base}}}");
    assert!(serde_json::from_str::<SourceFileDto>(&missing).is_err());
    let explicit = format!("{{{base},\"stored_path\":null}}");
    let dto: SourceFileDto = serde_json::from_str(&explicit).unwrap();
    assert_eq!(dto.stored_path, None);
}
