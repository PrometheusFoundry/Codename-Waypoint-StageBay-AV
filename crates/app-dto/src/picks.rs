//! Route pick ids shared by the engine and the UI.
//!
//! A pick is either a snap point id (`v:<handle>:<i>`, `b:<handle>`) or a
//! **free point** the operator clicked anywhere on the drawing:
//! `p:<x>,<y>` in drawing units. Free points are stored with the project like
//! any pick (same `traced_picks.snap_id` column), so a route re-traces to the
//! same geometry on reopen. Coordinates are written with Rust's shortest
//! round-trip `f64` text, so parsing gives back the exact value.
//!
//! A pick can also be a **shared run** (`s:<run id>`, or `s:<run id>:r`
//! walked in reverse): a stretch of route saved once in the project (for
//! example FOH to the stage box) and used by several cables. It expands to
//! the run's own picks before tracing, so each cable is measured over the
//! whole physical path, and editing the run re-measures every cable on it.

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

/// Prefix of a shared-run pick id.
pub const RUN_PREFIX: &str = "s:";
const REVERSED: &str = ":r";

/// The pick id that inserts shared run `run_id` (reversed: last point first).
pub fn run_pick_id(run_id: &str, reversed: bool) -> String {
    format!(
        "{RUN_PREFIX}{run_id}{}",
        if reversed { REVERSED } else { "" }
    )
}

/// `(run id, reversed)` of a shared-run pick id, or `None` for any other id.
pub fn parse_run_pick(id: &str) -> Option<(&str, bool)> {
    let rest = id.strip_prefix(RUN_PREFIX)?;
    let (run, reversed) = match rest.strip_suffix(REVERSED) {
        Some(r) => (r, true),
        None => (rest, false),
    };
    (!run.is_empty() && !run.contains(':')).then_some((run, reversed))
}

/// Replace each shared-run pick with the run's picks (in reverse for
/// `:r`). `runs` gives a run's picks by id. An unknown run, or a run that
/// itself holds a run pick, is an error naming it: nothing is guessed.
pub fn expand_runs<'a>(
    picks: &[String],
    runs: impl Fn(&str) -> Option<&'a [String]>,
) -> Result<Vec<String>, String> {
    let mut out = Vec::with_capacity(picks.len());
    for p in picks {
        match parse_run_pick(p) {
            None if p.starts_with(RUN_PREFIX) => return Err(p.clone()),
            None => out.push(p.clone()),
            Some((id, reversed)) => {
                let run = runs(id).ok_or_else(|| p.clone())?;
                if run.iter().any(|q| q.starts_with(RUN_PREFIX)) {
                    return Err(p.clone());
                }
                if reversed {
                    out.extend(run.iter().rev().cloned());
                } else {
                    out.extend(run.iter().cloned());
                }
            }
        }
    }
    Ok(out)
}

/// The shared runs a pick list uses (each once, in order).
pub fn runs_used(picks: &[String]) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for (id, _) in picks.iter().filter_map(|p| parse_run_pick(p)) {
        if !ids.iter().any(|i| i == id) {
            ids.push(id.to_string());
        }
    }
    ids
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

    #[test]
    fn run_picks_expand_in_order_or_reversed() {
        let trunk: Vec<String> = ["a", "b", "c"].iter().map(|s| s.to_string()).collect();
        let lookup = |id: &str| (id == "PC-01").then_some(trunk.as_slice());
        let picks: Vec<String> = vec!["x".into(), run_pick_id("PC-01", false), "y".into()];
        assert_eq!(
            expand_runs(&picks, lookup).unwrap(),
            ["x", "a", "b", "c", "y"]
        );
        let picks = vec![run_pick_id("PC-01", true), "z".to_string()];
        assert_eq!(expand_runs(&picks, lookup).unwrap(), ["c", "b", "a", "z"]);
        assert_eq!(parse_run_pick("s:PC-01:r"), Some(("PC-01", true)));
        for bad in ["s:", "s::r", "s:a:b", "p:1,2"] {
            assert_eq!(parse_run_pick(bad), None, "{bad}");
        }
        assert_eq!(
            expand_runs(&["s:NOPE".to_string()], lookup),
            Err("s:NOPE".into())
        );
        assert_eq!(
            expand_runs(&["s:a:b".to_string()], lookup),
            Err("s:a:b".into())
        );
        let nested: Vec<String> = vec!["a".into(), "s:PC-01".into()];
        let lookup2 = |id: &str| (id == "PC-02").then_some(nested.as_slice());
        assert!(expand_runs(&["s:PC-02".to_string()], lookup2).is_err());
        assert_eq!(
            runs_used(&["s:B".into(), "x".into(), "s:A:r".into(), "s:B".into()]),
            ["B", "A"]
        );
    }
}
