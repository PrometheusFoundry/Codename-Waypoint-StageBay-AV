//! Cable schedule and bill of materials: every cable to pull (fiber and trunks first, then each wall's
//! data and power) with its route, length parts and fiber cores, and the parts list that follows from
//! the runs. Port of ledwalltool `Schedules` (MIT, Copyright (c) 2026 Sam Anderson). Text for a human
//! reader is structured (`CableNote`, `BomItem`, `BomNote`): the UI renders it in French or English.

use crate::analysis::Report;
use crate::equipment::{self, EquipmentKind, PlacedEquipment, distro_hex, run_hex};
use crate::geometry::{self, to_um};
use crate::lengths::{self, CableMedium, Estimate};
use crate::{Cell, LedProject, Processor, WiringKind};
use cablepath_domain::Length;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CableNote {
    None,
    /// Ethernet ports carried by one optical output (1-based, inclusive).
    EthernetRange {
        first: u32,
        last: u32,
    },
    BackupFor(String),
    BackfeedFor(String),
    FerLeg {
        chains: usize,
        leg: usize,
    },
    /// First and last circuit of a Socapex multicable, or the only one.
    Circuits {
        first: String,
        last: String,
    },
}

/// One cable to pull: a data or power home run, a backfeed, a fiber or a multicable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CableLine {
    pub wall: String,
    pub run: String,
    pub kind: WiringKind,
    pub medium: CableMedium,
    /// Where the cable starts: a port, converter, OPT output, circuit or Soca position.
    pub from: String,
    /// Where it lands: a panel ("c.r", 1-based), converter or breakout.
    pub to: String,
    pub panels: usize,
    pub start: Option<Cell>,
    pub end: Option<Cell>,
    pub jumpers: usize,
    /// Data: port load in thousandths. Power: circuit milliamps carried by this leg.
    pub load_permille: Option<u64>,
    pub load_milliamps: Option<u64>,
    pub phase: Option<String>,
    pub note: CableNote,
    /// Stable id for length overrides, e.g. "d:2:3" (data, wall 2, run 3).
    pub key: String,
    pub wall_index: Option<usize>,
    pub processor: Option<u32>,
    pub color_hex: Option<&'static str>,
    /// The gear the cable leaves from ("XD 1A", "CVT10 1-1", "Power Distro") and its color.
    pub source: String,
    pub source_color_hex: Option<&'static str>,
    /// Fiber cores (1-based) carrying this cable or the distro trunk it hangs off.
    pub fiber_cores: Vec<u32>,
    /// A stock length from the estimate, or the typed override. `None` when lengths are off or unknown.
    pub length: Option<Length>,
    pub length_estimated: bool,
    /// The parts of the estimate (route, slack, loops) before rounding to stock.
    pub estimate: Option<Estimate>,
    /// The route the estimate follows (gear, across, along, up to the panel). Empty when either end is unknown.
    pub path: Vec<[i64; 3]>,
}

fn cell_label(c: Option<Cell>) -> String {
    c.map_or_else(
        || "\u{2014}".to_string(),
        |c| format!("{}.{}", c.c + 1, c.r + 1),
    )
}

#[allow(clippy::too_many_arguments)]
fn line(
    wall: &str,
    run: String,
    kind: WiringKind,
    medium: CableMedium,
    from: String,
    to: String,
    key: String,
) -> CableLine {
    CableLine {
        wall: wall.to_string(),
        run,
        kind,
        medium,
        from,
        to,
        panels: 0,
        start: None,
        end: None,
        jumpers: 0,
        load_permille: None,
        load_milliamps: None,
        phase: None,
        note: CableNote::None,
        key,
        wall_index: None,
        processor: None,
        color_hex: None,
        source: String::new(),
        source_color_hex: None,
        fiber_cores: Vec::new(),
        length: None,
        length_estimated: false,
        estimate: None,
        path: Vec::new(),
    }
}

fn measure(p: &LedProject, l: &mut CableLine, a: Option<[i64; 3]>, b: Option<[i64; 3]>) {
    if let (Some(a), Some(b)) = (a, b) {
        l.path = lengths::path(a, b).to_vec();
    }
    if !p.settings.cable_lengths {
        return;
    }
    if let Some(o) = p.cable_overrides.get(&l.key) {
        l.length = Some(*o);
        return;
    }
    let (Some(a), Some(b)) = (a, b) else { return };
    let e = lengths::estimate(a, b, &p.settings);
    l.length = Some(lengths::round_up(p, e.total, l.medium));
    l.estimate = Some(e);
    l.length_estimated = true;
}

fn mean(points: &[[i64; 3]]) -> Option<[i64; 3]> {
    let n = points.len() as i64;
    (n > 0).then(|| {
        let mut s = [0i64; 3];
        for p in points {
            for (i, v) in s.iter_mut().enumerate() {
                *v += p[i];
            }
        }
        [0, 1, 2].map(|i| (s[i] + n / 2).div_euclid(n))
    })
}

/// Every cable in the set for the given walls (wall indices), in pull order.
pub fn cables(p: &LedProject, rep: &Report, walls: &[usize]) -> Vec<CableLine> {
    let mut out = Vec::new();
    let geo = geometry::compute(p);
    let placed = equipment::resolve(p, rep);
    let gear: BTreeMap<EquipmentKind, &PlacedEquipment> =
        placed.iter().map(|e| (e.item.kind, e)).collect();
    let panel_point = |wi: usize, c: Option<Cell>| -> Option<[i64; 3]> {
        let (c, g) = (c?, geo.get(wi)?.as_ref()?);
        Some(to_um(g.rear_point(c.c, c.r)))
    };
    // The gear a port's cable leaves from: its converter (fiber), distro, or the processor itself.
    let source = |proc: &Processor, port: u32| -> Option<&PlacedEquipment> {
        if let Some(o) = proc.optical_for_port(port) {
            return gear.get(&EquipmentKind::Converter(proc.id, o)).copied();
        }
        if proc.spec.uses_distros() {
            return gear
                .get(&EquipmentKind::Distro(
                    proc.id,
                    port / proc.spec.ports_per_distributor.max(1),
                ))
                .copied();
        }
        gear.get(&EquipmentKind::Processor(proc.id)).copied()
    };
    let cores = |proc: &Processor, port: u32| -> Vec<u32> {
        if let Some(o) = proc.optical_for_port(port) {
            return vec![2 * o + 1, 2 * o + 2];
        }
        if proc.spec.uses_distros() {
            let d = port / proc.spec.ports_per_distributor.max(1);
            return vec![2 * d + 1, 2 * d + 2];
        }
        Vec::new()
    };

    let proc_ids: BTreeSet<u32> = walls
        .iter()
        .flat_map(|&w| p.walls[w].processor_ids())
        .collect();
    for proc in p.processors.iter().filter(|x| proc_ids.contains(&x.id)) {
        let Some(pr) = rep.processors.get(&proc.id) else {
            continue;
        };
        let spec = &proc.spec;
        let rack = gear.get(&EquipmentKind::Processor(proc.id)).copied();
        if spec.uses_distros() {
            for d in 0..pr.distros_used {
                let dist = gear.get(&EquipmentKind::Distro(proc.id, d)).copied();
                let mut l = line(
                    &proc.name,
                    format!("{}-T{}", proc.number, d + 1),
                    WiringKind::Data,
                    CableMedium::Trunk,
                    proc.name.clone(),
                    format!("{} {}", spec.distributor_name, proc.distro_name(d)),
                    format!("t:{}:{d}", proc.id),
                );
                l.processor = Some(proc.id);
                l.source = proc.name.clone();
                l.source_color_hex = Some(distro_hex(d as usize));
                l.color_hex = l.source_color_hex;
                l.fiber_cores = vec![2 * d + 1, 2 * d + 2];
                measure(p, &mut l, rack.map(|r| r.port()), dist.map(|r| r.port()));
                out.push(l);
            }
        }
        for &o in &pr.optical_used {
            let first = o * spec.ports_per_optical;
            let conv = gear.get(&EquipmentKind::Converter(proc.id, o)).copied();
            let mut l = line(
                &proc.name,
                proc.optical_label(o),
                WiringKind::Data,
                CableMedium::Fiber,
                proc.optical_label(o),
                proc.converter_label(o),
                format!("f:{}:{o}", proc.id),
            );
            l.note = CableNote::EthernetRange {
                first: first + 1,
                last: first + spec.ports_per_optical,
            };
            l.processor = Some(proc.id);
            l.source = proc.name.clone();
            l.color_hex = Some(distro_hex(o as usize));
            l.source_color_hex = l.color_hex;
            l.fiber_cores = vec![2 * o + 1, 2 * o + 2];
            measure(p, &mut l, rack.map(|r| r.port()), conv.map(|r| r.port()));
            let (color, main_label) = (l.color_hex, proc.optical_label(o));
            out.push(l);
            if proc.fiber_backup && o < spec.optical_backups {
                let b = o + spec.optical_ports;
                let mut bl = line(
                    &proc.name,
                    proc.optical_label(b),
                    WiringKind::Data,
                    CableMedium::FiberBackup,
                    proc.optical_label(b),
                    proc.converter_label(o),
                    format!("fb:{}:{o}", proc.id),
                );
                bl.note = CableNote::BackupFor(main_label);
                bl.processor = Some(proc.id);
                bl.source = proc.name.clone();
                bl.color_hex = color;
                bl.source_color_hex = color;
                bl.fiber_cores = vec![2 * b + 1, 2 * b + 2];
                measure(p, &mut bl, rack.map(|r| r.port()), conv.map(|r| r.port()));
                out.push(bl);
            }
        }
    }

    for &wi in walls {
        let w = &p.walls[wi];
        let Some(wr) = rep.walls.get(&wi) else {
            continue;
        };
        for (i, r) in wr.data_runs.iter().enumerate() {
            let proc = p.processor(r.processor);
            let src = proc.and_then(|pr| source(pr, r.port_index));
            let mut l = line(
                &w.name,
                r.label.clone(),
                WiringKind::Data,
                CableMedium::Cat,
                r.converter.clone().unwrap_or_else(|| r.label.clone()),
                cell_label(r.cells.first().copied()),
                format!("d:{wi}:{i}"),
            );
            l.panels = r.cells.len();
            l.start = r.cells.first().copied();
            l.end = r.cells.last().copied();
            l.jumpers = r.cells.len().saturating_sub(1);
            l.load_permille = Some(r.load_permille);
            l.wall_index = Some(wi);
            l.processor = r.processor;
            l.color_hex = Some(run_hex(i, false));
            l.source = src.map(|s| s.title.clone()).unwrap_or_default();
            l.source_color_hex = src.map(|s| s.color_hex);
            l.fiber_cores = proc.map(|pr| cores(pr, r.port_index)).unwrap_or_default();
            measure(
                p,
                &mut l,
                src.map(|s| s.port()),
                panel_point(wi, r.cells.first().copied()),
            );
            let (cat_color, cat_cores) = (l.color_hex, l.fiber_cores.clone());
            out.push(l);
            if let Some(bf) = &r.backfeed_label {
                let avail = proc
                    .and_then(|pr| rep.processors.get(&pr.id))
                    .map_or(0, |x| x.ports_available);
                let bsrc = proc.and_then(|pr| source(pr, r.port_index + avail)).or(src);
                let mut b = line(
                    &w.name,
                    format!("{} BF", r.label),
                    WiringKind::Data,
                    CableMedium::Backfeed,
                    bf.clone(),
                    cell_label(r.cells.last().copied()),
                    format!("b:{wi}:{i}"),
                );
                b.panels = r.cells.len();
                b.start = r.cells.last().copied();
                b.end = r.cells.first().copied();
                b.note = CableNote::BackfeedFor(r.label.clone());
                b.wall_index = Some(wi);
                b.processor = r.processor;
                b.color_hex = cat_color;
                b.source = bsrc.map(|s| s.title.clone()).unwrap_or_default();
                b.source_color_hex = bsrc.map(|s| s.color_hex);
                b.fiber_cores = cat_cores;
                measure(
                    p,
                    &mut b,
                    bsrc.map(|s| s.port()),
                    panel_point(wi, r.cells.last().copied()),
                );
                out.push(b);
            }
        }

        let pd = equipment::power_distro_for(wi, &placed);
        let pd_title = pd.map_or_else(|| "Distro".to_string(), |x| x.title.clone());
        // Socapex breakouts hang where their circuits start.
        let mut breakout: BTreeMap<String, [i64; 3]> = BTreeMap::new();
        if p.settings.socapex {
            let socas: BTreeSet<String> = wr
                .power_runs
                .iter()
                .filter_map(|r| {
                    r.soca
                        .as_ref()
                        .and_then(|s| s.split(" \u{b7} ").next())
                        .map(str::to_string)
                })
                .collect();
            for soca in socas {
                let runs: Vec<_> = wr
                    .power_runs
                    .iter()
                    .filter(|r| {
                        r.soca
                            .as_ref()
                            .is_some_and(|s| s.starts_with(&format!("{soca} ")))
                    })
                    .collect();
                let pts: Vec<[i64; 3]> = runs
                    .iter()
                    .filter_map(|r| {
                        panel_point(wi, r.legs.first().and_then(|l| l.first()).copied())
                    })
                    .collect();
                if let Some(m) = mean(&pts) {
                    breakout.insert(soca.clone(), m);
                }
                let mut l = line(
                    &w.name,
                    soca.clone(),
                    WiringKind::Power,
                    CableMedium::Socapex,
                    pd_title.clone(),
                    format!("{soca} breakout"),
                    format!("s:{wi}:{soca}"),
                );
                if let (Some(f), Some(la)) = (runs.first(), runs.last()) {
                    l.note = CableNote::Circuits {
                        first: f.label.clone(),
                        last: la.label.clone(),
                    };
                }
                l.wall_index = Some(wi);
                l.source = pd_title.clone();
                l.source_color_hex = pd.map(|x| x.color_hex);
                measure(
                    p,
                    &mut l,
                    pd.map(|x| x.port()),
                    breakout.get(&soca).copied(),
                );
                out.push(l);
            }
        }
        for (ci, r) in wr.power_runs.iter().enumerate() {
            let soca = r
                .soca
                .as_ref()
                .and_then(|s| s.split(" \u{b7} ").next())
                .map(str::to_string);
            for (i, leg) in r.legs.iter().enumerate() {
                let mut l = line(
                    &w.name,
                    r.leg_label(i),
                    WiringKind::Power,
                    CableMedium::Power,
                    r.soca.clone().unwrap_or_else(|| r.label.clone()),
                    cell_label(leg.first().copied()),
                    format!("p:{wi}:{ci}:{i}"),
                );
                l.panels = leg.len();
                l.start = leg.first().copied();
                l.end = leg.last().copied();
                l.jumpers = leg.len().saturating_sub(1);
                l.load_milliamps =
                    Some((r.milliamps * leg.len() as u64).div_ceil(r.cells.len().max(1) as u64));
                l.phase = r.phase.clone();
                if r.legs.len() > 1 {
                    l.note = CableNote::FerLeg {
                        chains: r.legs.len(),
                        leg: i + 1,
                    };
                }
                l.wall_index = Some(wi);
                l.color_hex = Some(run_hex(ci, true));
                l.source = soca
                    .as_ref()
                    .map_or_else(|| pd_title.clone(), |s| format!("{s} breakout"));
                l.source_color_hex = pd.map(|x| x.color_hex);
                let from = soca
                    .as_ref()
                    .and_then(|s| breakout.get(s).copied())
                    .or_else(|| pd.map(|x| x.port()));
                measure(p, &mut l, from, panel_point(wi, leg.first().copied()));
                out.push(l);
            }
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BomCategory {
    Led,
    Rigging,
    Processing,
    Data,
    Power,
    Video,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BomItem {
    Panel { mfr: String, name: String },
    Rigging(String),
    Processor(String),
    Distro(String),
    Converter(String),
    TrunkFiber,
    FiberMain,
    FiberBackup,
    CatMain,
    CatBackfeed,
    DataJumper,
    SocapexMulticable,
    SocapexBreakout,
    PowerHomeRun { breaker_amps: u32 },
    Fer(usize),
    PowerJumper,
    VideoOutput,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BomNote {
    None,
    PanelSpec { px_w: u32, px_h: u32, grams: u32 },
    RigWeight { grams_each: u32, grams_total: u64 },
    NoWeight,
    PortToFirstPanel,
    BackupPortToLastPanel,
    Volts(u32),
    FerChains(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BomLine {
    pub category: BomCategory,
    pub item: BomItem,
    pub qty: u64,
    pub spares: u64,
    pub note: BomNote,
}

impl BomLine {
    pub fn total(&self) -> u64 {
        self.qty + self.spares
    }
}

pub fn bom(p: &LedProject, rep: &Report, walls: &[usize], spares_percent: u32) -> Vec<BomLine> {
    let sp = |n: u64| -> u64 {
        if n == 0 {
            0
        } else {
            (n * u64::from(spares_percent)).div_ceil(100)
        }
    };
    let mut lines = Vec::new();
    let mut by_type: BTreeMap<usize, u64> = BTreeMap::new();
    for &w in walls {
        let wall = &p.walls[w];
        if p.panel_types.get(wall.panel_type).is_some() {
            *by_type.entry(wall.panel_type).or_default() += u64::from(wall.panel_count());
        }
    }
    for (t, n) in &by_type {
        let s = &p.panel_types[*t];
        lines.push(BomLine {
            category: BomCategory::Led,
            item: BomItem::Panel {
                mfr: s.mfr.clone(),
                name: s.name.clone(),
            },
            qty: *n,
            spares: sp(*n),
            note: BomNote::PanelSpec {
                px_w: s.px_w,
                px_h: s.px_h,
                grams: s.grams,
            },
        });
    }
    let mut rig: Vec<(String, u32, u64)> = Vec::new();
    for &w in walls {
        for it in &p.walls[w].rig {
            let q = u64::from(it.quantity(&p.walls[w]));
            if it.name.trim().is_empty() || q == 0 {
                continue;
            }
            if let Some(r) = rig.iter_mut().find(|r| r.0 == it.name && r.1 == it.grams) {
                r.2 += q;
            } else {
                rig.push((it.name.clone(), it.grams, q));
            }
        }
    }
    for (name, g, q) in rig {
        lines.push(BomLine {
            category: BomCategory::Rigging,
            item: BomItem::Rigging(name),
            qty: q,
            spares: 0,
            note: if g > 0 {
                BomNote::RigWeight {
                    grams_each: g,
                    grams_total: u64::from(g) * q,
                }
            } else {
                BomNote::NoWeight
            },
        });
    }
    let proc_ids: BTreeSet<u32> = walls
        .iter()
        .flat_map(|&w| p.walls[w].processor_ids())
        .collect();
    let (mut models, mut distros, mut converters): (
        BTreeMap<String, u64>,
        BTreeMap<String, u64>,
        BTreeMap<String, u64>,
    ) = Default::default();
    for pr in p.processors.iter().filter(|x| proc_ids.contains(&x.id)) {
        let title = if pr.spec.vendor.is_empty() {
            pr.spec.name.clone()
        } else {
            format!("{} {}", pr.spec.vendor, pr.spec.name)
        };
        *models.entry(title).or_default() += 1;
        let Some(r) = rep.processors.get(&pr.id) else {
            continue;
        };
        if pr.spec.uses_distros() {
            let n = if pr.spec.distributor_name.is_empty() {
                "Distribution unit".to_string()
            } else {
                pr.spec.distributor_name.clone()
            };
            *distros.entry(n).or_default() += u64::from(r.distros_used);
        }
        if !r.optical_used.is_empty() {
            let n = if pr.spec.converter_name.is_empty() {
                "Fiber converter".to_string()
            } else {
                pr.spec.converter_name.clone()
            };
            *converters.entry(n).or_default() += r.optical_used.len() as u64;
        }
    }
    for (m, n) in models {
        lines.push(BomLine {
            category: BomCategory::Processing,
            item: BomItem::Processor(m),
            qty: n,
            spares: 0,
            note: BomNote::None,
        });
    }
    for (d, n) in distros.into_iter().filter(|(_, n)| *n > 0) {
        lines.push(BomLine {
            category: BomCategory::Processing,
            item: BomItem::Distro(d),
            qty: n,
            spares: 0,
            note: BomNote::None,
        });
    }
    for (c, n) in converters {
        lines.push(BomLine {
            category: BomCategory::Processing,
            item: BomItem::Converter(c),
            qty: n,
            spares: 0,
            note: BomNote::None,
        });
    }

    let cab = cables(p, rep, walls);
    let count = |m: CableMedium| cab.iter().filter(|c| c.medium == m).count() as u64;
    let data_runs: Vec<_> = walls
        .iter()
        .filter_map(|w| rep.walls.get(w))
        .flat_map(|w| w.data_runs.iter())
        .collect();
    let power_runs: Vec<_> = walls
        .iter()
        .filter_map(|w| rep.walls.get(w))
        .flat_map(|w| w.power_runs.iter())
        .collect();
    let d_j: u64 = data_runs
        .iter()
        .map(|r| r.cells.len().saturating_sub(1) as u64)
        .sum();
    let p_j: u64 = power_runs
        .iter()
        .flat_map(|r| r.legs.iter())
        .map(|l| l.len().saturating_sub(1) as u64)
        .sum();
    let mut push = |category, item, qty: u64, spares: u64, note| {
        lines.push(BomLine {
            category,
            item,
            qty,
            spares,
            note,
        })
    };
    if count(CableMedium::Trunk) > 0 {
        push(
            BomCategory::Data,
            BomItem::TrunkFiber,
            count(CableMedium::Trunk),
            0,
            BomNote::None,
        );
    }
    if count(CableMedium::Fiber) > 0 {
        push(
            BomCategory::Data,
            BomItem::FiberMain,
            count(CableMedium::Fiber),
            sp(count(CableMedium::Fiber)),
            BomNote::None,
        );
    }
    if count(CableMedium::FiberBackup) > 0 {
        push(
            BomCategory::Data,
            BomItem::FiberBackup,
            count(CableMedium::FiberBackup),
            sp(count(CableMedium::FiberBackup)),
            BomNote::None,
        );
    }
    push(
        BomCategory::Data,
        BomItem::CatMain,
        count(CableMedium::Cat),
        sp(count(CableMedium::Cat)),
        BomNote::PortToFirstPanel,
    );
    if count(CableMedium::Backfeed) > 0 {
        push(
            BomCategory::Data,
            BomItem::CatBackfeed,
            count(CableMedium::Backfeed),
            sp(count(CableMedium::Backfeed)),
            BomNote::BackupPortToLastPanel,
        );
    }
    push(
        BomCategory::Data,
        BomItem::DataJumper,
        d_j,
        sp(d_j),
        BomNote::None,
    );
    let socas = count(CableMedium::Socapex);
    if socas > 0 {
        push(
            BomCategory::Power,
            BomItem::SocapexMulticable,
            socas,
            sp(socas),
            BomNote::Volts(p.settings.volts),
        );
        push(
            BomCategory::Power,
            BomItem::SocapexBreakout,
            socas,
            sp(socas),
            BomNote::None,
        );
    } else {
        let n = power_runs.len() as u64;
        push(
            BomCategory::Power,
            BomItem::PowerHomeRun {
                breaker_amps: p.settings.breaker_amps,
            },
            n,
            sp(n),
            BomNote::Volts(p.settings.volts),
        );
    }
    for n in 2..=4usize {
        let fers = power_runs.iter().filter(|r| r.legs.len() == n).count() as u64;
        if fers > 0 {
            push(
                BomCategory::Power,
                BomItem::Fer(n),
                fers,
                sp(fers),
                BomNote::FerChains(n),
            );
        }
    }
    push(
        BomCategory::Power,
        BomItem::PowerJumper,
        p_j,
        sp(p_j),
        BomNote::None,
    );
    let outputs: BTreeSet<(u32, usize)> = p
        .processors
        .iter()
        .filter(|x| proc_ids.contains(&x.id))
        .filter_map(|x| x.source.map(|s| (s, x.source_output)))
        .collect();
    if !outputs.is_empty() {
        push(
            BomCategory::Video,
            BomItem::VideoOutput,
            outputs.len() as u64,
            0,
            BomNote::None,
        );
    }
    lines
}

/// A fixed example cable for designing labels without a project (data run 1A-3 on "Main Wall").
pub fn sample_line() -> CableLine {
    let mut l = line(
        "Main Wall",
        "1A-3".into(),
        WiringKind::Data,
        CableMedium::Cat,
        "1A-3".into(),
        "5.8".into(),
        "sample".into(),
    );
    l.panels = 14;
    l.jumpers = 13;
    l.load_permille = Some(920);
    l.source = "XD 1A".into();
    l.color_hex = Some(run_hex(2, false));
    l.source_color_hex = Some(distro_hex(0));
    l.fiber_cores = vec![1, 2];
    l
}
