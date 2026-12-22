//! Editing the pick list of a route being traced or edited: an insertion
//! cursor, insert, delete and move. Pure list operations on pick ids (snap
//! ids or free points `p:x,y`); the core re-traces and measures the result.
//!
//! The cursor is the index where the next pick goes. `None` means "at the
//! end" (plain tracing). A stale cursor past the end counts as the end.

/// Where the next pick goes in a list of `len` picks.
pub fn insertion_index(len: usize, cursor: Option<usize>) -> usize {
    cursor.map_or(len, |c| c.min(len))
}

/// Insert `id` at the cursor and return the new cursor (just after the new
/// pick; `None` once it is back at the end).
pub fn insert(picks: &mut Vec<String>, cursor: Option<usize>, id: String) -> Option<usize> {
    let i = insertion_index(picks.len(), cursor);
    picks.insert(i, id);
    at_end(picks.len(), i + 1)
}

/// Remove the pick just before the cursor (the last pick when the cursor is
/// at the end: Backspace / "Retirer"). Returns the new cursor.
pub fn remove_before(picks: &mut Vec<String>, cursor: Option<usize>) -> Option<usize> {
    let i = insertion_index(picks.len(), cursor);
    if i == 0 {
        return cursor.and_then(|_| at_end(picks.len(), 0));
    }
    picks.remove(i - 1);
    at_end(picks.len(), i - 1)
}

/// Remove pick `i` (Alt+click on its handle). Returns the new cursor, kept on
/// the same neighbours.
pub fn remove_at(picks: &mut Vec<String>, cursor: Option<usize>, i: usize) -> Option<usize> {
    if i >= picks.len() {
        return cursor;
    }
    let c = insertion_index(picks.len(), cursor);
    picks.remove(i);
    match cursor {
        None => None,
        Some(_) => at_end(picks.len(), if c > i { c - 1 } else { c }),
    }
}

/// Replace pick `i` (a handle dragged to a new place).
pub fn replace_at(picks: &mut [String], i: usize, id: String) -> bool {
    match picks.get_mut(i) {
        Some(p) if *p != id => {
            *p = id;
            true
        }
        _ => false,
    }
}

/// Cursor after a click on handle `i`: insert after it; a second click on
/// the same handle goes back to the end.
pub fn toggle_after(len: usize, cursor: Option<usize>, i: usize) -> Option<usize> {
    let want = at_end(len, i + 1);
    if cursor == want { None } else { want }
}

/// The nearest point within `tol` (drawing units) of `at`, by id.
pub fn nearest<'a>(
    points: impl IntoIterator<Item = (&'a str, [f64; 2])>,
    at: [f64; 2],
    tol: f64,
) -> Option<&'a str> {
    points
        .into_iter()
        .map(|(id, p)| (id, (p[0] - at[0]).hypot(p[1] - at[1])))
        .filter(|(_, d)| *d <= tol)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

/// How far from a point a click still means that point, in screen pixels.
pub const CLICK_SNAP_PX: f64 = 14.0;

/// The point a click within `tol` (drawing units) means: the nearest tagged
/// equipment, else the nearest vertex. `points`: id, position, is equipment.
pub fn near_miss<'a>(
    points: impl IntoIterator<Item = (&'a str, [f64; 2], bool)>,
    at: [f64; 2],
    tol: f64,
) -> Option<&'a str> {
    let (equipment, vertices): (Vec<_>, Vec<_>) = points.into_iter().partition(|p| p.2);
    let of =
        |v: Vec<(&'a str, [f64; 2], bool)>| nearest(v.into_iter().map(|p| (p.0, p.1)), at, tol);
    of(equipment).or_else(|| of(vertices))
}

fn at_end(len: usize, i: usize) -> Option<usize> {
    (i < len).then_some(i)
}

// --- Shared runs (`s:<run id>` picks) ---------------------------------

use cablepath_app_dto::picks::{parse_free_pick, parse_run_pick};
use cablepath_app_dto::{SharedRunDto, SnapDto};

/// Points of a shared-run pick in walking order (reversed for `:r`), from
/// the core's polyline. `None` for any other pick or an unknown run.
pub fn run_points(id: &str, runs: &[SharedRunDto]) -> Option<Vec<[f64; 2]>> {
    let (run, reversed) = parse_run_pick(id)?;
    let r = runs.iter().find(|r| r.run_id == run)?;
    if r.points.len() < 2 {
        return None;
    }
    let mut pts = r.points.clone();
    if reversed {
        pts.reverse();
    }
    Some(pts)
}

/// Where a pick sits on the drawing: a snap point, a free point, or for a
/// shared run the end the route continues from.
pub fn locate(id: &str, snaps: &[SnapDto], runs: &[SharedRunDto]) -> Option<[f64; 2]> {
    snaps
        .iter()
        .find(|s| s.id == id)
        .map(|s| s.at)
        .or_else(|| parse_free_pick(id))
        .or_else(|| run_points(id, runs).and_then(|p| p.last().copied()))
}

/// Walk a run backwards when the previous point is nearer its last point
/// than its first (the run then starts where the cable already is).
pub fn reversed_for(prev: Option<[f64; 2]>, points: &[[f64; 2]]) -> bool {
    let (Some(p), Some(a), Some(b)) = (prev, points.first(), points.last()) else {
        return false;
    };
    let d = |q: &[f64; 2]| (q[0] - p[0]).hypot(q[1] - p[1]);
    d(b) < d(a)
}
