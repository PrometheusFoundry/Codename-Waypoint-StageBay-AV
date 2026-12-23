//! StageBay rigging and optics calculations: projector throw, lens shift,
//! camera cones and chain-hoist load estimates. Pure and deterministic: no
//! I/O, no UI, no floating point. Lengths are integer micrometres
//! (`cablepath_domain::Length`), weights are grams, ratios are thousandths.
//!
//! Scope (ADR-0014, Mubeen 2026-12-22): data and calculations only. There is
//! no drawing surface here; drawings come from CADcraft.
//!
//! Every result echoes its method and the engine version. Missing evidence
//! (a lens range, a hoist rating, a weight) stays unresolved: nothing is
//! invented or filled in. Load results always carry [`NOTICE_EN`] and
//! [`NOTICE_FR`]. That wording is PROPOSED and awaits Mubeen's approval.

pub mod camera;
pub mod load;
#[cfg(feature = "serde")]
pub mod project;
pub mod projector;

/// Bumped whenever a rule or rounding changes.
pub const ENGINE_VERSION: &str = "rigging-0.1.0";

/// Mandatory notice on every load result. PROPOSED wording, not yet approved.
pub const NOTICE_EN: &str = "Estimate only. This is not an engineering calculation. A qualified rigger or structural engineer must review and approve every load before it is used.";
/// French version of [`NOTICE_EN`]. PROPOSED wording, not yet approved.
pub const NOTICE_FR: &str = "Estimation seulement. Ce n'est pas un calcul d'ingénierie. Un gréeur qualifié ou un ingénieur en structure doit réviser et approuver chaque charge avant son utilisation.";

/// Why a figure could not be produced or why a check failed.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unresolved {
    /// A required input is absent. The string names it.
    Missing(String),
    /// An input is present but unusable (zero, negative, reversed range).
    Invalid(String),
    /// The case needs an engineer; the model refuses to guess.
    NeedsEngineer(String),
}

pub(crate) fn div_ceil(n: i128, d: i128) -> i128 {
    debug_assert!(d > 0);
    n.div_euclid(d) + i128::from(n.rem_euclid(d) != 0)
}

/// Round half away from zero (for non-negative `d`).
pub(crate) fn div_round(n: i128, d: i128) -> i128 {
    debug_assert!(d > 0);
    if n >= 0 {
        (n + d / 2) / d
    } else {
        -((-n + d / 2) / d)
    }
}
