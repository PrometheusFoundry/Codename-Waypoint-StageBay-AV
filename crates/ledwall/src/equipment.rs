//! Processors, distros, fiber converters and power distros placed in the set (micrometres, same frame
//! as the walls: Y up, walls face +Z). Only gear the user has moved is stored; everything else in use
//! gets a default position behind the wall it feeds, so a set always has somewhere to measure cables
//! from. Port of ledwalltool `Equipment` (MIT, Copyright (c) 2026 Sam Anderson).

use crate::analysis::Report;
use crate::geometry::{self, Frame, WallGeometry, from_um, to_um};
use crate::{LedProject, Wall};
use std::collections::BTreeMap;

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EquipmentKind {
    Processor(u32),
    /// Distribution unit `index` (0 = A) of a processor.
    Distro(u32, u32),
    /// Fiber converter fed by optical output `index` of a processor.
    Converter(u32, u32),
    PowerDistro,
    Other,
}

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Equipment {
    pub kind: EquipmentKind,
    /// Used for power distros and other gear; processor gear takes its names from the processor.
    pub name: String,
    pub position: [i64; 3],
    pub yaw_mdeg: i32,
    /// Power distro: walls it feeds. Empty = every wall no other power distro claims.
    pub walls: Vec<usize>,
}

/// An item in the set, stored or defaulted, with what it needs to be drawn and measured.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlacedEquipment {
    pub item: Equipment,
    /// `false` = a default position the user has not moved yet.
    pub placed: bool,
    pub title: String,
    pub subtitle: String,
    /// Box size in micrometres (w, h, d).
    pub size: [i64; 3],
    pub color_hex: &'static str,
}

impl PlacedEquipment {
    /// Where cables leave: the middle of the box's top at its position.
    pub fn port(&self) -> [i64; 3] {
        [
            self.item.position[0],
            self.item.position[1] + self.size[1],
            self.item.position[2],
        ]
    }
}

pub const DISTRO_COLORS: [&str; 8] = [
    "7BD389", "FF6B6B", "FFE066", "8EC5FF", "FFA94D", "C77DFF", "63E6BE", "F783AC",
];
pub const PROCESSOR_COLOR: &str = "B0B7C3";
pub const CONVERTER_COLOR: &str = "74C0FC";
pub const POWER_COLOR: &str = "FF922B";

/// Run and circuit colors, shared by the map, drawings, 3D view and labels. Power circuits are offset so
/// the two layers do not share colors.
pub const RUN_COLORS: [&str; 20] = [
    "FF5A5F", "FFB400", "3EC300", "00A8E8", "B07CFF", "FF7AC6", "00D2B4", "FF8C42", "7BDFF2",
    "C3F73A", "F25F5C", "FFE066", "70C1B3", "9B5DE5", "F15BB5", "00BBF9", "FEE440", "00F5D4",
    "E76F51", "8ECAE6",
];

pub fn distro_hex(i: usize) -> &'static str {
    DISTRO_COLORS[i % DISTRO_COLORS.len()]
}

pub fn run_hex(i: usize, power: bool) -> &'static str {
    RUN_COLORS[(i + if power { 3 } else { 0 }) % RUN_COLORS.len()]
}

const RACK: [i64; 3] = [480_000, 180_000, 500_000];
const DISTRO: [i64; 3] = [480_000, 90_000, 350_000];
const CONVERTER: [i64; 3] = [240_000, 50_000, 180_000];
const POWER: [i64; 3] = [600_000, 550_000, 450_000];

/// Rear-bottom point of a wall at column `c` (fractional), `back` metres behind it, on the floor.
fn behind(g: &WallGeometry, col: f64, back: f64) -> ([i64; 3], i32) {
    let n = g.col_frames.len() - 1;
    let ci = (col.floor().max(0.0) as usize).min(n);
    let f: &Frame = &g.col_frames[ci];
    let local = [(col - ci as f64) * g.size.w, 0.0, -g.size.d - back];
    let mut p = f.apply(local);
    p[1] = 0.0;
    let x = f.apply([1.0, 0.0, 0.0]);
    let o = f.origin();
    let (dx, dz) = (x[0] - o[0], x[2] - o[2]);
    let yaw = (-dz).atan2(dx) * 180.0 / std::f64::consts::PI;
    (to_um(p), (yaw * 1000.0).round() as i32)
}

/// Every piece of gear in use: stored positions first, then defaults for anything not placed yet.
pub fn resolve(p: &LedProject, rep: &Report) -> Vec<PlacedEquipment> {
    let geo = geometry::compute(p);
    let mut out = Vec::new();
    let stored: BTreeMap<EquipmentKind, &Equipment> = p
        .equipment
        .iter()
        .filter(|e| !matches!(e.kind, EquipmentKind::PowerDistro | EquipmentKind::Other))
        .map(|e| (e.kind, e))
        .collect();

    // Set bounds on the floor, for gear that is not tied to one wall.
    let (mut min_x, mut max_x, mut back_z) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY);
    for g in geo.iter().flatten() {
        for f in &g.col_frames {
            min_x = min_x.min(f.t[0]);
            max_x = max_x.max(f.t[0]);
            back_z = back_z.min(f.t[2]);
        }
    }
    if min_x > max_x {
        (min_x, max_x, back_z) = (-4.0, 4.0, 0.0);
    }
    let center_x = (min_x + max_x) / 2.0;

    // First panel column (fractional) of every run on a processor's ports.
    let run_starts = |proc_id: u32, ports: &dyn Fn(u32) -> bool| -> Vec<(usize, f64)> {
        let mut out = Vec::new();
        for wi in 0..p.walls.len() {
            let Some(wr) = rep.walls.get(&wi) else {
                continue;
            };
            for r in wr
                .data_runs
                .iter()
                .filter(|r| r.processor == Some(proc_id) && ports(r.port_index))
            {
                if let Some(c) = r.cells.first() {
                    out.push((wi, f64::from(c.c) + 0.5));
                }
            }
        }
        out
    };
    let near = |starts: &[(usize, f64)], back: f64, spread: u32| -> ([i64; 3], i32) {
        // The wall with the most runs (lowest index on a tie), at the middle of their start columns.
        let mut best: Option<(usize, usize)> = None;
        for &(w, _) in starts {
            let n = starts.iter().filter(|s| s.0 == w).count();
            if best.is_none_or(|(bw, bn)| n > bn || (n == bn && w < bw)) {
                best = Some((w, n));
            }
        }
        let Some((wid, _)) = best else {
            return (
                to_um([center_x + f64::from(spread) * 0.7, 0.0, back_z - back - 1.0]),
                0,
            );
        };
        let Some(g) = geo.get(wid).and_then(|g| g.as_ref()) else {
            return (
                to_um([center_x + f64::from(spread) * 0.7, 0.0, back_z - back - 1.0]),
                0,
            );
        };
        let list: Vec<f64> = starts.iter().filter(|s| s.0 == wid).map(|s| s.1).collect();
        let col = list.iter().sum::<f64>() / list.len() as f64;
        let (pt, yaw) = behind(g, col, back + f64::from(spread % 2) * 0.5);
        ([pt[0], 0, pt[2]], yaw)
    };

    for (pi, proc) in p.processors.iter().enumerate() {
        let Some(pr) = rep.processors.get(&proc.id) else {
            continue;
        };
        if pr.walls.is_empty() {
            continue;
        }
        let spec = &proc.spec;
        let kind = EquipmentKind::Processor(proc.id);
        let default = Equipment {
            kind,
            name: String::new(),
            position: to_um([
                center_x - (p.processors.len() as f64 - 1.0) * 0.6 + pi as f64 * 1.2,
                0.0,
                back_z - 5.0,
            ]),
            yaw_mdeg: 0,
            walls: Vec::new(),
        };
        out.push(PlacedEquipment {
            item: stored.get(&kind).map_or(default, |e| (*e).clone()),
            placed: stored.contains_key(&kind),
            title: proc.name.clone(),
            subtitle: if spec.vendor.is_empty() {
                spec.name.clone()
            } else {
                format!("{} {}", spec.vendor, spec.name)
            },
            size: RACK,
            color_hex: PROCESSOR_COLOR,
        });
        if spec.uses_distros() {
            for d in 0..pr.distros_used {
                let k = EquipmentKind::Distro(proc.id, d);
                let ppd = spec.ports_per_distributor.max(1);
                let backup = proc.backup;
                let avail = pr.ports_available;
                let starts = run_starts(proc.id, &|port| {
                    port / ppd == d || (backup && port >= avail && (port - avail) / ppd == d)
                });
                let (pos, yaw) = near(&starts, 1.0, d);
                let default = Equipment {
                    kind: k,
                    name: String::new(),
                    position: pos,
                    yaw_mdeg: yaw,
                    walls: Vec::new(),
                };
                let name = if spec.distributor_name.is_empty() {
                    "Distro"
                } else {
                    &spec.distributor_name
                };
                out.push(PlacedEquipment {
                    item: stored.get(&k).map_or(default, |e| (*e).clone()),
                    placed: stored.contains_key(&k),
                    title: format!("{name} {}", proc.distro_name(d)),
                    subtitle: proc.name.clone(),
                    size: DISTRO,
                    color_hex: distro_hex(d as usize),
                });
            }
        }
        for &o in &pr.optical_used {
            let k = EquipmentKind::Converter(proc.id, o);
            let per = spec.ports_per_optical.max(1);
            let starts = run_starts(proc.id, &|port| port / per == o);
            let (pos, yaw) = near(&starts, 1.0, o);
            let default = Equipment {
                kind: k,
                name: String::new(),
                position: pos,
                yaw_mdeg: yaw,
                walls: Vec::new(),
            };
            out.push(PlacedEquipment {
                item: stored.get(&k).map_or(default, |e| (*e).clone()),
                placed: stored.contains_key(&k),
                title: proc.converter_label(o),
                subtitle: proc.name.clone(),
                size: CONVERTER,
                color_hex: distro_hex(o as usize),
            });
        }
    }

    let powers: Vec<&Equipment> = p
        .equipment
        .iter()
        .filter(|e| e.kind == EquipmentKind::PowerDistro)
        .collect();
    if powers.is_empty() && !p.walls.is_empty() {
        out.push(PlacedEquipment {
            item: Equipment {
                kind: EquipmentKind::PowerDistro,
                name: "Power Distro".into(),
                position: to_um([max_x + 1.5, 0.0, back_z - 2.0]),
                yaw_mdeg: 0,
                walls: Vec::new(),
            },
            placed: false,
            title: "Power Distro".into(),
            subtitle: String::new(),
            size: POWER,
            color_hex: POWER_COLOR,
        });
    }
    for e in powers {
        out.push(PlacedEquipment {
            item: e.clone(),
            placed: true,
            title: if e.name.is_empty() {
                "Power Distro".into()
            } else {
                e.name.clone()
            },
            subtitle: e
                .walls
                .iter()
                .filter_map(|w| p.walls.get(*w).map(|w: &Wall| w.name.clone()))
                .collect::<Vec<_>>()
                .join(", "),
            size: POWER,
            color_hex: POWER_COLOR,
        });
    }
    for e in p
        .equipment
        .iter()
        .filter(|e| e.kind == EquipmentKind::Other)
    {
        out.push(PlacedEquipment {
            item: e.clone(),
            placed: true,
            title: if e.name.is_empty() {
                "Equipment".into()
            } else {
                e.name.clone()
            },
            subtitle: String::new(),
            size: RACK,
            color_hex: "868E96",
        });
    }
    let _ = from_um;
    out
}

/// The power distro feeding a wall: one that lists it, else one that lists no walls, else the first.
pub fn power_distro_for(wall: usize, placed: &[PlacedEquipment]) -> Option<&PlacedEquipment> {
    let pds: Vec<&PlacedEquipment> = placed
        .iter()
        .filter(|e| e.item.kind == EquipmentKind::PowerDistro)
        .collect();
    pds.iter()
        .find(|e| e.item.walls.contains(&wall))
        .or_else(|| pds.iter().find(|e| e.item.walls.is_empty()))
        .or_else(|| pds.first())
        .copied()
}

impl LedProject {
    /// Stores a position for a piece of gear (creating the entry the first time a default item is moved).
    pub fn place(&mut self, kind: EquipmentKind, position: [i64; 3], yaw_mdeg: i32) {
        let found = self.equipment.iter_mut().find(|e| {
            e.kind == kind && !matches!(kind, EquipmentKind::PowerDistro | EquipmentKind::Other)
        });
        if let Some(e) = found {
            e.position = position;
            e.yaw_mdeg = yaw_mdeg;
            return;
        }
        self.equipment.push(Equipment {
            kind,
            name: if kind == EquipmentKind::PowerDistro {
                "Power Distro".into()
            } else {
                String::new()
            },
            position,
            yaw_mdeg,
            walls: Vec::new(),
        });
    }
}
