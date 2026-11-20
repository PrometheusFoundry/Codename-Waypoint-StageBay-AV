//! CablePath AV domain core: units, routes, explicit rules, and stock-length
//! selection. Pure and deterministic: no I/O, no UI, no parser types, no
//! floating-point accumulation. Lengths are integer micrometres.
//!
//! Contract (from the starter brief):
//! required = sum(measured segments) + approved vertical transitions
//!          + approved slack + approved service loops + approved allowances.
//! Anything missing makes the result unresolved with a finding; nothing is
//! ever estimated.

pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// A non-negative length in integer micrometres.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Length(i64);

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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinearUnit {
    Millimetre,
    Centimetre,
    Metre,
    Inch,
    Foot,
}

impl LinearUnit {
    pub const fn um_per_unit(self) -> i64 {
        match self {
            LinearUnit::Millimetre => 1_000,
            LinearUnit::Centimetre => 10_000,
            LinearUnit::Metre => 1_000_000,
            LinearUnit::Inch => 25_400,
            LinearUnit::Foot => 304_800,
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
}

#[derive(Clone, Debug)]
pub struct CalculationInput<'a> {
    pub route: &'a Route,
    pub rules: &'a [RoutingRule],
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
    /// ADR-0003: no single stock length fits, so the fewest catalog cables are
    /// joined. `pieces` are longest first; joints = `pieces.len() - 1`.
    Joined {
        pieces: Vec<Length>,
        catalog_revision: String,
    },
    Unresolved,
}

/// Most cables the engine joins for one run (ADR-0003). A run that needs more
/// stays unresolved with `STOCK_EXCEEDS_MAX`.
pub const MAX_JOINED_PIECES: usize = 8;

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
        let selected = match (&r.stock, r.required_length) {
            (
                StockSelection::Selected {
                    length,
                    catalog_revision,
                },
                Some(req),
            ) if r.is_resolved() => Some((vec![*length], catalog_revision, req)),
            (
                StockSelection::Joined {
                    pieces,
                    catalog_revision,
                },
                Some(req),
            ) if r.is_resolved() => Some((pieces.clone(), catalog_revision, req)),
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
        let mut sum: Option<i64> = Some(0);
        for piece in &pieces {
            *stock.entry((revision.clone(), *piece)).or_default() += 1;
            sum = sum.and_then(|s| s.checked_add(piece.um()));
        }
        if let Some(m) = sum.and_then(|s| s.checked_sub(required.um())) {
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
    pub const STOCK_JOINED: &str = "STOCK_JOINED";
    pub const TOTAL_OVERFLOW: &str = "TOTAL_OVERFLOW";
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
                let SelectionPolicy::SmallestAtLeastRequired = input.policy;
                let mut usable: Vec<Length> =
                    cat.lengths.iter().copied().filter(|l| l.um() > 0).collect();
                usable.sort_unstable_by(|a, b| b.cmp(a));
                usable.dedup();
                match usable.iter().copied().filter(|l| *l >= required).min() {
                    Some(length) => {
                        stock = StockSelection::Selected {
                            length,
                            catalog_revision: cat.revision.clone(),
                        }
                    }
                    // An all-invalid catalog is already reported above.
                    None if usable.is_empty() => {}
                    None => match join_fewest(&usable, required) {
                        Join::Pieces(pieces) => {
                            let list: Vec<String> =
                                pieces.iter().map(|p| p.um().to_string()).collect();
                            push(
                                &mut findings,
                                Severity::Warning,
                                codes::STOCK_JOINED,
                                &cat.revision,
                                format!(
                                    "no single stock length fits; joined {} cables of {} um ({} joint{}); required length unchanged",
                                    pieces.len(),
                                    list.join(" + "),
                                    pieces.len() - 1,
                                    if pieces.len() == 2 { "" } else { "s" },
                                ),
                            );
                            stock = StockSelection::Joined {
                                pieces,
                                catalog_revision: cat.revision.clone(),
                            };
                        }
                        Join::TooMany => push(
                            &mut findings,
                            Severity::Error,
                            codes::STOCK_EXCEEDS_MAX,
                            &cat.revision,
                            format!(
                                "required length needs more than {MAX_JOINED_PIECES} cables of the longest catalog stock length"
                            ),
                        ),
                        Join::Overflow => push(
                            &mut findings,
                            Severity::Error,
                            codes::TOTAL_OVERFLOW,
                            &cat.revision,
                            "joined stock total exceeds the exact limit".into(),
                        ),
                    },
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

enum Join {
    Pieces(Vec<Length>),
    TooMany,
    Overflow,
}

/// ADR-0003. `usable` is positive, distinct, sorted longest first, non-empty,
/// and its longest is below `required`. Finds the fewest pieces k with
/// `k * longest >= required`, then the k-piece multiset with the smallest sum
/// that reaches `required`; ties go to the lexicographically longest list
/// (longest first). All sums are checked integer micrometres.
fn join_fewest(usable: &[Length], required: Length) -> Join {
    let max = usable[0].um();
    // ceil(required / max) without overflow; required > max > 0 here.
    let k = ((required.um() - 1) / max + 1) as usize;
    if k > MAX_JOINED_PIECES {
        return Join::TooMany;
    }
    let min = usable[usable.len() - 1].um();
    let mut best: Option<(i64, Vec<Length>)> = None;
    let mut overflow = false;
    let mut current: Vec<Length> = Vec::with_capacity(k);
    #[allow(clippy::too_many_arguments)]
    fn dfs(
        usable: &[Length],
        start: usize,
        k: usize,
        sum: i64,
        required: i64,
        max: i64,
        min: i64,
        current: &mut Vec<Length>,
        best: &mut Option<(i64, Vec<Length>)>,
        overflow: &mut bool,
    ) {
        let left = (k - current.len()) as i64;
        if left == 0 {
            if sum >= required {
                let better = match best {
                    None => true,
                    Some((bs, bp)) => sum < *bs || (sum == *bs && *current > *bp),
                };
                if better {
                    *best = Some((sum, current.clone()));
                }
            }
            return;
        }
        // Even the longest remaining pieces cannot reach the requirement.
        let top_piece = max.min(usable[start].um());
        match top_piece.checked_mul(left).and_then(|r| sum.checked_add(r)) {
            Some(top) if top < required => return,
            Some(_) => {}
            None => {}
        }
        // Even the shortest remaining pieces already exceed the best sum.
        if let (Some((bs, _)), Some(low)) = (
            best.as_ref(),
            min.checked_mul(left).and_then(|r| sum.checked_add(r)),
        ) && low > *bs
        {
            return;
        }
        for i in start..usable.len() {
            let Some(next) = sum.checked_add(usable[i].um()) else {
                *overflow = true;
                continue;
            };
            current.push(usable[i]);
            dfs(
                usable, i, k, next, required, max, min, current, best, overflow,
            );
            current.pop();
        }
    }
    dfs(
        usable,
        0,
        k,
        0,
        required.um(),
        max,
        min,
        &mut current,
        &mut best,
        &mut overflow,
    );
    match best {
        Some((_, pieces)) => Join::Pieces(pieces),
        None if overflow => Join::Overflow,
        // k * longest >= required, so the all-longest multiset always exists.
        None => Join::TooMany,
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
