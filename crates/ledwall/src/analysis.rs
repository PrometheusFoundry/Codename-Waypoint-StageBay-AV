//! Capacity analysis: per-wall resolution, size, weight and power, data and
//! power runs, port allocation per processor, and the checks that go with
//! them. Findings carry structured data, never prose: the UI renders them in
//! French or English so no sentence is stored in the core.

use crate::routing;
use crate::{Cell, LedProject, PanelSpec, Processor, Run, Wall, WiringKind};
use cablepath_domain::Length;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Info,
    Warning,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FindingKind {
    /// The wall's panel type does not exist.
    NoPanelType,
    /// One panel holds more pixels than a port carries.
    PanelExceedsPort,
    /// Run `run` (0-based) has `count` panels, `max` allowed.
    RunTooLong {
        run: usize,
        count: usize,
        max: usize,
    },
    /// `count` enabled panels belong to no run.
    Unconnected {
        count: usize,
    },
    /// `count` panels belong to more than one run.
    Duplicated {
        count: usize,
    },
    /// A fered power leg is longer than the panel's power-link limit.
    PowerLegTooLong {
        count: usize,
        max: u32,
    },
    NotAssigned,
    PortOverCapacity {
        port: String,
        pixels: u64,
        capacity: u64,
    },
    PortShared {
        port: String,
        runs: usize,
    },
    /// More ports in use than currently available; `add_distro` names the next distro when that fixes it.
    NeedsMorePorts {
        needed: u32,
        available: u32,
        add_distro: Option<String>,
    },
    ExceedsModelPorts {
        needed: u32,
        max: u32,
    },
    PixelLoad {
        used: u64,
        max: u64,
    },
    InputExceedsModel {
        w: u32,
        h: u32,
        max_w: u32,
        max_h: u32,
    },
    CanvasOutside {
        w: u64,
        h: u64,
        x: i64,
        y: i64,
        input_w: u32,
        input_h: u32,
    },
    /// Two walls share canvas pixels (mirrored content).
    CanvasOverlap {
        other_wall: usize,
    },
    CircuitOverload {
        label: String,
        milliamps: u64,
        limit_milliamps: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub level: Level,
    pub kind: FindingKind,
    pub wall: Option<usize>,
    pub processor: Option<u32>,
    pub wiring: Option<WiringKind>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataRun {
    pub cells: Vec<Cell>,
    pub explicit_port: Option<u32>,
    pub pixels: u64,
    pub processor: Option<u32>,
    pub port_index: u32,
    pub label: String,
    /// Port load in thousandths of the port capacity (1000 = full).
    pub load_permille: u64,
    /// Port the end of this run loops back to when the processor runs redundant, e.g. "1B-3".
    pub backfeed_label: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PowerRun {
    /// Every panel on the circuit, leg by leg.
    pub cells: Vec<Cell>,
    /// The chains fed from this circuit: one, or two to four through a fer.
    pub legs: Vec<Vec<Cell>>,
    pub watts: u64,
    /// Rounded up, so a limit is never passed by rounding.
    pub milliamps: u64,
    pub label: String,
    pub phase: Option<String>,
    /// Socapex position, e.g. "IR-S1 · 4".
    pub soca: Option<String>,
}

impl PowerRun {
    /// "IR-C3a", "IR-C3b" for legs of a fer; the circuit label when there is one leg.
    pub fn leg_label(&self, i: usize) -> String {
        if self.legs.len() > 1 {
            format!("{}{}", self.label, char::from(b'a' + (i % 26) as u8))
        } else {
            self.label.clone()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WallReport {
    pub spec: PanelSpec,
    pub panel_count: u32,
    pub pixels: u64,
    pub res_w: u64,
    pub res_h: u64,
    pub width: Length,
    pub height: Length,
    pub grams: u64,
    pub w_max: u64,
    pub w_avg: u64,
    pub data_cap: usize,
    pub power_cap: usize,
    pub fer: u32,
    pub leg_cap: usize,
    pub data_runs: Vec<DataRun>,
    pub power_runs: Vec<PowerRun>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PortLoad {
    pub pixels: u64,
    pub panels: usize,
    /// (wall index, 0-based run index)
    pub runs: Vec<(usize, usize)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CanvasSlot {
    pub wall: usize,
    pub x: i64,
    pub y: i64,
    pub w: u64,
    pub h: u64,
    pub pixels: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcessorReport {
    pub port_capacity: u64,
    pub basis: CapacityBasis,
    pub ports: BTreeMap<u32, PortLoad>,
    pub ports_needed: u32,
    pub ports_available: u32,
    pub hard_max: u32,
    pub distros_needed: u32,
    pub distros_used: u32,
    pub pixels_used: u64,
    pub walls: Vec<usize>,
    pub slots: Vec<CanvasSlot>,
    pub canvas_used_w: i64,
    pub canvas_used_h: i64,
}

/// What set a processor's per-port capacity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapacityBasis {
    /// No processor assigned: 650,000 px/port at 60 Hz.
    NoProcessor,
    /// Index into the processor spec's mode overrides; used as-is.
    ModeOverride(usize),
    ProcessorOverride,
    SpecDefault,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Totals {
    pub panels: u64,
    pub pixels: u64,
    pub grams: u64,
    pub w_max: u64,
    pub w_avg: u64,
    pub circuits: u64,
    pub data_runs: u64,
    /// Load per phase line in milliamps (L1, L2, L3).
    pub line_milliamps: BTreeMap<String, u64>,
}

impl Default for Totals {
    fn default() -> Self {
        let line_milliamps = ["L1", "L2", "L3"]
            .iter()
            .map(|l| ((*l).to_string(), 0))
            .collect();
        Totals {
            panels: 0,
            pixels: 0,
            grams: 0,
            w_max: 0,
            w_avg: 0,
            circuits: 0,
            data_runs: 0,
            line_milliamps,
        }
    }
}

impl Totals {
    /// Heat of the average load, in whole BTU/h (3.412 BTU/h per W), rounded up.
    pub fn btu_per_hour(&self) -> u64 {
        (self.w_avg * 3412).div_ceil(1000)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Keyed by wall index in the project.
    pub walls: BTreeMap<usize, WallReport>,
    /// Keyed by processor id.
    pub processors: BTreeMap<u32, ProcessorReport>,
    pub findings: Vec<Finding>,
    pub totals: Totals,
}

impl Report {
    pub fn error_count(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| f.level == Level::Error)
            .count()
    }
    pub fn warning_count(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| f.level == Level::Warning)
            .count()
    }
    pub fn worst_level_wall(&self, wall: usize) -> Option<Level> {
        self.findings
            .iter()
            .filter(|f| f.wall == Some(wall))
            .map(|f| f.level)
            .max()
    }
}

/// Pixels per port and what set it. A matching per-mode override is used as-is;
/// otherwise the base figure is scaled for frame rate (and halved above 8-bit
/// where the model does).
pub fn port_capacity_rule(project: &LedProject, proc: Option<&Processor>) -> (u64, CapacityBasis) {
    let s = &project.settings;
    let fps = u64::from(s.frame_rate_mhz.max(1));
    let Some(proc) = proc else {
        return (650_000 * 60_000 / fps, CapacityBasis::NoProcessor);
    };
    if proc.port_pixels_override == 0
        && let Some((i, m)) = proc
            .spec
            .mode_overrides
            .iter()
            .enumerate()
            .find(|(_, m)| m.matches(s.frame_rate_mhz, s.bit_depth, &proc.receiving_card))
    {
        return (m.port_pixels, CapacityBasis::ModeOverride(i));
    }
    let (base, basis) = if proc.port_pixels_override > 0 {
        (proc.port_pixels_override, CapacityBasis::ProcessorOverride)
    } else {
        (proc.spec.port_pixels, CapacityBasis::SpecDefault)
    };
    let mut px = base * 60_000 / fps;
    if proc.spec.half_above_8bit && s.bit_depth > 8 {
        px /= 2;
    }
    (px, basis)
}

pub fn port_capacity(project: &LedProject, proc: Option<&Processor>) -> u64 {
    port_capacity_rule(project, proc).0
}

/// Panels one circuit can carry. `chain = false` ignores the power-link limit
/// (for fered circuits, where the limit applies to each leg instead).
pub fn circuit_capacity(
    project: &LedProject,
    spec: &PanelSpec,
    volts: Option<u32>,
    chain: bool,
) -> usize {
    let s = &project.settings;
    let hundredths =
        u64::from(volts.unwrap_or(s.volts)) * u64::from(s.breaker_amps) * u64::from(s.derate_pct);
    let mut n = (hundredths / (100 * u64::from(spec.w_max.max(1)))) as usize;
    if chain && spec.max_per_power_link > 0 {
        n = n.min(spec.max_per_power_link as usize);
    }
    n.max(1)
}

/// The runs actually in effect for a wall: hand-wired or generated.
pub fn resolve(wall: &Wall, kind: WiringKind, cap: usize) -> Vec<Run> {
    let w = match kind {
        WiringKind::Data => &wall.data,
        WiringKind::Power => &wall.power,
    };
    if w.custom {
        return w
            .runs
            .iter()
            .map(|r| Run {
                cells: r
                    .cells
                    .iter()
                    .copied()
                    .filter(|c| c.c < wall.cols && c.r < wall.rows && wall.is_enabled(*c))
                    .collect(),
                port: r.port,
            })
            .collect();
    }
    routing::generate(wall, cap, &w.pattern)
        .into_iter()
        .map(|cells| Run { cells, port: None })
        .collect()
}

fn add(
    rep: &mut Report,
    level: Level,
    kind: FindingKind,
    wall: Option<usize>,
    processor: Option<u32>,
    wiring: Option<WiringKind>,
) {
    rep.findings.push(Finding {
        level,
        kind,
        wall,
        processor,
        wiring,
    });
}

fn mul_len(l: Length, n: u32) -> Length {
    Length::from_um(l.um().saturating_mul(i64::from(n)))
}

pub fn analyze(project: &LedProject) -> Report {
    let mut rep = Report::default();
    let s = project.settings;

    for (wi, wall) in project.walls.iter().enumerate() {
        let Some(spec) = project.panel_types.get(wall.panel_type) else {
            add(
                &mut rep,
                Level::Error,
                FindingKind::NoPanelType,
                Some(wi),
                None,
                None,
            );
            continue;
        };
        let proc = project.processor(wall.processor);
        let panel_px = spec.pixels().max(1);
        let mut data_cap = (port_capacity(project, proc) / panel_px) as usize;
        if spec.max_per_port > 0 {
            data_cap = data_cap.min(spec.max_per_port as usize);
        }
        if data_cap < 1 {
            add(
                &mut rep,
                Level::Error,
                FindingKind::PanelExceedsPort,
                Some(wi),
                None,
                Some(WiringKind::Data),
            );
        }
        let data_runs: Vec<Run> = resolve(wall, WiringKind::Data, data_cap.max(1));

        // Power: a fered circuit carries up to `fer` chains; the link limit applies per chain.
        let fer = if wall.power.custom {
            1
        } else {
            wall.power.pattern.fer.unwrap_or(1).clamp(1, 4)
        };
        let amps_cap = circuit_capacity(project, spec, None, false);
        let power_cap = if fer > 1 {
            amps_cap
        } else {
            circuit_capacity(project, spec, None, true)
        };
        let link = if spec.max_per_power_link > 0 {
            spec.max_per_power_link as usize
        } else {
            usize::MAX
        };
        let leg_cap = if fer > 1 {
            link.min(amps_cap / fer as usize).max(1)
        } else {
            power_cap
        };
        let chains: Vec<Vec<Cell>> = resolve(wall, WiringKind::Power, leg_cap)
            .into_iter()
            .map(|r| r.cells)
            .collect();
        let circuits: Vec<Vec<Vec<Cell>>> = if fer > 1 {
            chains
                .chunks(fer as usize)
                .map(<[Vec<Cell>]>::to_vec)
                .collect()
        } else {
            chains.into_iter().map(|c| vec![c]).collect()
        };
        if fer > 1
            && spec.max_per_power_link > 0
            && let Some(long) = circuits
                .iter()
                .flatten()
                .find(|l| l.len() > spec.max_per_power_link as usize)
        {
            add(
                &mut rep,
                Level::Error,
                FindingKind::PowerLegTooLong {
                    count: long.len(),
                    max: spec.max_per_power_link,
                },
                Some(wi),
                None,
                Some(WiringKind::Power),
            );
        }
        let power_cells: Vec<Vec<Cell>> = circuits
            .iter()
            .map(|legs| legs.iter().flatten().copied().collect())
            .collect();

        for (kind, runs, cap) in [
            (
                WiringKind::Data,
                data_runs
                    .iter()
                    .map(|r| r.cells.clone())
                    .collect::<Vec<_>>(),
                data_cap,
            ),
            (WiringKind::Power, power_cells.clone(), power_cap),
        ] {
            let mut seen: BTreeMap<Cell, u32> = BTreeMap::new();
            for (i, run) in runs.iter().enumerate() {
                if run.len() > cap {
                    add(
                        &mut rep,
                        Level::Error,
                        FindingKind::RunTooLong {
                            run: i,
                            count: run.len(),
                            max: cap,
                        },
                        Some(wi),
                        None,
                        Some(kind),
                    );
                }
                for c in run {
                    *seen.entry(*c).or_default() += 1;
                }
            }
            let (mut missing, mut dup) = (0, 0);
            for c in 0..wall.cols {
                for r in 0..wall.rows {
                    let cell = Cell::new(c, r);
                    if wall.is_enabled(cell) {
                        match seen.get(&cell).copied().unwrap_or(0) {
                            0 => missing += 1,
                            1 => {}
                            _ => dup += 1,
                        }
                    }
                }
            }
            if missing > 0 {
                add(
                    &mut rep,
                    Level::Error,
                    FindingKind::Unconnected { count: missing },
                    Some(wi),
                    None,
                    Some(kind),
                );
            }
            if dup > 0 {
                add(
                    &mut rep,
                    Level::Error,
                    FindingKind::Duplicated { count: dup },
                    Some(wi),
                    None,
                    Some(kind),
                );
            }
        }

        let count = wall.panel_count();
        let n = u64::from(count);
        let report = WallReport {
            spec: spec.clone(),
            panel_count: count,
            pixels: n * spec.pixels(),
            res_w: u64::from(wall.cols) * u64::from(spec.px_w),
            res_h: u64::from(wall.rows) * u64::from(spec.px_h),
            width: mul_len(spec.width, wall.cols),
            height: mul_len(spec.height, wall.rows),
            grams: n * (u64::from(spec.grams) + u64::from(wall.extra_grams_per_panel)),
            w_max: n * u64::from(spec.w_max),
            w_avg: n * u64::from(spec.w_avg),
            data_cap,
            power_cap,
            fer,
            leg_cap,
            data_runs: data_runs
                .iter()
                .map(|r| DataRun {
                    cells: r.cells.clone(),
                    explicit_port: r.port,
                    pixels: r.cells.len() as u64 * spec.pixels(),
                    processor: wall.processor.filter(|_| proc.is_some()),
                    port_index: 0,
                    label: String::new(),
                    load_permille: 0,
                    backfeed_label: None,
                })
                .collect(),
            power_runs: circuits
                .into_iter()
                .map(|legs| {
                    let cells: Vec<Cell> = legs.iter().flatten().copied().collect();
                    let watts = cells.len() as u64 * u64::from(spec.w_max);
                    PowerRun {
                        cells,
                        legs,
                        watts,
                        milliamps: (watts * 1000).div_ceil(u64::from(s.volts.max(1))),
                        label: String::new(),
                        phase: None,
                        soca: None,
                    }
                })
                .collect(),
        };
        rep.walls.insert(wi, report);
        if wall.processor.is_none() || proc.is_none() {
            add(
                &mut rep,
                Level::Warning,
                FindingKind::NotAssigned,
                Some(wi),
                None,
                None,
            );
        }
    }

    // Processors: port allocation.
    for proc in &project.processors {
        let spec = &proc.spec;
        let (cap, basis) = port_capacity_rule(project, Some(proc));
        let wall_ids: Vec<usize> = project
            .walls
            .iter()
            .enumerate()
            .filter(|(i, w)| w.processor == Some(proc.id) && rep.walls.contains_key(i))
            .map(|(i, _)| i)
            .collect();
        let mut ports: BTreeMap<u32, PortLoad> = BTreeMap::new();
        let mut explicit: BTreeSet<u32> = BTreeSet::new();
        for &wi in &wall_ids {
            explicit.extend(
                rep.walls[&wi]
                    .data_runs
                    .iter()
                    .filter_map(|r| r.explicit_port),
            );
        }
        let mut next = 0u32;
        let mut slots = Vec::new();
        for &wi in &wall_ids {
            let wall = &project.walls[wi];
            let wr = rep.walls.get_mut(&wi).expect("report exists");
            slots.push(CanvasSlot {
                wall: wi,
                x: wall.canvas_x,
                y: wall.canvas_y,
                w: wr.res_w,
                h: wr.res_h,
                pixels: wr.pixels,
            });
            for (ri, run) in wr.data_runs.iter_mut().enumerate() {
                let idx = match run.explicit_port {
                    Some(p) => p,
                    None => {
                        while explicit.contains(&next) || ports.contains_key(&next) {
                            next += 1;
                        }
                        next += 1;
                        next - 1
                    }
                };
                run.port_index = idx;
                run.label = proc.port_label(idx);
                run.load_permille = run.pixels * 1000 / cap.max(1);
                let load = ports.entry(idx).or_default();
                load.pixels += run.pixels;
                load.panels += run.cells.len();
                load.runs.push((wi, ri));
            }
        }
        let needed = ports.keys().next_back().map_or(0, |m| m + 1);
        let ppd = spec.ports_per_distributor.max(1);
        let distros_needed = if spec.uses_distros() {
            needed.div_ceil(ppd)
        } else {
            0
        };
        let distros_used = if spec.uses_distros() {
            if proc.auto_distros {
                distros_needed
            } else {
                proc.distros
            }
        } else {
            0
        };
        let full_avail = if spec.uses_distros() {
            spec.ports_per_distributor * distros_used.min(spec.trunks)
        } else {
            spec.direct_ports
        };
        let mut avail = full_avail;
        let mut hard_max = spec.max_ports();
        if proc.backup {
            avail /= 2;
            hard_max /= 2;
        }
        if proc.backup {
            for &wi in &wall_ids {
                for run in rep
                    .walls
                    .get_mut(&wi)
                    .expect("report exists")
                    .data_runs
                    .iter_mut()
                {
                    run.backfeed_label = Some(proc.port_label(run.port_index + full_avail / 2));
                }
            }
        }
        let pixels_used: u64 = slots.iter().map(|x| x.pixels).sum();
        let used_w = slots.iter().map(|x| x.x + x.w as i64).max().unwrap_or(0);
        let used_h = slots.iter().map(|x| x.y + x.h as i64).max().unwrap_or(0);

        for (idx, p) in &ports {
            if p.pixels > cap {
                add(
                    &mut rep,
                    Level::Error,
                    FindingKind::PortOverCapacity {
                        port: proc.port_label(*idx),
                        pixels: p.pixels,
                        capacity: cap,
                    },
                    None,
                    Some(proc.id),
                    None,
                );
            }
            if p.runs.len() > 1 {
                add(
                    &mut rep,
                    Level::Warning,
                    FindingKind::PortShared {
                        port: proc.port_label(*idx),
                        runs: p.runs.len(),
                    },
                    None,
                    Some(proc.id),
                    None,
                );
            }
        }
        if needed > hard_max {
            add(
                &mut rep,
                Level::Error,
                FindingKind::ExceedsModelPorts {
                    needed,
                    max: hard_max,
                },
                None,
                Some(proc.id),
                None,
            );
        } else if needed > avail {
            let add_distro = spec.uses_distros().then(|| proc.distro_name(distros_used));
            add(
                &mut rep,
                Level::Error,
                FindingKind::NeedsMorePorts {
                    needed,
                    available: avail,
                    add_distro,
                },
                None,
                Some(proc.id),
                None,
            );
        }
        if pixels_used > spec.max_pixels {
            add(
                &mut rep,
                Level::Error,
                FindingKind::PixelLoad {
                    used: pixels_used,
                    max: spec.max_pixels,
                },
                None,
                Some(proc.id),
                None,
            );
        }
        if proc.input_w > spec.max_input_w || proc.input_h > spec.max_input_h {
            add(
                &mut rep,
                Level::Error,
                FindingKind::InputExceedsModel {
                    w: proc.input_w,
                    h: proc.input_h,
                    max_w: spec.max_input_w,
                    max_h: spec.max_input_h,
                },
                None,
                Some(proc.id),
                None,
            );
        }
        for sl in &slots {
            if sl.x < 0
                || sl.y < 0
                || sl.x + sl.w as i64 > i64::from(proc.input_w)
                || sl.y + sl.h as i64 > i64::from(proc.input_h)
            {
                add(
                    &mut rep,
                    Level::Error,
                    FindingKind::CanvasOutside {
                        w: sl.w,
                        h: sl.h,
                        x: sl.x,
                        y: sl.y,
                        input_w: proc.input_w,
                        input_h: proc.input_h,
                    },
                    Some(sl.wall),
                    Some(proc.id),
                    None,
                );
            }
        }
        for (i, a) in slots.iter().enumerate() {
            for b in &slots[i + 1..] {
                if a.x < b.x + b.w as i64
                    && b.x < a.x + a.w as i64
                    && a.y < b.y + b.h as i64
                    && b.y < a.y + a.h as i64
                {
                    add(
                        &mut rep,
                        Level::Warning,
                        FindingKind::CanvasOverlap { other_wall: b.wall },
                        Some(a.wall),
                        Some(proc.id),
                        None,
                    );
                }
            }
        }
        rep.processors.insert(
            proc.id,
            ProcessorReport {
                port_capacity: cap,
                basis,
                ports,
                ports_needed: needed,
                ports_available: avail,
                hard_max,
                distros_needed,
                distros_used,
                pixels_used,
                walls: wall_ids,
                slots,
                canvas_used_w: used_w,
                canvas_used_h: used_h,
            },
        );
    }

    // Power: label circuits, balance phases round-robin across the whole set.
    let legs: [&str; 3] = if s.volts == 120 {
        ["L1", "L2", "L3"]
    } else {
        ["L1-L2", "L2-L3", "L3-L1"]
    };
    let limit_ma = u64::from(s.breaker_amps) * 10 * u64::from(s.derate_pct);
    let mut ci = 0usize;
    let mut findings = Vec::new();
    let mut line_ma = Totals::default().line_milliamps;
    for (wi, wall) in project.walls.iter().enumerate() {
        let Some(wr) = rep.walls.get_mut(&wi) else {
            continue;
        };
        let code = wall.label_code();
        for (i, pr) in wr.power_runs.iter_mut().enumerate() {
            pr.label = format!("{code}-C{}", i + 1);
            if s.socapex {
                pr.soca = Some(format!("{code}-S{} \u{b7} {}", i / 6 + 1, i % 6 + 1));
            }
            if s.three_phase {
                let leg = legs[ci % 3];
                pr.phase = Some(leg.to_string());
                for l in leg.split('-') {
                    *line_ma.entry(l.to_string()).or_default() += pr.milliamps;
                }
            }
            // Exact: watts * 100 > volts * breaker * derate.
            if pr.watts * 100
                > u64::from(s.volts) * u64::from(s.breaker_amps) * u64::from(s.derate_pct)
            {
                findings.push(Finding {
                    level: Level::Error,
                    kind: FindingKind::CircuitOverload {
                        label: pr.label.clone(),
                        milliamps: pr.milliamps,
                        limit_milliamps: limit_ma,
                    },
                    wall: Some(wi),
                    processor: None,
                    wiring: Some(WiringKind::Power),
                });
            }
            ci += 1;
        }
    }
    rep.findings.extend(findings);
    rep.totals.line_milliamps = line_ma;
    for wr in rep.walls.values() {
        rep.totals.panels += u64::from(wr.panel_count);
        rep.totals.pixels += wr.pixels;
        rep.totals.grams += wr.grams;
        rep.totals.w_max += wr.w_max;
        rep.totals.w_avg += wr.w_avg;
        rep.totals.circuits += wr.power_runs.len() as u64;
        rep.totals.data_runs += wr.data_runs.len() as u64;
    }
    rep.findings.sort_by_key(|f| std::cmp::Reverse(f.level));
    rep
}
