//! Cable needs (ADR-0015): which cables a project requires, per department
//! and per category, from every source that names one: drawn traces, pull
//! sheet lines, diagram links and the LED wall schedule.
//!
//! Pure and deterministic. [`plan`] decides which records are the same
//! physical cable and keeps its evidence. The caller sizes each cable with
//! the calculation engine, then [`roll_up`] adds up. Nothing here measures,
//! estimates or fills in a length.

mod category;
mod plan;
mod totals;

pub use category::*;
pub use plan::*;
pub use totals::*;

/// Version of the matching, category, department and total rules.
pub const NEEDS_RULES_VERSION: &str = "NEEDS-2026-12-26";
