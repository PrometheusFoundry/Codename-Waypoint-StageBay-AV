//! Takeoff grouping (spec §10): the cable list split by one value, with
//! totals computed by the core for each group's cables only. Pure: the UI
//! shows these groups and never adds lengths itself.

use cablepath_app_dto::{RouteSummary, TakeoffGroupDto};
use cablepath_domain::{CalculationResult, summarize};

/// What a takeoff can be grouped by, as sent in [`TakeoffGroupDto::by`].
pub const GROUP_BY: [&str; 5] = ["type", "from", "to", "status", "department"];

/// Status keys, in the order their groups are listed (problems first).
pub const STATUS_UNRESOLVED: &str = "unresolved";
pub const STATUS_UNTRACED: &str = "untraced";
pub const STATUS_RESOLVED: &str = "resolved";

fn status(r: &RouteSummary, c: &CalculationResult) -> &'static str {
    if !r.traced {
        STATUS_UNTRACED
    } else if c.is_resolved() {
        STATUS_RESOLVED
    } else {
        STATUS_UNRESOLVED
    }
}

fn value(by: &str, r: &RouteSummary, c: &CalculationResult) -> Option<String> {
    let text = |v: &Option<String>| {
        v.as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    match by {
        "type" => text(&r.cable_type),
        "from" => text(&r.from),
        "to" => text(&r.to),
        "department" => text(&r.department),
        _ => Some(status(r, c).to_string()),
    }
}

/// Every grouping of the cable list (`routes` and `core` in list order, same
/// length). Each line is in exactly one group per grouping. Groups of a
/// value come in order of first appearance in the list, lines without a
/// value last; status groups are always unresolved, untraced, resolved
/// (empty ones left out). Ids keep list order inside a group.
pub fn takeoff_groups(routes: &[RouteSummary], core: &[CalculationResult]) -> Vec<TakeoffGroupDto> {
    let mut out = Vec::new();
    for by in GROUP_BY {
        let mut keys: Vec<Option<String>> = Vec::new();
        let mut members: Vec<Vec<usize>> = Vec::new();
        for (i, (r, c)) in routes.iter().zip(core).enumerate() {
            let k = value(by, r, c);
            match keys.iter().position(|x| *x == k) {
                Some(g) => members[g].push(i),
                None => {
                    keys.push(k);
                    members.push(vec![i]);
                }
            }
        }
        let mut order: Vec<usize> = (0..keys.len()).collect();
        if by == "status" {
            let rank = |k: &Option<String>| match k.as_deref() {
                Some(STATUS_UNRESOLVED) => 0,
                Some(STATUS_UNTRACED) => 1,
                _ => 2,
            };
            order.sort_by_key(|&g| rank(&keys[g]));
        } else {
            // Stable: first appearance, the line without a value last.
            order.sort_by_key(|&g| keys[g].is_none());
        }
        for g in order {
            let picked: Vec<CalculationResult> =
                members[g].iter().map(|&i| core[i].clone()).collect();
            out.push(TakeoffGroupDto {
                by: by.to_string(),
                key: keys[g].clone(),
                route_ids: members[g]
                    .iter()
                    .map(|&i| routes[i].route_id.clone())
                    .collect(),
                summary: (&summarize(&picked)).into(),
            });
        }
    }
    out
}
