//! Serde mirror of `cablepath_domain::CalculationResult`, matching the
//! TypeScript shapes in `docs/ui/ui-contract.md` exactly. Serde lives here so
//! the domain crate stays dependency-free. Lengths are integer micrometres
//! (`*_um`); unresolved values are `null`. `resolved` comes from the core's
//! `is_resolved()`, never from the UI.

use cablepath_domain as d;
use serde::{Deserialize, Deserializer, Serialize};

/// `Option<i64>` whose key must be present: `null` is an explicit unresolved
/// value, while a missing key is a deserialize error (never silently `None`).
fn required_option<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SeverityDto {
    Info,
    Warning,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuleKindDto {
    VerticalTransition,
    Slack,
    ServiceLoop,
    Allowance,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ContributionSourceDto {
    Segment {
        segment_id: String,
        source: String,
    },
    Rule {
        rule_id: String,
        kind: RuleKindDto,
        revision: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContributionDto {
    pub label: String,
    pub source: ContributionSourceDto,
    pub length_um: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnresolvedSegmentDto {
    pub segment_id: String,
    pub source: String,
    pub reason: String,
}

/// Every route of the active project with its result, in the same order.
/// Returned by the project commands so the UI never mixes two projects.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectSnapshotDto {
    pub routes: Vec<RouteSummary>,
    pub results: Vec<CalculationResultDto>,
    /// Project totals computed by the core (`cablepath_domain::summarize`).
    /// Required key; the UI never adds lengths itself.
    pub summary: TakeoffSummaryDto,
}

/// Mirror of `cablepath_domain::StockLine`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StockLineDto {
    pub catalog_revision: String,
    pub length_um: i64,
    pub count: u32,
}

/// Mirror of `cablepath_domain::RouteMargin`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteMarginDto {
    pub route_id: String,
    pub margin_um: i64,
}

/// Mirror of `cablepath_domain::TakeoffSummary`. Only resolved routes
/// contribute numbers; `total_required_resolved_um` is `null` when the sum
/// would exceed 2^53 um (refused, never rounded).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TakeoffSummaryDto {
    pub route_count: u32,
    pub resolved_count: u32,
    pub unresolved_route_ids: Vec<String>,
    #[serde(deserialize_with = "required_option")]
    pub total_required_resolved_um: Option<i64>,
    pub stock: Vec<StockLineDto>,
    pub margins: Vec<RouteMarginDto>,
}

impl From<&d::TakeoffSummary> for TakeoffSummaryDto {
    fn from(s: &d::TakeoffSummary) -> Self {
        TakeoffSummaryDto {
            route_count: s.route_count,
            resolved_count: s.resolved_count,
            unresolved_route_ids: s.unresolved_route_ids.clone(),
            total_required_resolved_um: s.total_required_resolved.map(d::Length::um),
            stock: s
                .stock
                .iter()
                .map(|l| StockLineDto {
                    catalog_revision: l.catalog_revision.clone(),
                    length_um: l.length.um(),
                    count: l.count,
                })
                .collect(),
            margins: s
                .margins
                .iter()
                .map(|m| RouteMarginDto {
                    route_id: m.route_id.clone(),
                    margin_um: m.margin.um(),
                })
                .collect(),
        }
    }
}

/// One selectable route as returned by `list_routes`.
/// A registered original (M1.3). Paths are display text; the UI never
/// opens them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceFileDto {
    pub id: String,
    pub sha256: String,
    pub original_name: String,
    pub original_path: String,
    /// `"copy"` or `"link"`.
    pub policy: String,
    /// Relative to the project folder, with `/`; `null` for a link.
    #[serde(deserialize_with = "required_option")]
    pub stored_path: Option<String>,
    pub media_type: String,
    pub size_bytes: u64,
    pub registered_at: String,
    /// False when this content was already registered.
    pub newly_registered: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteSummary {
    pub route_id: String,
    pub label: String,
    /// True while the source is the built-in sample project. Required key:
    /// a missing `synthetic` is a deserialize error, never read as false.
    pub synthetic: bool,
    /// TAG of the first and last point of the route, when known.
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub to: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FindingDto {
    pub severity: SeverityDto,
    pub code: String,
    pub subject: String,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum StockSelectionDto {
    Selected {
        length_um: i64,
        catalog_revision: String,
    },
    Unresolved,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalculationResultDto {
    pub engine_version: String,
    pub route_id: String,
    pub contributions: Vec<ContributionDto>,
    pub unresolved_segments: Vec<UnresolvedSegmentDto>,
    #[serde(deserialize_with = "required_option")]
    pub measured_path_um: Option<i64>,
    #[serde(deserialize_with = "required_option")]
    pub required_length_um: Option<i64>,
    pub stock: StockSelectionDto,
    pub findings: Vec<FindingDto>,
    pub resolved: bool,
}

impl From<d::Severity> for SeverityDto {
    fn from(s: d::Severity) -> Self {
        match s {
            d::Severity::Info => SeverityDto::Info,
            d::Severity::Warning => SeverityDto::Warning,
            d::Severity::Error => SeverityDto::Error,
        }
    }
}

impl From<d::RuleKind> for RuleKindDto {
    fn from(k: d::RuleKind) -> Self {
        match k {
            d::RuleKind::VerticalTransition => RuleKindDto::VerticalTransition,
            d::RuleKind::Slack => RuleKindDto::Slack,
            d::RuleKind::ServiceLoop => RuleKindDto::ServiceLoop,
            d::RuleKind::Allowance => RuleKindDto::Allowance,
        }
    }
}

impl From<&d::ContributionSource> for ContributionSourceDto {
    fn from(s: &d::ContributionSource) -> Self {
        match s {
            d::ContributionSource::Segment { segment_id, source } => {
                ContributionSourceDto::Segment {
                    segment_id: segment_id.clone(),
                    source: source.0.clone(),
                }
            }
            d::ContributionSource::Rule {
                rule_id,
                kind,
                revision,
            } => ContributionSourceDto::Rule {
                rule_id: rule_id.clone(),
                kind: (*kind).into(),
                revision: *revision,
            },
        }
    }
}

impl From<&d::Contribution> for ContributionDto {
    fn from(c: &d::Contribution) -> Self {
        ContributionDto {
            label: c.label.clone(),
            source: (&c.source).into(),
            length_um: c.length.um(),
        }
    }
}

impl From<&d::Finding> for FindingDto {
    fn from(f: &d::Finding) -> Self {
        FindingDto {
            severity: f.severity.into(),
            code: f.code.to_string(),
            subject: f.subject.clone(),
            message: f.message.clone(),
        }
    }
}

impl From<&d::StockSelection> for StockSelectionDto {
    fn from(s: &d::StockSelection) -> Self {
        match s {
            d::StockSelection::Selected {
                length,
                catalog_revision,
            } => StockSelectionDto::Selected {
                length_um: length.um(),
                catalog_revision: catalog_revision.clone(),
            },
            d::StockSelection::Unresolved => StockSelectionDto::Unresolved,
        }
    }
}

impl From<&d::CalculationResult> for CalculationResultDto {
    fn from(r: &d::CalculationResult) -> Self {
        CalculationResultDto {
            engine_version: r.engine_version.to_string(),
            route_id: r.route_id.clone(),
            contributions: r.contributions.iter().map(Into::into).collect(),
            unresolved_segments: r
                .unresolved_segments
                .iter()
                .map(|u| UnresolvedSegmentDto {
                    segment_id: u.segment_id.clone(),
                    source: u.source.0.clone(),
                    reason: u.reason.clone(),
                })
                .collect(),
            measured_path_um: r.measured_path.map(d::Length::um),
            required_length_um: r.required_length.map(d::Length::um),
            stock: (&r.stock).into(),
            findings: r.findings.iter().map(Into::into).collect(),
            resolved: r.is_resolved(),
        }
    }
}

// --- CAD plan (display only) ---

/// A drawing for the plan view. Coordinates are drawing units for display
/// only; the UI never measures with them. Lengths come from the core.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlanDto {
    pub file_name: String,
    pub dxf_version: String,
    /// e.g. "mm (INSUNITS 4)" or "inconnues".
    pub units_label: String,
    pub units_known: bool,
    /// Exact micrometres per drawing unit, when known (scale bar only).
    #[serde(default)]
    pub um_per_unit: Option<i64>,
    pub layers: Vec<String>,
    pub paths: Vec<PlanPathDto>,
    pub equipment: Vec<PlanBlockDto>,
    pub texts: Vec<PlanTextDto>,
    pub snaps: Vec<SnapDto>,
    /// [min_x, min_y, max_x, max_y]
    pub extents: [f64; 4],
    pub unsupported_count: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlanPathDto {
    pub handle: String,
    pub layer: String,
    pub points: Vec<[f64; 2]>,
    pub closed: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlanBlockDto {
    pub snap_id: String,
    pub block: String,
    pub tag: Option<String>,
    pub at: [f64; 2],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlanTextDto {
    pub text: String,
    pub at: [f64; 2],
    pub height: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SnapDto {
    pub id: String,
    pub at: [f64; 2],
    pub layer: String,
    pub tag: Option<String>,
}

/// A traced route drawn on the plan: its id and the polyline to draw.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TracedPathDto {
    pub route_id: String,
    pub points: Vec<[f64; 2]>,
}

/// An open drawing with the routes traced on it, as the desktop backend
/// returns it after each plan command. The snapshot holds the traced routes'
/// core results and totals; the UI draws and lists, it never measures.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlanStateDto {
    pub plan: PlanDto,
    /// True for the drawing built into the app (SYNTHETIC banner).
    pub synthetic: bool,
    /// Layers followed as cable trays.
    pub route_layers: Vec<String>,
    pub traced: Vec<TracedPathDto>,
    pub snapshot: ProjectSnapshotDto,
}

#[cfg(test)]
mod end_tag_tests {
    use super::*;

    #[test]
    fn route_summary_end_tags_are_optional_on_the_wire() {
        // Old payloads (no from/to) still parse; `synthetic` stays required.
        let old: RouteSummary =
            serde_json::from_str(r#"{"route_id":"R","label":"L","synthetic":true}"#).unwrap();
        assert_eq!((old.from, old.to), (None, None));
        let new: RouteSummary = serde_json::from_str(
            r#"{"route_id":"R","label":"L","synthetic":false,"from":"A","to":"B"}"#,
        )
        .unwrap();
        assert_eq!(
            (new.from.as_deref(), new.to.as_deref()),
            (Some("A"), Some("B"))
        );
        assert!(serde_json::from_str::<RouteSummary>(r#"{"route_id":"R","label":"L"}"#).is_err());
    }
}
