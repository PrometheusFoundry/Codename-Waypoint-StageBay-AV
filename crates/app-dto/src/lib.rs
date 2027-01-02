//! Serde mirror of `cablepath_domain::CalculationResult`, matching the
//! TypeScript shapes in `docs/ui/ui-contract.md` exactly. Serde lives here so
//! the domain crate stays dependency-free. Lengths are integer micrometres
//! (`*_um`); unresolved values are `null`. `resolved` comes from the core's
//! `is_resolved()`, never from the UI.

pub mod checks;
pub mod equipment;
pub mod i18n_core_errors;
pub mod i18n_msg;
pub mod intake;
pub mod mvr;
pub mod needs;
pub mod picks;
pub mod plot;
pub mod showfile;
pub mod stock;
pub mod units;

pub mod showcontrol;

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
    /// Cable family chosen for the route (from the applied stock inventory);
    /// `None` means the built-in default catalog.
    #[serde(default)]
    pub cable_type: Option<String>,
    /// Connector of that family, when the inventory is applied.
    #[serde(default)]
    pub connector: Option<String>,
    /// Operator's note on the cable line (empty when none).
    #[serde(default)]
    pub notes: String,
    /// False for a pull sheet line not traced yet, or a saved route that
    /// could not be traced again (its result is unresolved, never filled).
    #[serde(default = "yes")]
    pub traced: bool,
    /// The pull sheet's own length cell, verbatim (evidence only; never used
    /// in a calculation).
    #[serde(default)]
    pub sheet_length: Option<String>,
    /// The drawing the route is traced on, set only when the project has
    /// several (ADR-0011).
    #[serde(default)]
    pub drawing: Option<RouteDrawingDto>,
    /// The department whose cable path this is (`electrical`, `audio`,
    /// `video`, `lighting` or one the project added); `None` = unassigned.
    #[serde(default)]
    pub department: Option<String>,
    /// How the cable travels: `tray`, `conduit`, `rack_to_rack`,
    /// `room_to_room` or `other:<text>`; `None` = not set (ADR-0022).
    #[serde(default)]
    pub route_type: Option<String>,
    /// The section of its department this cable path belongs to (for example
    /// "Main stage" under Sound); `None` = no section.
    #[serde(default)]
    pub section: Option<String>,
}

/// A section of a cable path department: a name the operator made so that
/// paths can be made per part of the venue or show.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CableSectionDto {
    /// `cable_departments.key`.
    pub department: String,
    pub name: String,
}

/// The drawing of a cable, to show beside it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteDrawingDto {
    pub source_id: String,
    pub name: String,
    /// It is the drawing open on the plan.
    pub open: bool,
}

fn yes() -> bool {
    true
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
    /// Several cables joined end to end, longest first (ADR-0003).
    Joined {
        lengths_um: Vec<i64>,
        catalog_revision: String,
    },
    Unresolved,
}

impl StockSelectionDto {
    /// Every selected piece in micrometres (empty when unresolved).
    pub fn pieces_um(&self) -> Vec<i64> {
        match self {
            StockSelectionDto::Selected { length_um, .. } => vec![*length_um],
            StockSelectionDto::Joined { lengths_um, .. } => lengths_um.clone(),
            StockSelectionDto::Unresolved => Vec::new(),
        }
    }

    /// Sum of the pieces; `None` when unresolved or on overflow.
    pub fn total_um(&self) -> Option<i64> {
        let pieces = self.pieces_um();
        if pieces.is_empty() {
            return None;
        }
        pieces.iter().try_fold(0i64, |a, p| a.checked_add(*p))
    }

    pub fn catalog_revision(&self) -> Option<&str> {
        match self {
            StockSelectionDto::Selected {
                catalog_revision, ..
            }
            | StockSelectionDto::Joined {
                catalog_revision, ..
            } => Some(catalog_revision),
            StockSelectionDto::Unresolved => None,
        }
    }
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
            d::StockSelection::Joined {
                lengths,
                catalog_revision,
            } => StockSelectionDto::Joined {
                lengths_um: lengths.iter().map(|l| l.um()).collect(),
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
    /// Exact micrometres per drawing unit declared by the file header.
    #[serde(default)]
    pub um_per_unit: Option<i64>,
    /// Micrometres per drawing unit of the scale in use (header, confirmed
    /// unit or calibration), for the scale bar only. `None` = uncalibrated.
    #[serde(default)]
    pub scale_um_per_unit: Option<f64>,
    /// `unknown`, `file_header`, `user_confirmed` or `calibrated`.
    #[serde(default)]
    pub scale_kind: String,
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

/// A traced route drawn on the plan: its id, the polyline to draw, and the
/// picks (snap ids or free points) it was traced through, so the operator
/// can edit them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TracedPathDto {
    pub route_id: String,
    pub points: Vec<[f64; 2]>,
    #[serde(default)]
    pub picks: Vec<String>,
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
    /// Shared runs of the project (saved once, used by several cables).
    #[serde(default)]
    pub shared_runs: Vec<SharedRunDto>,
}

/// A shared run: a stretch of route saved once (for example FOH to the
/// stage box) that cables use through a `s:<run id>` pick. Each cable is
/// measured over the whole run; the run's own length is shown once.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SharedRunDto {
    pub run_id: String,
    pub name: String,
    pub picks: Vec<String>,
    /// Polyline to draw (empty when it does not trace on this drawing).
    pub points: Vec<[f64; 2]>,
    /// Physical length of the run; `None` while any leg is unresolved.
    pub measured_um: Option<i64>,
    /// Cables (route ids) that use the run.
    pub used_by: Vec<String>,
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
        assert_eq!((old.cable_type, old.connector), (None, None));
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

// --- Stock inventory (staged import, reviewed through a diff) ---

use cablepath_inventory as inv;

/// How a family differs from the applied inventory.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FamilyChangeDto {
    New,
    Changed,
    Unchanged,
}

/// One stock length of a family in the review. `owned` is the display sum
/// over `product_ids`; it never feeds a calculation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InventoryLengthDto {
    pub length_um: i64,
    pub owned: i64,
    pub product_ids: Vec<String>,
    /// Added by this import (only on a `Changed` family).
    pub added: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InventoryFamilyDto {
    pub name: String,
    pub connector: String,
    pub change: FamilyChangeDto,
    /// Display sum of `owned` over the lengths.
    pub owned_total: i64,
    pub lengths: Vec<InventoryLengthDto>,
    /// Lengths of the applied inventory that this import drops.
    pub removed_lengths_um: Vec<i64>,
}

/// A family of the applied inventory that the new file no longer has.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemovedFamilyDto {
    pub name: String,
    pub connector: String,
    pub lengths_um: Vec<i64>,
}

/// A product that matched a family but has no length.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoLengthDto {
    pub product_id: String,
    pub name: String,
    pub family: String,
}

/// What `preview_inventory` returns. Nothing is applied yet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InventoryPreviewDto {
    pub revision: String,
    pub rules_version: String,
    pub product_count: u32,
    pub families: Vec<InventoryFamilyDto>,
    pub removed_families: Vec<RemovedFamilyDto>,
    pub no_length: Vec<NoLengthDto>,
    pub ignored_count: u32,
    /// True when applying changes no family and no length (for example the
    /// same file again).
    pub unchanged: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InventoryFamilyInfoDto {
    pub name: String,
    pub connector: String,
}

/// The applied inventory (held in memory only).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InventoryStatusDto {
    pub revision: String,
    pub rules_version: String,
    pub family_count: u32,
    pub families: Vec<InventoryFamilyInfoDto>,
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

impl InventoryStatusDto {
    pub fn from_inventory(i: &inv::Inventory) -> Self {
        InventoryStatusDto {
            revision: i.revision.clone(),
            rules_version: i.rules_version.to_string(),
            family_count: count(i.families.len()),
            families: i
                .families
                .iter()
                .map(|f| InventoryFamilyInfoDto {
                    name: f.name.to_string(),
                    connector: f.connector.to_string(),
                })
                .collect(),
        }
    }
}

impl InventoryPreviewDto {
    /// The review of `new` against the `applied` inventory (if any).
    pub fn build(applied: Option<&inv::Inventory>, new: &inv::Inventory) -> Self {
        let diff = inv::diff(applied, new);
        let find = |name: &str| diff.iter().find(|d| d.name == name);
        let families = new
            .families
            .iter()
            .map(|f| {
                let d = find(f.name);
                let change = match d.map(|d| d.change) {
                    Some(inv::Change::New) => FamilyChangeDto::New,
                    Some(inv::Change::Changed) => FamilyChangeDto::Changed,
                    _ => FamilyChangeDto::Unchanged,
                };
                InventoryFamilyDto {
                    name: f.name.to_string(),
                    connector: f.connector.to_string(),
                    change,
                    owned_total: f.owned_total(),
                    lengths: f
                        .lengths
                        .iter()
                        .map(|l| InventoryLengthDto {
                            length_um: l.length_um,
                            owned: l.owned,
                            product_ids: l.products.iter().map(|p| p.product_id.clone()).collect(),
                            added: change == FamilyChangeDto::Changed
                                && d.is_some_and(|d| d.added.contains(&l.length_um)),
                        })
                        .collect(),
                    removed_lengths_um: d
                        .filter(|_| change == FamilyChangeDto::Changed)
                        .map(|d| d.removed.clone())
                        .unwrap_or_default(),
                }
            })
            .collect();
        let removed_families = diff
            .iter()
            .filter(|d| d.change == inv::Change::Removed)
            .map(|d| RemovedFamilyDto {
                name: d.name.to_string(),
                connector: applied
                    .and_then(|a| a.family(d.name))
                    .map(|f| f.connector.to_string())
                    .unwrap_or_default(),
                lengths_um: d.removed.clone(),
            })
            .collect();
        InventoryPreviewDto {
            revision: new.revision.clone(),
            rules_version: new.rules_version.to_string(),
            product_count: count(new.product_count),
            families,
            removed_families,
            no_length: new
                .no_length
                .iter()
                .map(|n| NoLengthDto {
                    product_id: n.product_id.clone(),
                    name: n.name.clone(),
                    family: n.family.to_string(),
                })
                .collect(),
            ignored_count: count(new.ignored),
            unchanged: applied.is_some() && inv::is_empty_diff(&diff),
        }
    }
}

// --- Slack policies (ADR-0003) ---

/// One slack policy as the UI shows and edits it. `family: None` is the
/// default policy used by routes without a cable type (or whose type has no
/// policy of its own). Unapproved (no approver or date) policies are shown
/// but excluded from calculations with a `RULE_NOT_APPROVED` warning.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlackPolicyDto {
    pub family: Option<String>,
    pub id: String,
    /// Basis points of the measured path: 1 000 = 10 %.
    pub percent_bp: u32,
    pub min_um: i64,
    pub max_um: i64,
    pub approved_by: Option<String>,
    pub approved_date: Option<String>,
    pub revision: u32,
}

/// What the operator sends to set a policy; the id and revision are
/// assigned by the app.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlackPolicyInputDto {
    pub family: Option<String>,
    pub percent_bp: u32,
    pub min_um: i64,
    pub max_um: i64,
    pub approved_by: Option<String>,
    pub approved_date: Option<String>,
}

/// The project's ceiling height: every cable adds it twice as its own
/// vertical rise line once it is approved (ADR-0017).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CeilingDto {
    pub height_um: i64,
    pub approved_by: Option<String>,
    pub approved_date: Option<String>,
    pub revision: u32,
}

// --- Project workspace (drawing + routes + inventory + rules, saved) ---

/// A saved route that could not be traced again on the current drawing.
/// It is kept in the project (never dropped) until the operator removes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnrestoredRouteDto {
    pub route_id: String,
    pub picks: Vec<String>,
    pub cable_type: Option<String>,
    pub reason: String,
    /// Drawing the route was traced on (ADR-0011), when known.
    #[serde(default)]
    pub drawing_source_id: Option<String>,
    /// Its drawing is closed and was not read yet (a large file): nothing
    /// failed, the cable is measured by `ws_measure_drawings` or by opening
    /// the drawing.
    #[serde(default)]
    pub unmeasured: bool,
}

/// A cable path department (ADR-0012): its colour on the plan and whether
/// its cable paths are shown. Display only; lengths never depend on it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CableDepartmentDto {
    pub key: String,
    pub name_fr: String,
    pub name_en: String,
    /// `#rrggbb`.
    pub color: String,
    pub visible: bool,
}

/// One drawing of the project, in tab order (ADR-0011).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawingDto {
    pub source_id: String,
    pub name: String,
    /// The drawing that is open on the plan.
    pub active: bool,
    /// Traced routes owned by this drawing (counts only, no lengths).
    pub route_count: u32,
    /// Shared runs owned by this drawing.
    pub run_count: u32,
}

/// Everything the project screen shows. Each mutating command returns it,
/// after the change was saved.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorkspaceStateDto {
    pub project_name: String,
    pub project_path: String,
    /// The unnamed project used while no project is open.
    #[serde(default)]
    pub scratch: bool,
    /// Registered drawing (source id and file name), when one is imported.
    pub drawing_source_id: Option<String>,
    pub drawing_name: Option<String>,
    /// The project's drawings in tab order (ADR-0011).
    #[serde(default)]
    pub drawings: Vec<DrawingDto>,
    pub plan: Option<PlanStateDto>,
    /// The project's cable path departments, in list order (ADR-0012).
    #[serde(default)]
    pub departments: Vec<CableDepartmentDto>,
    /// The sections of those departments (migration 54).
    #[serde(default)]
    pub sections: Vec<CableSectionDto>,
    pub inventory: Option<InventoryStatusDto>,
    pub inventory_source_id: Option<String>,
    pub slack: Vec<SlackPolicyDto>,
    /// The ceiling height rule (ADR-0017); `None` until one is set.
    #[serde(default)]
    pub ceiling: Option<CeilingDto>,
    /// Registered pull sheet, and how many of its lines are not traced yet.
    pub pullsheet_source_id: Option<String>,
    pub planned_count: u32,
    pub untraced_count: u32,
    /// The whole cable list (traced, untraced sheet lines, unrestored
    /// routes) with results and totals. Same data the exports use.
    pub cable_list: ProjectSnapshotDto,
    pub unrestored: Vec<UnrestoredRouteDto>,
    /// Warnings found while opening (changed or missing originals...).
    pub notices: Vec<String>,
    /// The project's measurement settings (ADR-0004).
    #[serde(default)]
    pub measurement: MeasurementSettingsDto,
    /// The project's cable library (spec §8).
    #[serde(default)]
    pub library: Vec<CableTypeDto>,
    /// The applied pull sheet's lines with their original values.
    #[serde(default)]
    pub sheet_lines: Vec<SheetLineDto>,
    /// Pull sheet against routes (spec §9); read-only findings.
    #[serde(default)]
    pub reconciliation: Vec<ReconFindingDto>,
    /// Sheet line ↔ route links (spec §9), in the order they were made.
    #[serde(default)]
    pub sheet_links: Vec<SheetLinkDto>,
    /// The cable list grouped by type, De, À and status (spec §10), each
    /// group with totals computed by the core for its cables only.
    #[serde(default)]
    pub takeoff_groups: Vec<TakeoffGroupDto>,
    /// Project validation (spec §12), computed from this state.
    #[serde(default)]
    pub validation: Vec<ValidationIssueDto>,
    /// The cables to pull from the applied inventory, per product, with
    /// the shortfall against `Owned` (computed by the core).
    #[serde(default)]
    pub pull_list: PullListDto,
    /// Every warning acceptance and withdrawal, oldest first (append-only).
    #[serde(default)]
    pub validation_history: Vec<ValidationHistoryDto>,
    /// Devices, links and length limits of the signal flow.
    #[serde(default)]
    pub signal_flow: SignalFlowDto,
    /// Run of show: cues in order with estimated lengths.
    #[serde(default)]
    pub show: ShowDto,
    /// Show control: cues and lighting patch (ADR-0009).
    #[serde(default)]
    pub cue_list: CueListDto,
    /// Problems found in the cue list and patch (French, shown as is).
    #[serde(default)]
    pub cue_problems: Vec<CueProblemDto>,
    /// The LED wall project as one JSON document (the planner's own format); `None` = none yet.
    #[serde(default)]
    pub led_project: Option<String>,
    /// Equipment, modules and patches as one JSON document (`cablepath-gear`); `None` = none yet.
    #[serde(default)]
    pub gear: Option<String>,
    /// Projector, camera and hoist-load setups as one JSON document (`cablepath-rigging`); `None` = none yet.
    #[serde(default)]
    pub rigging: Option<String>,
    /// Audio strips (names, levels, processing that differ from a fresh console) as one JSON
    /// document (`cablepath_audio::scene::Scene`); `None` = none yet.
    #[serde(default)]
    pub audio_strips: Option<String>,
    /// Saved network routes as JSON (`cablepath_signalnet::RouteBook`); `None` = none yet.
    #[serde(default)]
    pub net_routes: Option<String>,
    /// Rack planner as one JSON document (`cablepath-rack`); `None` = none yet.
    #[serde(default)]
    pub racks: Option<String>,
    /// IP plan as one JSON document (`cablepath-ipplan`); `None` = none yet.
    #[serde(default)]
    pub ip_plan: Option<String>,
    /// Gear list (cases, bundles, spares) as one JSON document (`cablepath-gearlist`); `None` = none yet.
    #[serde(default)]
    pub gear_list: Option<String>,
    /// What the last `.ledwall` import left out or could not map (this session only).
    #[serde(default)]
    pub led_import_notes: Vec<String>,
}

/// One show control cue. `kind` is `memo`, `wait`, `light`, `osc`, `server`,
/// `goto` or `countdown`; `cont` is `none`, `continue`, `follow` or `link`;
/// `protocol` is `sacn`, `artnet` or empty. `payload` is JSON for the last
/// three kinds (see `showcontrol::server_payload` and friends).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CueDto {
    pub id: i64,
    pub number: String,
    pub name: String,
    pub kind: String,
    pub duration_ms: i64,
    pub pre_wait_ms: i64,
    pub post_wait_ms: i64,
    pub cont: String,
    pub armed: bool,
    pub protocol: String,
    pub universe: i64,
    pub host: String,
    pub channels: String,
    pub fade_ms: i64,
    pub osc_address: String,
    pub osc_args: Vec<String>,
    #[serde(default)]
    pub payload: String,
    /// Free text for the operator.
    #[serde(default)]
    pub notes: String,
    /// `red`, `orange`, `yellow`, `green`, `blue`, `purple` or empty.
    #[serde(default)]
    pub color: String,
    /// JSON list of triggers (`showctl::trigger`); empty for none.
    #[serde(default)]
    pub triggers: String,
}

/// A media server of the show (ADR-0014). Whether it is switched on is screen
/// state and is never stored: every start is OFF.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerDto {
    pub id: String,
    /// `smode`, `smode_osc`, `resolume`, `artnet`, `osc` or `simulation`.
    pub kind: String,
    pub name: String,
    pub host: String,
    /// HTTP port, or the OSC port for OSC servers; 0 = the usual one.
    pub port: i64,
    /// Resolume's OSC backup port; 0 = none.
    pub osc_port: i64,
    /// Art-Net universe.
    pub universe: i64,
    /// JSON list of elements typed in by hand.
    pub elements: String,
}

/// What a server answered when asked whether it is there.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerStatusDto {
    pub id: String,
    /// `Some(true)` green, `Some(false)` red, `None` when the server cannot be
    /// asked (Art-Net, OSC) or is switched off.
    pub online: Option<bool>,
    pub message: String,
}

/// One element of a server for the browser, with the length when it is known.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BrowseElementDto {
    pub element: cablepath_showctl::servers::ElementRef,
    pub duration_s: Option<f64>,
}

/// What came of one action of a server cue.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ItemOutcomeDto {
    /// Position in the cue's list of actions.
    pub index: usize,
    /// `sent`, `simulated`, `off` (server switched off), `not_found` or `error`.
    pub status: String,
    pub message: String,
    /// The element under its new name or place, when the cue should follow it.
    pub followed: Option<cablepath_showctl::servers::ElementRef>,
    /// Art-Net channel orders for the screen to send through the one lighting
    /// sender (channel 1 to 512, level 0 to 255).
    pub dmx: Vec<DmxOrderDto>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DmxOrderDto {
    pub server: String,
    pub channel: u16,
    pub value: u8,
}

/// A named lighting fixture of the patch.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FixtureDto {
    pub id: String,
    pub name: String,
    pub protocol: String,
    pub universe: i64,
    pub host: String,
    pub address: i64,
    pub attrs: Vec<String>,
    /// Free group name; empty = none.
    #[serde(default)]
    pub group: String,
    /// Place on the lighting plot, whole millimetres. Both or neither.
    #[serde(default)]
    pub plot_x_mm: Option<i64>,
    #[serde(default)]
    pub plot_y_mm: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CueListDto {
    pub cues: Vec<CueDto>,
    pub fixtures: Vec<FixtureDto>,
    #[serde(default)]
    pub servers: Vec<ServerDto>,
    /// Planned start of the show, ms since midnight; `None` = not set.
    #[serde(default)]
    pub start_ms: Option<i64>,
}

/// One DMX frame to put on the wire: where, and the slot values.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameDto {
    pub protocol: String,
    pub universe: i64,
    pub host: String,
    pub data: Vec<u8>,
}

/// A problem with a cue or a fixture. `level` is `bad` (the cue is refused or
/// would send to the wrong place) or `warn`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CueProblemDto {
    pub cue_id: Option<i64>,
    pub fixture_id: Option<String>,
    pub level: String,
    pub text: String,
}

/// One cue of the run of show. `duration_ms` is an estimate, in ms.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShowCueDto {
    pub name: String,
    pub duration_ms: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShowDto {
    pub cues: Vec<ShowCueDto>,
}

/// A device of the signal flow.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignalDeviceDto {
    pub id: String,
    pub name: String,
}

/// One cable run between two devices. `cable_id` is the route id of the cable.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignalLinkDto {
    pub cable_id: String,
    pub from: String,
    pub to: String,
    pub signal: String,
}

/// Maximum cable length for a signal type, in µm. Entered by the user.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignalLimitDto {
    pub signal: String,
    pub max_um: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignalFlowDto {
    pub devices: Vec<SignalDeviceDto>,
    pub links: Vec<SignalLinkDto>,
    pub limits: Vec<SignalLimitDto>,
}

/// One product of a pull list line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullProductDto {
    pub product_id: String,
    pub name: String,
    pub owned: i64,
}

/// One family and length of the applied inventory that the takeoff uses.
/// `needed`: pieces (each piece of a joined cable counts). `owned`: sum of
/// the export's `Owned` over `products`. `shortfall`: needed minus owned
/// (negative owned counts as 0), never below 0.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullLineDto {
    pub family: String,
    pub connector: String,
    pub length_um: i64,
    pub needed: u32,
    pub owned: i64,
    pub shortfall: i64,
    pub products: Vec<PullProductDto>,
}

/// A stock line of the takeoff that is not from the applied inventory.
/// `reason`: "no_inventory", "library", "other_inventory",
/// "not_in_inventory" or "other_catalog".
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullOutsideDto {
    pub catalog_revision: String,
    pub length_um: i64,
    pub count: u32,
    pub reason: String,
}

/// The pull list ("liste de sortie") of the whole cable list. Only
/// resolved cables count; `unresolved_count` cables are not in it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullListDto {
    pub rules_version: String,
    pub inventory_revision: Option<String>,
    pub lines: Vec<PullLineDto>,
    pub outside: Vec<PullOutsideDto>,
    pub short_count: u32,
    pub unresolved_count: u32,
}

impl PullListDto {
    pub fn build(p: &inv::PullList, unresolved_count: u32) -> Self {
        PullListDto {
            rules_version: inv::PULL_RULES_VERSION.to_string(),
            inventory_revision: p.inventory_revision.clone(),
            lines: p
                .lines
                .iter()
                .map(|l| PullLineDto {
                    family: l.family.to_string(),
                    connector: l.connector.to_string(),
                    length_um: l.length_um,
                    needed: l.needed,
                    owned: l.owned,
                    shortfall: l.shortfall,
                    products: l
                        .products
                        .iter()
                        .map(|p| PullProductDto {
                            product_id: p.product_id.clone(),
                            name: p.name.clone(),
                            owned: p.owned,
                        })
                        .collect(),
                })
                .collect(),
            outside: p
                .outside
                .iter()
                .map(|o| PullOutsideDto {
                    catalog_revision: o.catalog_revision.clone(),
                    length_um: o.length_um,
                    count: o.count,
                    reason: o.reason.code().to_string(),
                })
                .collect(),
            short_count: count(p.short_count()),
            unresolved_count,
        }
    }
}

/// One validation issue (spec §12). `object_kind`: "drawing", "route",
/// "sheet_line", "rule" or "project"; `object_id` the route id, sheet cable
/// id, rule id or drawing file. `action`: suggested correction. `fix`: what
/// the panel's button does ("open_drawing", "open_route", "trace_line",
/// "open_takeoff", "open_settings" or "none"). `id` is stable for one code
/// and object.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationIssueDto {
    pub id: String,
    pub severity: SeverityDto,
    pub code: String,
    pub object_kind: String,
    pub object_id: Option<String>,
    pub message: String,
    pub action: String,
    pub fix: String,
    /// The reviewer's acceptance of this warning, when there is one and it
    /// was given for this exact message (a changed warning is open again).
    #[serde(default)]
    pub disposition: Option<ValidationDispositionDto>,
}

impl ValidationIssueDto {
    /// True for a warning a reviewer accepted (errors are never accepted).
    pub fn accepted(&self) -> bool {
        self.disposition.is_some()
    }

    /// True when the issue is about this cable (route or sheet line id).
    pub fn concerns(&self, cable_id: &str) -> bool {
        self.object_id.as_deref() == Some(cable_id)
    }
}

/// A reviewer's acceptance of a warning (implementation plan §7): who,
/// why, when (UTC, set when saved).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationDispositionDto {
    pub reviewer: String,
    pub reason: String,
    pub accepted_at: String,
}

/// One entry of the acceptance history. `action`: "accepted" or
/// "withdrawn"; `message`: the warning as it read then.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationHistoryDto {
    pub issue_id: String,
    pub code: String,
    pub message: String,
    pub action: String,
    pub reviewer: String,
    pub reason: String,
    pub recorded_at: String,
}

/// One takeoff group (spec §10). `by`: "type", "from", "to" or "status".
/// `key`: the shared value, `null` for lines without one; for "status":
/// "unresolved", "untraced" or "resolved". `route_ids` in cable list order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TakeoffGroupDto {
    pub by: String,
    pub key: Option<String>,
    pub route_ids: Vec<String>,
    pub summary: TakeoffSummaryDto,
}

/// A pull sheet line linked to a route.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetLinkDto {
    pub cable_id: String,
    pub route_id: String,
}

/// A manual edit of one sheet value. `field`: description, quantity, from,
/// to, cable_type, event, room, system or notes. `original`: the sheet's
/// value when the edit was made (the line's own field is the sheet's
/// value now).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetEditDto {
    pub field: String,
    pub value: String,
    pub original: String,
}

/// A pull sheet line exactly as the sheet wrote it, with the operator's
/// edits beside it (never mixed into the sheet's values).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetLineDto {
    #[serde(default)]
    pub edits: Vec<SheetEditDto>,
    pub cable_id: String,
    pub sheet_row: u32,
    pub description: String,
    pub quantity: String,
    pub from: String,
    pub to: String,
    pub cable_type: String,
    pub length: String,
    pub event: String,
    pub room: String,
    pub system: String,
    pub notes: String,
}

/// One reconciliation finding. `code`: SHEET_ITEM_NO_ROUTE,
/// ROUTE_NO_SHEET_REF, CABLE_TYPE_MISMATCH, QUANTITY_MISMATCH,
/// QUANTITY_UNREADABLE, MISSING_ENDPOINT, DUPLICATE_RECORD,
/// UNRESOLVED_ASSIGNMENT.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReconFindingDto {
    pub code: String,
    /// The sheet item it concerns, if any.
    pub cable_id: Option<String>,
    /// The routes it concerns.
    pub route_ids: Vec<String>,
    pub message: String,
}

/// A cable type of the project library, as the UI shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CableTypeDto {
    pub type_id: String,
    pub name: String,
    pub category: String,
    pub manufacturer: String,
    pub part_number: String,
    pub description: String,
    pub connector: String,
    /// `#rrggbb`.
    pub color: String,
    pub default_quantity: u32,
    pub notes: String,
    /// `"own"` (its own lengths) or `"inventory"` (the inventory family of
    /// the same name).
    pub stock: String,
    /// Standard lengths in use now (own, or from the inventory), µm.
    pub lengths_um: Vec<i64>,
    /// Catalog revision results record (`None`: no lengths available).
    pub catalog_revision: Option<String>,
    pub archived: bool,
    pub revision: u32,
    /// Traced routes using this type.
    pub routes: u32,
}

/// A cable type as typed in the library form. `lengths` is text in any
/// unit, separated by `;` (parsed by the core).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CableTypeInputDto {
    pub name: String,
    pub category: String,
    pub manufacturer: String,
    pub part_number: String,
    pub description: String,
    pub connector: String,
    pub color: String,
    pub default_quantity: u32,
    pub notes: String,
    pub stock: String,
    pub lengths: String,
}

/// One row of a staged library import.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryImportRowDto {
    pub line: u32,
    /// The type it becomes or updates (`CT-nnn`).
    pub type_id: String,
    pub name: String,
    /// `added`, `changed` or `unchanged`.
    pub change: String,
    /// Labels of the fields that change.
    pub fields: Vec<String>,
}

/// A library file read and checked, nothing applied yet. With `errors`
/// the file cannot be applied (all or nothing).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryPreviewDto {
    pub file_name: String,
    pub rows: Vec<LibraryImportRowDto>,
    /// Project types the file does not name: kept as they are.
    pub kept: Vec<String>,
    pub errors: Vec<String>,
}

impl LibraryPreviewDto {
    pub fn can_apply(&self) -> bool {
        self.errors.is_empty() && self.rows.iter().any(|r| r.change != "unchanged")
    }
}

/// A written library file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryExportDto {
    pub path: String,
    pub type_count: u32,
}

/// A project backup file with what a read-only check found (spec §13).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupDto {
    pub file_name: String,
    pub path: String,
    pub bytes: u64,
    pub schema_version: Option<i64>,
    /// Opens read-only, is a CablePath file and passes the integrity check.
    pub ok: bool,
    /// Why it is not ok (French).
    pub problem: Option<String>,
}

/// A project archive (.zip) that was written and read back successfully.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchiveDto {
    pub path: String,
    /// Files inside, the database and manifest included.
    pub files: u32,
    pub bytes: u64,
}

/// A backup restored as a new project folder (never over an existing one).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestoreDto {
    pub path: String,
    /// Stored copies of originals brought over from the source project.
    pub copied_files: u32,
    /// Stored copies that are missing or changed in the restored project.
    pub bad_copies: u32,
}

// --- Measurement settings (ADR-0004) ---

/// A display format, with the measurement service's stable codes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LengthFormatDto {
    /// `mm`, `cm`, `m`, `km`, `ft_in_fraction`, `ft_in_decimal`,
    /// `ft_decimal`, `in_decimal`, `in_fraction`, `yd`.
    pub style: String,
    pub decimals: u8,
    pub fraction_den: u16,
    /// `up`, `nearest`, `down`.
    pub rounding: String,
    /// `primes` (80' 8") or `words` (80 ft 8 in).
    pub notation: String,
}

/// A project's measurement settings. Display and entry only: changing them
/// never changes a stored length.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeasurementSettingsDto {
    /// `metric` or `imperial`.
    pub system: String,
    pub metric: LengthFormatDto,
    pub imperial: LengthFormatDto,
    /// Unit codes: `mm`, `cm`, `dm`, `m`, `km`, `in`, `ft`, `yd`.
    pub input_unit: String,
    pub cable_length_unit: String,
    pub drawing_unit_hint: String,
}

mod measurement_dto {
    use super::*;
    use cablepath_domain::LinearUnit;
    use cablepath_domain::measure::{
        Code, ImperialNotation, LengthFormat, LengthStyle, MeasurementSettings, MeasurementSystem,
        Rounding,
    };

    impl From<&LengthFormat> for LengthFormatDto {
        fn from(f: &LengthFormat) -> Self {
            LengthFormatDto {
                style: f.style.code().into(),
                decimals: f.decimals,
                fraction_den: f.fraction_den,
                rounding: f.rounding.code().into(),
                notation: f.notation.code().into(),
            }
        }
    }

    impl From<&MeasurementSettings> for MeasurementSettingsDto {
        fn from(s: &MeasurementSettings) -> Self {
            MeasurementSettingsDto {
                system: s.system.code().into(),
                metric: (&s.metric).into(),
                imperial: (&s.imperial).into(),
                input_unit: s.input_unit.code().into(),
                cable_length_unit: s.cable_length_unit.code().into(),
                drawing_unit_hint: s.drawing_unit_hint.code().into(),
            }
        }
    }

    impl Default for MeasurementSettingsDto {
        fn default() -> Self {
            (&MeasurementSettings::default()).into()
        }
    }

    fn code<T: Code>(what: &str, c: &str) -> Result<T, String> {
        T::from_code(c).ok_or_else(|| format!("{what} inconnu : « {c} »"))
    }

    impl TryFrom<&LengthFormatDto> for LengthFormat {
        type Error = String;
        fn try_from(d: &LengthFormatDto) -> Result<Self, String> {
            Ok(LengthFormat {
                style: code::<LengthStyle>("format", &d.style)?,
                decimals: d.decimals,
                fraction_den: d.fraction_den,
                rounding: code::<Rounding>("arrondi", &d.rounding)?,
                notation: code::<ImperialNotation>("notation", &d.notation)?,
            })
        }
    }

    impl TryFrom<&MeasurementSettingsDto> for MeasurementSettings {
        type Error = String;
        /// Decodes and validates; any unknown code or bad precision is an
        /// error, never a silent default.
        fn try_from(d: &MeasurementSettingsDto) -> Result<Self, String> {
            let s = MeasurementSettings {
                system: code::<MeasurementSystem>("système", &d.system)?,
                metric: (&d.metric).try_into()?,
                imperial: (&d.imperial).try_into()?,
                input_unit: code::<LinearUnit>("unité", &d.input_unit)?,
                cable_length_unit: code::<LinearUnit>("unité", &d.cable_length_unit)?,
                drawing_unit_hint: code::<LinearUnit>("unité", &d.drawing_unit_hint)?,
            };
            s.validate()?;
            Ok(s)
        }
    }
}

/// Export formats.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormatDto {
    Csv,
    Xlsx,
    Pdf,
    /// Versioned machine-readable takeoff (ADR-0022).
    Json,
}

/// A written export: where it is and how big.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportResultDto {
    pub path: String,
    pub size_bytes: u64,
    pub route_count: u32,
    pub unresolved_count: u32,
}

// --- Pull sheet import (staged: preview, then apply or cancel) ---

/// 0-based column index of each field.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColumnMappingDto {
    pub cable_id: u32,
    pub from: u32,
    pub to: u32,
    pub cable_type: Option<u32>,
    pub length: Option<u32>,
    pub notes: Option<u32>,
    #[serde(default)]
    pub description: Option<u32>,
    #[serde(default)]
    pub quantity: Option<u32>,
    #[serde(default)]
    pub event: Option<u32>,
    #[serde(default)]
    pub room: Option<u32>,
    #[serde(default)]
    pub system: Option<u32>,
}

/// How to read a pull sheet (all `None`: first visible worksheet, header
/// found among the first lines, columns mapped from the header names).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetReadDto {
    #[serde(default)]
    pub sheet: Option<String>,
    /// 1-based line (worksheet row) of the header.
    #[serde(default)]
    pub header_line: Option<u32>,
    #[serde(default)]
    pub mapping: Option<ColumnMappingDto>,
    /// Do not reuse the reading saved with the last applied sheet.
    #[serde(default)]
    pub ignore_saved: bool,
}

/// One line of the sheet as read (cells shortened for display).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetRawLineDto {
    pub line: u32,
    pub cells: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetIssueDto {
    pub row: u32,
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullSheetPreviewDto {
    pub revision: String,
    pub encoding: String,
    pub delimiter: String,
    pub headers: Vec<String>,
    pub mapping: ColumnMappingDto,
    pub auto_mapped: bool,
    pub row_count: u32,
    pub issues: Vec<SheetIssueDto>,
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub changed: Vec<String>,
    /// Traced cables whose id is not on the new sheet: they are kept.
    pub traced_not_in_sheet: Vec<String>,
    pub unchanged: bool,
    /// Changed or removed lines that already have a route: the route, its
    /// cable type and notes are kept; only the sheet values change.
    #[serde(default)]
    pub traced_changed: Vec<String>,
    /// Manual edits whose sheet value the new sheet changes: kept, and
    /// named here (line, field, edited value, sheet before and after).
    #[serde(default)]
    pub edits_affected: Vec<String>,
    /// Workbooks: the worksheet read and every worksheet of the file.
    #[serde(default)]
    pub sheet: Option<String>,
    #[serde(default)]
    pub sheets: Vec<String>,
    /// Line of the header row (lines above it are skipped).
    #[serde(default)]
    pub header_line: u32,
    /// The first lines of the sheet, to choose the header and see values.
    #[serde(default)]
    pub head: Vec<SheetRawLineDto>,
    /// Required columns not found: map them by hand (nothing to apply).
    #[serde(default)]
    pub missing: Vec<String>,
    /// Automatic matches with another candidate column: confirm the
    /// mapping (read it again as given) before applying.
    #[serde(default)]
    pub ambiguous: Vec<String>,
    /// The worksheet, header line and columns of the last applied sheet
    /// were reused (same header names).
    #[serde(default)]
    pub reused: bool,
    /// Why the saved reading was or was not reused (`None`: no saved one,
    /// or the operator chose the reading).
    #[serde(default)]
    pub reading_note: Option<String>,
}

/// One console strip as the console link last saw it (Audio workspace).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioStripDto {
    /// `ch`, `auxin`, `bus`, `mtx`, `main` or `dca`.
    pub kind: String,
    /// 1-based position in its kind.
    pub n: usize,
    pub name: String,
    /// 0.0 to 1.0, the console's own fader value.
    pub fader: f32,
    /// true = channel open (not muted).
    pub on: bool,
    pub pan: f32,
    /// Preamp, EQ, dynamics, sends and colour as `(key, value)` pairs in natural units
    /// (the keys of `cablepath_audio::Proc`). Only the keys this kind of strip has.
    #[serde(default)]
    pub params: Vec<(String, f32)>,
}

/// One NDI sender as announced on the network. Announced is not connected.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NdiSourceDto {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub addresses: Vec<String>,
    /// Seconds since it last announced itself.
    pub seen_ago_s: u64,
}

/// State of the NDI listener (`on: false` when switched off).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NdiStatusDto {
    pub on: bool,
    /// Network card address in use, empty for the default.
    pub card: String,
    pub sources: Vec<NdiSourceDto>,
}

/// The picture of one NDI source, as the preview helper last sent it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NdiPreviewDto {
    /// Source asked for; empty when no preview is running.
    pub source: String,
    pub running: bool,
    pub width: u32,
    pub height: u32,
    pub rate_num: u32,
    pub rate_den: u32,
    pub alpha: bool,
    /// Preview pictures received since it started.
    pub frames: u64,
    /// Sound sample rate in hertz; 0 until sound arrives.
    pub sample_rate: u32,
    pub channels: u32,
    /// Peak per channel since the last report, in dBFS (first 16 channels).
    pub levels_dbfs: Vec<f32>,
    /// Latest picture, reduced, as PNG in base64. Empty until one arrives.
    pub png_base64: String,
    pub error: Option<String>,
}

/// A monitor the computer reports (for sending a source to a screen).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonitorDto {
    /// Name the system gives it; what a saved choice is matched on.
    pub id: String,
    pub width: u32,
    pub height: u32,
    pub primary: bool,
}

/// One universe heard on the network.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DmxUniverseDto {
    /// `Art-Net` or `sACN`.
    pub protocol: String,
    pub universe: u16,
    pub from: String,
    /// sACN source name.
    pub source: String,
    pub priority: Option<u8>,
    pub levels: Vec<u8>,
}

/// One Art-Net node that answered ArtPoll.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DmxNodeDto {
    pub address: String,
    pub short_name: String,
    pub long_name: String,
}

/// State of the lighting monitor (`on: false` when switched off).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DmxStatusDto {
    pub on: bool,
    pub universes: Vec<DmxUniverseDto>,
    pub nodes: Vec<DmxNodeDto>,
    /// What could not be opened.
    pub notes: Vec<String>,
}

/// State of the console link.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AudioLinkDto {
    pub connected: bool,
    /// `host:port` while connected.
    pub console: String,
    /// Datagrams from the console so far (0 = nothing heard yet).
    pub heard: u64,
    pub strips: Vec<AudioStripDto>,
}

/// One device the AV OFFICE import would add to Gear.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AvofficeItemDto {
    pub id: String,
    pub name: String,
    pub ports: usize,
}

/// One cable the AV OFFICE import would add as a patch.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AvofficePatchDto {
    /// `device:port` of the source end.
    pub from: String,
    /// `device:port` of the target end.
    pub to: String,
}

/// What importing an `.avoffice` file would change. Nothing is written until it is applied.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AvofficePreviewDto {
    pub project_name: String,
    pub new_items: Vec<AvofficeItemDto>,
    /// Device ids already in the project, left untouched.
    pub already_present: Vec<String>,
    pub patches: Vec<AvofficePatchDto>,
    /// Cables that could not be staged: (cable id, reason).
    pub rejected: Vec<(String, String)>,
    pub ports_without_signal: usize,
    /// What the reader could not interpret (shown as is).
    pub warnings: Vec<String>,
    /// Racks and networks the import would add (ids start with `avo-rack-` / `avo-net-`).
    #[serde(default)]
    pub racks: Vec<AvofficeItemDto>,
    #[serde(default)]
    pub networks: Vec<AvofficeItemDto>,
    /// Network ids whose range was read from a three-number prefix and taken as /24.
    #[serde(default)]
    pub networks_assumed_24: Vec<String>,
    /// Rack, network and wall ids already in the project.
    #[serde(default)]
    pub extra_present: Vec<String>,
    /// Racks, networks or screens left out: (file id or name, reason).
    #[serde(default)]
    pub extra_rejected: Vec<(String, String)>,
    /// Device slots of the new racks that were placed (row counted from the top of the rack).
    #[serde(default)]
    pub slots_placed: usize,
    /// Device slots that were not placed, each with the reason.
    #[serde(default)]
    pub slots_unplaced: Vec<String>,
    /// LED walls the import would add (ids start with `avo-screen-`); the name carries the
    /// tile and the size, and `ports` is the number of removed tiles that were not applied.
    #[serde(default)]
    pub walls: Vec<AvofficeItemDto>,
}
