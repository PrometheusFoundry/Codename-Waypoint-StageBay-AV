//! Estimated cable lengths: an orthogonal route between two points (across, along, then up), plus slack
//! and a service loop at each end, rounded up to a stock length. Port of ledwalltool `CableLengths`
//! (MIT, Copyright (c) 2026 Sam Anderson) on integer micrometres. Every result keeps its parts so the
//! number can be explained: route, slack, loops, estimate, stock rounding, or a typed override.

use crate::{LedProject, Settings, UnitSystem};
use cablepath_domain::Length;

pub const FOOT_UM: i64 = 304_800;
pub const METRE_UM: i64 = 1_000_000;

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CableMedium {
    Cat,
    Backfeed,
    Fiber,
    FiberBackup,
    Trunk,
    Power,
    Socapex,
}

impl CableMedium {
    pub const ALL: [CableMedium; 7] = [
        Self::Cat,
        Self::Backfeed,
        Self::Fiber,
        Self::FiberBackup,
        Self::Trunk,
        Self::Power,
        Self::Socapex,
    ];
}

/// Default stock lengths in feet (imperial) or metres (metric).
pub fn default_stock_units(m: CableMedium, u: UnitSystem) -> &'static [i64] {
    use CableMedium::*;
    match (m, u) {
        (Cat | Backfeed, UnitSystem::Imperial) => {
            &[3, 5, 10, 15, 25, 50, 75, 100, 150, 200, 250, 300]
        }
        (Fiber | FiberBackup | Trunk, UnitSystem::Imperial) => &[50, 100, 150, 250, 300, 500, 1000],
        (Power, UnitSystem::Imperial) => &[5, 10, 15, 25, 50, 75, 100],
        (Socapex, UnitSystem::Imperial) => &[25, 50, 75, 100, 150, 200],
        (Cat | Backfeed, UnitSystem::Metric) => &[1, 2, 3, 5, 10, 15, 20, 30, 50, 75, 100],
        (Fiber | FiberBackup | Trunk, UnitSystem::Metric) => &[15, 30, 50, 75, 100, 150, 300],
        (Power, UnitSystem::Metric) => &[2, 3, 5, 10, 15, 20, 30],
        (Socapex, UnitSystem::Metric) => &[10, 15, 20, 30, 50],
    }
}

/// One display unit in micrometres.
pub fn unit_um(u: UnitSystem) -> i64 {
    if u == UnitSystem::Metric {
        METRE_UM
    } else {
        FOOT_UM
    }
}

/// Stock lengths for a medium: the project's custom list when it has one, else the defaults.
pub fn stock(project: &LedProject, m: CableMedium) -> Vec<Length> {
    let mut custom: Vec<Length> = project
        .cable_stock
        .get(&m)
        .map(|v| v.iter().copied().filter(|l| l.um() > 0).collect())
        .unwrap_or_default();
    custom.sort();
    if !custom.is_empty() {
        return custom;
    }
    let unit = unit_um(project.settings.units);
    default_stock_units(m, project.settings.units)
        .iter()
        .map(|n| Length::from_um(n * unit))
        .collect()
}

/// Straight-line orthogonal route length: |dx| + |dz| + |dy|, in micrometres.
pub fn route(a: [i64; 3], b: [i64; 3]) -> Length {
    Length::from_um((a[0] - b[0]).abs() + (a[2] - b[2]).abs() + (a[1] - b[1]).abs())
}

/// The route `route` measures: across (X), along (Z), then up or down to the target.
pub fn path(a: [i64; 3], b: [i64; 3]) -> [[i64; 3]; 4] {
    [a, [b[0], a[1], a[2]], [b[0], a[1], b[2]], b]
}

/// How an estimate was built, so it can be shown and checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Estimate {
    pub route: Length,
    /// Slack on the route, rounded up to a whole micrometre.
    pub slack: Length,
    /// Two service loops (one per end).
    pub loops: Length,
    pub total: Length,
}

pub fn estimate(a: [i64; 3], b: [i64; 3], s: &Settings) -> Estimate {
    let r = route(a, b).um();
    let slack = (r * i64::from(s.cable_slack_percent) + 99) / 100;
    let loops = 2 * s.cable_service_loop.um();
    Estimate {
        route: Length::from_um(r),
        slack: Length::from_um(slack),
        loops: Length::from_um(loops),
        total: Length::from_um(r + slack + loops),
    }
}

/// Rounds up to the next stock length; past the longest, up to the next multiple of 5 units (ft or m).
pub fn round_up(project: &LedProject, total: Length, m: CableMedium) -> Length {
    let t = total.um();
    if let Some(len) = stock(project, m).into_iter().find(|l| l.um() >= t) {
        return len;
    }
    let step = 5 * unit_um(project.settings.units);
    Length::from_um((t + step - 1) / step * step)
}
