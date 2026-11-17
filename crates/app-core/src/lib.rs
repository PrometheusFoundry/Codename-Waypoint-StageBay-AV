//! Application layer behind the desktop shell. Pure Rust: no Tauri, no I/O.
//! The Tauri commands delegate to a `ProjectSource`; the UI never sends
//! geometry or lengths, only a route id.

use cablepath_app_dto::CalculationResultDto;
use cablepath_domain::*;
use serde::{Serialize, Serializer};

pub use cablepath_app_dto::RouteSummary;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppError {
    UnknownRoute(String),
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AppError::UnknownRoute(id) => write!(f, "unknown route id: {id}"),
        }
    }
}

impl std::error::Error for AppError {}

/// Crosses the Tauri boundary as a plain message string.
impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

pub trait ProjectSource {
    /// Routes in a stable, deterministic order.
    fn list_routes(&self) -> Vec<RouteSummary>;
    fn calculate_route(&self, route_id: &str) -> Result<CalculationResultDto, AppError>;
}

/// One synthetic route with the rules and catalog it is calculated with.
pub struct SyntheticRoute {
    pub label: &'static str,
    pub route: Route,
    pub rules: Vec<RoutingRule>,
    pub catalog: StockCatalog,
}

/// In-memory project built from SYNTHETIC inputs only (the same inputs that
/// generate `apps/desktop-ui/fixtures/`). It is a stand-in until the SQLite
/// project store exists; none of it is real client data.
pub struct SyntheticProject {
    routes: Vec<SyntheticRoute>,
}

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

fn standard_catalog() -> StockCatalog {
    StockCatalog {
        revision: "CAT-2026-01".into(),
        lengths: [10, 15, 20, 25, 30, 50]
            .iter()
            .map(|m| Length::from_um(m * M))
            .collect(),
    }
}

impl SyntheticProject {
    pub fn new() -> Self {
        let r1 = SyntheticRoute {
            label: "SYNTHETIC: resolved route",
            route: Route {
                id: "R-001".into(),
                segments: vec![measured("S1", 12_400_000), measured("S2", 6_000_000)],
            },
            rules: vec![
                rule(
                    "V1",
                    "Vertical rise",
                    RuleKind::VerticalTransition,
                    6 * M,
                    true,
                ),
                rule("SL1", "Slack", RuleKind::Slack, 1_500_000, true),
            ],
            catalog: standard_catalog(),
        };
        let r2 = SyntheticRoute {
            label: "SYNTHETIC: unmeasured segment",
            route: Route {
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
            },
            rules: vec![
                rule(
                    "V1",
                    "Vertical rise",
                    RuleKind::VerticalTransition,
                    6 * M,
                    true,
                ),
                rule("AL1", "Pending allowance", RuleKind::Allowance, M, false),
            ],
            catalog: standard_catalog(),
        };
        let r3 = SyntheticRoute {
            label: "SYNTHETIC: invalid stock catalog",
            route: Route {
                id: "R-003".into(),
                segments: vec![measured("S1", 12_400_000), measured("S2", 6_000_000)],
            },
            rules: Vec::new(),
            catalog: StockCatalog {
                revision: "CAT-BAD".into(),
                lengths: vec![Length::from_um(0), Length::from_um(30 * M)],
            },
        };
        SyntheticProject {
            routes: vec![r1, r2, r3],
        }
    }

    /// The synthetic inputs, in stable order (used by the project-store tests).
    pub fn routes(&self) -> &[SyntheticRoute] {
        &self.routes
    }
}

impl Default for SyntheticProject {
    fn default() -> Self {
        Self::new()
    }
}

impl ProjectSource for SyntheticProject {
    fn list_routes(&self) -> Vec<RouteSummary> {
        self.routes
            .iter()
            .map(|r| RouteSummary {
                route_id: r.route.id.clone(),
                label: r.label.to_string(),
                synthetic: true,
            })
            .collect()
    }

    fn calculate_route(&self, route_id: &str) -> Result<CalculationResultDto, AppError> {
        let r = self
            .routes
            .iter()
            .find(|r| r.route.id == route_id)
            .ok_or_else(|| AppError::UnknownRoute(route_id.to_string()))?;
        let result = calculate(&CalculationInput {
            route: &r.route,
            rules: &r.rules,
            catalog: Some(&r.catalog),
            policy: SelectionPolicy::SmallestAtLeastRequired,
        });
        Ok(CalculationResultDto::from(&result))
    }
}
