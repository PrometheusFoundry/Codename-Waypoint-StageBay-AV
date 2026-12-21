//! Shared drawings (ADR-0010 phase 5), pure parts.
//!
//! All coordinates are integer micrometres in the drawing's own space; no
//! float and no unit conversion happen here. A clash is only a flag for a
//! person: two items of different departments closer than a tolerance.

/// A point of a layer item, in drawing micrometres.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pt {
    pub x_um: i64,
    pub y_um: i64,
}

fn sq_dist(a: Pt, b: Pt) -> u128 {
    let dx = u128::from(a.x_um.abs_diff(b.x_um));
    let dy = u128::from(a.y_um.abs_diff(b.y_um));
    // Each square is below 2^128; the sum saturates instead of wrapping.
    (dx * dx).saturating_add(dy * dy)
}

/// Euclidean distance in micrometres, rounded down, saturating at `i64::MAX`.
/// Exact integer maths.
pub fn distance_um(a: Pt, b: Pt) -> i64 {
    i64::try_from(sq_dist(a, b).isqrt()).unwrap_or(i64::MAX)
}

/// Two items clash when they are within `tol_um` (inclusive). A negative
/// tolerance never matches.
pub fn is_clash(a: Pt, b: Pt, tol_um: i64) -> bool {
    u128::try_from(tol_um).is_ok_and(|t| sq_dist(a, b) <= t * t)
}
