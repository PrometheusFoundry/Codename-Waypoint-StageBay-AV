//! Route pick ids shared by the engine and the UI.
//!
//! A pick is either a snap point id (`v:<handle>:<i>`, `b:<handle>`) or a
//! **free point** the operator clicked anywhere on the drawing:
//! `p:<x>,<y>` in drawing units. Free points are stored with the project like
//! any pick (same `traced_picks.snap_id` column), so a route re-traces to the
//! same geometry on reopen. Coordinates are written with Rust's shortest
//! round-trip `f64` text, so parsing gives back the exact value.

/// Prefix of a free-point pick id.
pub const FREE_PREFIX: &str = "p:";

/// The pick id of a free point at drawing coordinates `(x, y)`, rounded to
/// 1/1000 of a drawing unit (a click is never more precise than that).
/// `None` for a non-finite coordinate.
pub fn free_pick_id(x: f64, y: f64) -> Option<String> {
    let r = |v: f64| {
        let q = (v * 1000.0).round() / 1000.0;
        if q == 0.0 { 0.0 } else { q } // no "-0"
    };
    (x.is_finite() && y.is_finite()).then(|| format!("{FREE_PREFIX}{},{}", r(x), r(y)))
}

/// Coordinates of a free-point pick id, or `None` for any other id (or a
/// malformed / non-finite one).
pub fn parse_free_pick(id: &str) -> Option<[f64; 2]> {
    let rest = id.strip_prefix(FREE_PREFIX)?;
    let (x, y) = rest.split_once(',')?;
    let (x, y) = (x.parse::<f64>().ok()?, y.parse::<f64>().ok()?);
    (x.is_finite() && y.is_finite()).then_some([x, y])
}

/// True when `id` names a free point (well formed).
pub fn is_free_pick(id: &str) -> bool {
    parse_free_pick(id).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_picks_round_trip_exactly() {
        let id = free_pick_id(1234.5678, -0.0004).unwrap();
        assert_eq!(id, "p:1234.568,0");
        assert_eq!(parse_free_pick(&id), Some([1234.568, 0.0]));
        let id = free_pick_id(0.1 + 0.2, 3e6).unwrap();
        assert_eq!(parse_free_pick(&id), Some([0.3, 3_000_000.0]));
        assert_eq!(free_pick_id(f64::NAN, 0.0), None);
        for bad in [
            "v:30:1", "p:", "p:1", "p:a,b", "p:1,NaN", "p:inf,0", "P:1,2",
        ] {
            assert_eq!(parse_free_pick(bad), None, "{bad}");
        }
    }
}
