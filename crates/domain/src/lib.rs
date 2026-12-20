//! StageBay domain core: units, routes, explicit rules, and stock-length
//! selection. Pure and deterministic: no I/O, no UI, no parser types, no
//! floating-point accumulation. Lengths are integer micrometres.
//!
//! Contract (from the starter brief):
//! required = sum(measured segments) + approved vertical transitions
//!          + approved slack + approved service loops + approved allowances.
//! Anything missing makes the result unresolved with a finding; nothing is
//! ever estimated.

pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");

pub mod measure;
pub use measure::{
    Calibration, CalibrationError, DrawingScale, FormattedLength, ImperialNotation, LengthFormat,
    LengthParseError, LengthStyle, MeasurementSettings, MeasurementSystem, ParsedLength, Rounding,
    ScaleError, ScaleOrigin, format_length, parse_length,
};

/// A non-negative length in integer micrometres.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct Length(i64);

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for Length {
    /// Rejects a negative number of micrometres instead of storing it.
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Length, D::Error> {
        let um = i64::deserialize(d)?;
        if um < 0 {
            return Err(serde::de::Error::custom("length must not be negative"));
        }
        Ok(Length(um))
    }
}

impl Length {
    pub const ZERO: Length = Length(0);

    pub const fn from_um(um: i64) -> Length {
        Length(um)
    }

    /// `None` when the value does not fit in i64 micrometres.
    pub const fn from_mm(mm: i64) -> Option<Length> {
        match mm.checked_mul(1_000) {
            Some(um) => Some(Length(um)),
            None => None,
        }
    }

    pub const fn um(self) -> i64 {
        self.0
    }

    /// For display only; never feed back into calculations.
    pub fn as_m(self) -> f64 {
        self.0 as f64 / 1_000_000.0
    }
}

/// Real-world linear units a drawing or rule may use. Factors are exact.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LinearUnit {
    Millimetre,
    Centimetre,
    Decimetre,
    Metre,
    Kilometre,
    Inch,
    Foot,
    Yard,
}

impl LinearUnit {
    pub const fn um_per_unit(self) -> i64 {
        match self {
            LinearUnit::Millimetre => 1_000,
            LinearUnit::Centimetre => 10_000,
            LinearUnit::Decimetre => 100_000,
            LinearUnit::Metre => 1_000_000,
            LinearUnit::Kilometre => 1_000_000_000,
            LinearUnit::Inch => 25_400,
            LinearUnit::Foot => 304_800,
            LinearUnit::Yard => 914_400,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UnitError {
    NotFinite,
    Negative,
    OutOfRange,
}

/// 2^53 um (about 9 000 km): the largest length that every consumer,
/// including an f64 or a JS number in the UI, holds to the micrometre.
/// Conversions and sums above it are refused, never rounded.
pub const MAX_EXACT_UM: i64 = 1 << 53;

/// Convert a measured drawing value to a `Length`, rounding half away from
/// zero to the nearest micrometre (the only rounding step in the engine).
pub fn length_from_units(value: f64, unit: LinearUnit) -> Result<Length, UnitError> {
    if !value.is_finite() {
        return Err(UnitError::NotFinite);
    }
    if value < 0.0 {
        return Err(UnitError::Negative);
    }
    let um = (value * unit.um_per_unit() as f64).round();
    // Above 2^53 um (about 9 000 km) an f64 cannot represent every micrometre,
    // so a result there would be silently quantised. Refuse it.
    if um > MAX_EXACT_UM as f64 {
        return Err(UnitError::OutOfRange);
    }
    Ok(Length(um as i64))
}

/// Where a value came from, e.g. "drawing.dxf#handle=4E/layer=AV-CABLE-ROUTE".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceRef(pub String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SegmentStatus {
    /// Measured from geometry with confirmed units.
    Measured(Length),
    /// Geometry exists but could not be measured (unsupported entity, units
    /// unresolved, inside an untransformed block, ...).
    Unresolved { reason: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteSegment {
    pub id: String,
    pub source: SourceRef,
    pub status: SegmentStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    pub id: String,
    pub segments: Vec<RouteSegment>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleKind {
    VerticalTransition,
    Slack,
    ServiceLoop,
    Allowance,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Approval {
    Approved { by: String, date: String },
    Pending,
}

/// An explicit, named length contribution (technician experience made visible).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoutingRule {
    pub id: String,
    pub name: String,
    pub kind: RuleKind,
    pub length: Length,
    pub approval: Approval,
    pub revision: u32,
}

/// Slack as a percentage of the measured path, held between a minimum and a
/// maximum length (ADR-0003). One policy per cable type; it is a rule like
/// any other: excluded with a warning until approved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlackPolicy {
    pub id: String,
    pub name: String,
    /// Basis points of the measured path: 1 000 = 10 %. At most 10 000.
    pub percent_bp: u32,
    pub min: Length,
    pub max: Length,
    pub approval: Approval,
    pub revision: u32,
}

/// Largest number of cables joined end to end for one run (ADR-0003). A run
/// that needs more is unresolved (`STOCK_EXCEEDS_MAX`).
pub const MAX_JOIN_PIECES: u8 = 8;

/// Approved stock lengths for one cable spec, versioned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StockCatalog {
    pub revision: String,
    pub lengths: Vec<Length>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionPolicy {
    /// Smallest catalog length that is >= the required length.
    SmallestAtLeastRequired,
    /// One cable as `SmallestAtLeastRequired` when one is long enough;
    /// otherwise the fewest cables joined end to end (at most
    /// `MAX_JOIN_PIECES`), then the smallest total, then the longest pieces
    /// first. A join raises a `STOCK_JOINED` warning (ADR-0003).
    JoinFewest,
}

#[derive(Clone, Debug)]
pub struct CalculationInput<'a> {
    pub route: &'a Route,
    pub rules: &'a [RoutingRule],
    /// Percentage slack for this cable type, added after the rules.
    pub slack: Option<&'a SlackPolicy>,
    pub catalog: Option<&'a StockCatalog>,
    pub policy: SelectionPolicy,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContributionSource {
    Segment {
        segment_id: String,
        source: SourceRef,
    },
    Rule {
        rule_id: String,
        kind: RuleKind,
        revision: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contribution {
    pub label: String,
    pub source: ContributionSource,
    pub length: Length,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Info,
    Warning,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub severity: Severity,
    pub code: &'static str,
    /// Id of the route, segment, rule, or catalog the finding is about.
    pub subject: String,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StockSelection {
    Selected {
        length: Length,
        catalog_revision: String,
    },
    /// Several cables joined end to end, longest first.
    Joined {
        lengths: Vec<Length>,
        catalog_revision: String,
    },
    Unresolved,
}

impl StockSelection {
    /// Every selected piece (empty when unresolved).
    pub fn pieces(&self) -> &[Length] {
        match self {
            StockSelection::Selected { length, .. } => std::slice::from_ref(length),
            StockSelection::Joined { lengths, .. } => lengths,
            StockSelection::Unresolved => &[],
        }
    }

    pub fn catalog_revision(&self) -> Option<&str> {
        match self {
            StockSelection::Selected {
                catalog_revision, ..
            }
            | StockSelection::Joined {
                catalog_revision, ..
            } => Some(catalog_revision),
            StockSelection::Unresolved => None,
        }
    }
}

/// A segment that could not be measured, kept visible beside the sum.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnresolvedSegment {
    pub segment_id: String,
    pub source: SourceRef,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalculationResult {
    pub engine_version: &'static str,
    pub route_id: String,
    /// Every term of the sum, in order: segments as given, then approved rules as given.
    pub contributions: Vec<Contribution>,
    /// Every `SegmentStatus::Unresolved` segment, in route order.
    pub unresolved_segments: Vec<UnresolvedSegment>,
    pub measured_path: Option<Length>,
    pub required_length: Option<Length>,
    pub stock: StockSelection,
    pub findings: Vec<Finding>,
}

impl CalculationResult {
    /// True when a required length exists and no error finding was raised.
    pub fn is_resolved(&self) -> bool {
        self.required_length.is_some()
            && !self.findings.iter().any(|f| f.severity == Severity::Error)
    }
}

/// One line of the stock pick list: how many reels of one catalog length.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StockLine {
    pub catalog_revision: String,
    pub length: Length,
    pub count: u32,
}

/// Spare length on one resolved route: selected stock minus required length.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteMargin {
    pub route_id: String,
    pub margin: Length,
}

/// Project-level takeoff totals. Only resolved routes contribute numbers;
/// unresolved routes are listed by id and never estimated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TakeoffSummary {
    pub route_count: u32,
    pub resolved_count: u32,
    /// Route ids that are not resolved, in input order.
    pub unresolved_route_ids: Vec<String>,
    /// Sum of required lengths over resolved routes. `None` when the sum
    /// exceeds `MAX_EXACT_UM` (refused, never rounded).
    pub total_required_resolved: Option<Length>,
    /// Selected stock grouped by (catalog revision, length), sorted.
    pub stock: Vec<StockLine>,
    /// Per resolved route, in input order.
    pub margins: Vec<RouteMargin>,
}

/// Deterministic project totals over already-calculated routes.
pub fn summarize(results: &[CalculationResult]) -> TakeoffSummary {
    let mut resolved_count = 0u32;
    let mut unresolved_route_ids = Vec::new();
    let mut total: Option<i64> = Some(0);
    let mut stock: std::collections::BTreeMap<(String, Length), u32> = Default::default();
    let mut margins = Vec::new();
    for r in results {
        let selected = match (r.stock.catalog_revision(), r.required_length) {
            (Some(rev), Some(req)) if r.is_resolved() => Some((r.stock.pieces(), rev, req)),
            _ => None,
        };
        let Some((pieces, revision, required)) = selected else {
            unresolved_route_ids.push(r.route_id.clone());
            continue;
        };
        resolved_count += 1;
        total = total
            .and_then(|t| t.checked_add(required.um()))
            .filter(|t| *t <= MAX_EXACT_UM);
        for piece in pieces {
            *stock.entry((revision.to_string(), *piece)).or_default() += 1;
        }
        let supplied = pieces
            .iter()
            .try_fold(0i64, |acc, p| acc.checked_add(p.um()));
        if let Some(m) = supplied.and_then(|s| s.checked_sub(required.um())) {
            margins.push(RouteMargin {
                route_id: r.route_id.clone(),
                margin: Length(m),
            });
        }
    }
    TakeoffSummary {
        route_count: results.len() as u32,
        resolved_count,
        unresolved_route_ids,
        total_required_resolved: total.map(Length),
        stock: stock
            .into_iter()
            .map(|((catalog_revision, length), count)| StockLine {
                catalog_revision,
                length,
                count,
            })
            .collect(),
        margins,
    }
}

/// Finding codes (stable identifiers used by validation and export).
pub mod codes {
    pub const ROUTE_EMPTY: &str = "ROUTE_EMPTY";
    pub const SEGMENT_UNRESOLVED: &str = "SEGMENT_UNRESOLVED";
    pub const SEGMENT_DUPLICATE: &str = "SEGMENT_DUPLICATE";
    pub const SEGMENT_ZERO_LENGTH: &str = "SEGMENT_ZERO_LENGTH";
    pub const RULE_NOT_APPROVED: &str = "RULE_NOT_APPROVED";
    pub const RULE_DUPLICATE: &str = "RULE_DUPLICATE";
    pub const STOCK_CATALOG_MISSING: &str = "STOCK_CATALOG_MISSING";
    pub const STOCK_EXCEEDS_MAX: &str = "STOCK_EXCEEDS_MAX";
    pub const NEGATIVE_LENGTH: &str = "NEGATIVE_LENGTH";
    pub const ARITHMETIC_OVERFLOW: &str = "ARITHMETIC_OVERFLOW";
    pub const ROUTE_NO_LENGTH: &str = "ROUTE_NO_LENGTH";
    pub const STOCK_CATALOG_INVALID: &str = "STOCK_CATALOG_INVALID";
    pub const SLACK_POLICY_INVALID: &str = "SLACK_POLICY_INVALID";
    pub const STOCK_JOINED: &str = "STOCK_JOINED";
}

/// Deterministic route calculation.
///
/// Every running sum is capped at `MAX_EXACT_UM`: past it the result raises
/// `ARITHMETIC_OVERFLOW` and the affected length stays `None`.
///
/// Finding order: route, segments (input order), rules (input order),
/// arithmetic, stock. Duplicate ids are treated as ambiguous input: they raise
/// an Error and null `measured_path`, `required_length` and stock, because a
/// duplicated id may mean a double-counted or shadowed measurement.
pub fn calculate(input: &CalculationInput<'_>) -> CalculationResult {
    let route = input.route;
    let mut findings: Vec<Finding> = Vec::new();
    let mut contributions: Vec<Contribution> = Vec::new();
    let mut unresolved_segments: Vec<UnresolvedSegment> = Vec::new();
    let mut blocked = false;
    let push = |f: &mut Vec<Finding>, severity, code, subject: &str, message: String| {
        f.push(Finding {
            severity,
            code,
            subject: subject.to_string(),
            message,
        });
    };

    if route.segments.is_empty() {
        blocked = true;
        push(
            &mut findings,
            Severity::Error,
            codes::ROUTE_EMPTY,
            &route.id,
            "route has no segments".into(),
        );
    }

    let mut seen_segments = std::collections::BTreeSet::new();
    for seg in &route.segments {
        if !seen_segments.insert(seg.id.as_str()) {
            blocked = true;
            push(
                &mut findings,
                Severity::Error,
                codes::SEGMENT_DUPLICATE,
                &seg.id,
                "duplicate segment id".into(),
            );
        }
        match &seg.status {
            SegmentStatus::Unresolved { reason } => {
                blocked = true;
                unresolved_segments.push(UnresolvedSegment {
                    segment_id: seg.id.clone(),
                    source: seg.source.clone(),
                    reason: reason.clone(),
                });
                push(
                    &mut findings,
                    Severity::Error,
                    codes::SEGMENT_UNRESOLVED,
                    &seg.id,
                    format!("segment could not be measured: {reason}"),
                );
            }
            SegmentStatus::Measured(len) => {
                if len.um() < 0 {
                    blocked = true;
                    push(
                        &mut findings,
                        Severity::Error,
                        codes::NEGATIVE_LENGTH,
                        &seg.id,
                        "segment length is negative".into(),
                    );
                } else if len.um() == 0 {
                    push(
                        &mut findings,
                        Severity::Warning,
                        codes::SEGMENT_ZERO_LENGTH,
                        &seg.id,
                        "segment length is zero".into(),
                    );
                }
                contributions.push(Contribution {
                    label: format!("segment {}", seg.id),
                    source: ContributionSource::Segment {
                        segment_id: seg.id.clone(),
                        source: seg.source.clone(),
                    },
                    length: *len,
                });
            }
        }
    }
    let segment_terms = contributions.len();

    let mut seen_rules = std::collections::BTreeSet::new();
    for rule in input.rules {
        if !seen_rules.insert(rule.id.as_str()) {
            blocked = true;
            push(
                &mut findings,
                Severity::Error,
                codes::RULE_DUPLICATE,
                &rule.id,
                "duplicate rule id".into(),
            );
        }
        let approved = matches!(&rule.approval,
            Approval::Approved { by, date } if !by.trim().is_empty() && !date.trim().is_empty());
        if !approved {
            push(
                &mut findings,
                Severity::Warning,
                codes::RULE_NOT_APPROVED,
                &rule.id,
                "rule has no complete approval (approver and date) and was excluded".into(),
            );
            continue;
        }
        if rule.length.um() < 0 {
            blocked = true;
            push(
                &mut findings,
                Severity::Error,
                codes::NEGATIVE_LENGTH,
                &rule.id,
                "rule length is negative".into(),
            );
        }
        contributions.push(Contribution {
            label: rule.name.clone(),
            source: ContributionSource::Rule {
                rule_id: rule.id.clone(),
                kind: rule.kind,
                revision: rule.revision,
            },
            length: rule.length,
        });
    }

    // Percentage slack: validated now, sized once the measured path is known.
    let mut slack = None;
    if let Some(policy) = input.slack {
        let approved = matches!(&policy.approval,
            Approval::Approved { by, date } if !by.trim().is_empty() && !date.trim().is_empty());
        if !approved {
            push(
                &mut findings,
                Severity::Warning,
                codes::RULE_NOT_APPROVED,
                &policy.id,
                "slack policy has no complete approval (approver and date) and was excluded".into(),
            );
        } else if policy.percent_bp > 10_000
            || policy.min.um() < 0
            || policy.max.um() < 0
            || policy.min > policy.max
        {
            blocked = true;
            push(
                &mut findings,
                Severity::Error,
                codes::SLACK_POLICY_INVALID,
                &policy.id,
                "slack policy is invalid: percentage above 100 %, negative bound, or minimum above maximum".into(),
            );
        } else if seen_rules.contains(policy.id.as_str()) {
            blocked = true;
            push(
                &mut findings,
                Severity::Error,
                codes::RULE_DUPLICATE,
                &policy.id,
                "duplicate rule id".into(),
            );
        } else {
            slack = Some(policy);
        }
    }

    let mut measured_path = None;
    let mut required_length = None;
    if !blocked {
        let sum = |terms: &[Contribution], start: i64| {
            terms.iter().try_fold(start, |acc, c| {
                acc.checked_add(c.length.um())
                    .filter(|total| *total <= MAX_EXACT_UM)
            })
        };
        match sum(&contributions[..segment_terms], 0) {
            None => overflow(&mut findings, &route.id),
            Some(0) => {
                measured_path = Some(Length::ZERO);
                push(
                    &mut findings,
                    Severity::Error,
                    codes::ROUTE_NO_LENGTH,
                    &route.id,
                    "route has segments but no measured length".into(),
                );
            }
            Some(path) => {
                measured_path = Some(Length(path));
                if let Some(policy) = slack {
                    contributions.push(slack_contribution(policy, path));
                }
                match sum(&contributions[segment_terms..], path) {
                    None => overflow(&mut findings, &route.id),
                    Some(total) => required_length = Some(Length(total)),
                }
            }
        }
    }

    let mut stock = StockSelection::Unresolved;
    if let Some(required) = required_length {
        let invalid = input
            .catalog
            .is_some_and(|c| c.lengths.iter().any(|l| l.um() <= 0));
        if let Some(cat) = input.catalog.filter(|_| invalid) {
            push(
                &mut findings,
                Severity::Error,
                codes::STOCK_CATALOG_INVALID,
                &cat.revision,
                "catalog contains zero or negative stock lengths; they were ignored".into(),
            );
        }
        match input.catalog.filter(|c| !c.lengths.is_empty()) {
            None => push(
                &mut findings,
                Severity::Error,
                codes::STOCK_CATALOG_MISSING,
                &route.id,
                "no stock catalog (or an empty one) is available".into(),
            ),
            Some(cat) => {
                let usable: Vec<Length> =
                    cat.lengths.iter().copied().filter(|l| l.um() > 0).collect();
                let single = usable.iter().copied().filter(|l| *l >= required).min();
                let joined = match (single, input.policy) {
                    (None, SelectionPolicy::JoinFewest) => join_fewest(&usable, required),
                    _ => None,
                };
                match (single, joined) {
                    (Some(length), _) => {
                        stock = StockSelection::Selected {
                            length,
                            catalog_revision: cat.revision.clone(),
                        }
                    }
                    (None, Some(lengths)) => {
                        push(
                            &mut findings,
                            Severity::Warning,
                            codes::STOCK_JOINED,
                            &route.id,
                            format!(
                                "{} cables joined end to end (see stock); {} coupler(s) needed",
                                lengths.len(),
                                lengths.len() - 1
                            ),
                        );
                        stock = StockSelection::Joined {
                            lengths,
                            catalog_revision: cat.revision.clone(),
                        };
                    }
                    // An all-invalid catalog is already reported above.
                    (None, None) if usable.is_empty() => {}
                    (None, None) => push(
                        &mut findings,
                        Severity::Error,
                        codes::STOCK_EXCEEDS_MAX,
                        &cat.revision,
                        "required length exceeds the longest catalog stock length".into(),
                    ),
                }
            }
        }
    }

    CalculationResult {
        engine_version: ENGINE_VERSION,
        route_id: route.id.clone(),
        contributions,
        unresolved_segments,
        measured_path,
        required_length,
        stock,
        findings,
    }
}

/// Slack for `path` micrometres: the percentage rounded up to the
/// micrometre, then held between the policy's minimum and maximum.
fn slack_contribution(policy: &SlackPolicy, path: i64) -> Contribution {
    let raw = (path as i128 * policy.percent_bp as i128 + 9_999) / 10_000;
    let raw = i64::try_from(raw).unwrap_or(i64::MAX);
    let (length, bound) = if raw < policy.min.um() {
        (policy.min, ", relevé au min")
    } else if raw > policy.max.um() {
        (policy.max, ", plafonné au max")
    } else {
        (Length(raw), "")
    };
    let whole = policy.percent_bp / 100;
    let frac = policy.percent_bp % 100;
    let pct = if frac == 0 {
        whole.to_string()
    } else {
        format!("{whole},{frac:02}")
            .trim_end_matches('0')
            .to_string()
    };
    Contribution {
        label: format!("{} : {pct} % du parcours{bound}", policy.name),
        source: ContributionSource::Rule {
            rule_id: policy.id.clone(),
            kind: RuleKind::Slack,
            revision: policy.revision,
        },
        length,
    }
}

/// Fewest pieces from `usable` (all > 0) whose total is >= `required`, then
/// the smallest total, then the longest pieces first. `None` when it needs
/// more than `MAX_JOIN_PIECES` pieces.
fn join_fewest(usable: &[Length], required: Length) -> Option<Vec<Length>> {
    let mut lengths: Vec<i64> = usable.iter().map(|l| l.um()).collect();
    lengths.sort_unstable_by(|a, b| b.cmp(a));
    lengths.dedup();
    let longest = *lengths.first()?;
    let req = required.um() as i128;
    let n = ((req + longest as i128 - 1) / longest as i128).max(1);
    if n > MAX_JOIN_PIECES as i128 {
        return None;
    }
    let n = n as usize;
    let mut best: Option<(i128, Vec<i64>)> = None;
    let mut current = Vec::with_capacity(n);
    search(&lengths, req, n, 0, 0, &mut current, &mut best);
    best.map(|(_, pieces)| pieces.into_iter().map(Length).collect())
}

/// Depth-first over non-increasing sequences; larger pieces are tried first
/// and only a strictly smaller total replaces the best, so ties keep the
/// sequence with the longer leading pieces.
fn search(
    lengths: &[i64],
    req: i128,
    n: usize,
    from: usize,
    sum: i128,
    current: &mut Vec<i64>,
    best: &mut Option<(i128, Vec<i64>)>,
) {
    let left = (n - current.len()) as i128;
    if left == 0 {
        if sum >= req && best.as_ref().is_none_or(|(b, _)| sum < *b) {
            *best = Some((sum, current.clone()));
        }
        return;
    }
    let smallest = *lengths.last().unwrap_or(&0) as i128;
    for (i, &len) in lengths.iter().enumerate().skip(from) {
        let len = len as i128;
        // Not even all-remaining-at-this-length reaches the run: smaller
        // lengths cannot either.
        if sum + left * len < req {
            break;
        }
        // Any completion is at least this; it cannot beat the best.
        let floor = (sum + len + (left - 1) * smallest).max(req);
        if best.as_ref().is_some_and(|(b, _)| floor >= *b) {
            continue;
        }
        current.push(len as i64);
        search(lengths, req, n, i, sum + len, current, best);
        current.pop();
        if best.as_ref().is_some_and(|(b, _)| *b == req) {
            return;
        }
    }
}

fn overflow(findings: &mut Vec<Finding>, route_id: &str) {
    findings.push(Finding {
        severity: Severity::Error,
        code: codes::ARITHMETIC_OVERFLOW,
        subject: route_id.to_string(),
        message: "length sum exceeds 2^53 micrometres (the exact limit)".into(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upper_bound_is_out_of_range() {
        assert_eq!(
            length_from_units(9.3e18, LinearUnit::Millimetre),
            Err(UnitError::OutOfRange)
        );
        assert_eq!(
            length_from_units(1e19, LinearUnit::Millimetre),
            Err(UnitError::OutOfRange)
        );
    }

    #[test]
    fn rounds_half_away_from_zero() {
        assert_eq!(
            length_from_units(0.0005, LinearUnit::Millimetre),
            Ok(Length(1))
        );
        assert_eq!(
            length_from_units(0.0004, LinearUnit::Millimetre),
            Ok(Length(0))
        );
    }

    #[test]
    fn overflow_in_rules_keeps_measured_path_under_cap() {
        let route = Route {
            id: "R".into(),
            segments: vec![RouteSegment {
                id: "S".into(),
                source: SourceRef("x".into()),
                status: SegmentStatus::Measured(Length(MAX_EXACT_UM)),
            }],
        };
        let rules = [RoutingRule {
            id: "A".into(),
            name: "a".into(),
            kind: RuleKind::Slack,
            length: Length(1),
            approval: Approval::Approved {
                by: "t".into(),
                date: "d".into(),
            },
            revision: 1,
        }];
        let r = calculate(&CalculationInput {
            route: &route,
            rules: &rules,
            slack: None,
            catalog: None,
            policy: SelectionPolicy::SmallestAtLeastRequired,
        });
        assert_eq!(r.measured_path, Some(Length(MAX_EXACT_UM)));
        assert_eq!(r.required_length, None);
        assert!(
            r.findings
                .iter()
                .any(|f| f.code == codes::ARITHMETIC_OVERFLOW)
        );
    }
}
