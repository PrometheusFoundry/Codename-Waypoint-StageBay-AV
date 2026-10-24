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

    pub const fn from_mm(mm: i64) -> Length {
        Length(mm * 1_000)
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

/// Convert a measured drawing value to a `Length`, rounding half away from
/// zero to the nearest micrometre (the only rounding step in the engine).
pub fn length_from_units(value: f64, unit: LinearUnit) -> Result<Length, UnitError> {
    let _ = (value, unit);
    todo!("FORGE")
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
    Segment { segment_id: String, source: SourceRef },
    Rule { rule_id: String, kind: RuleKind, revision: u32 },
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
    Selected { length: Length, catalog_revision: String },
    Unresolved,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalculationResult {
    pub engine_version: &'static str,
    pub route_id: String,
    /// Every term of the sum, in order: segments as given, then approved rules as given.
    pub contributions: Vec<Contribution>,
    pub measured_path: Option<Length>,
    pub required_length: Option<Length>,
    pub stock: StockSelection,
    pub findings: Vec<Finding>,
}

impl CalculationResult {
    /// True when a required length exists and no error finding was raised.
    pub fn is_resolved(&self) -> bool {
        self.required_length.is_some() && !self.findings.iter().any(|f| f.severity == Severity::Error)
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
}

pub fn calculate(input: &CalculationInput<'_>) -> CalculationResult {
    let _ = input;
    todo!("FORGE")
}
