//! StageBay LED wall core: panels, walls, processors, data and power runs and
//! the capacity checks that go with them. Pure and deterministic: no I/O, no
//! UI, no floating point. Sizes are integer micrometres (`cablepath_domain::Length`),
//! weights are grams, frame rates are millihertz, currents are milliamps.
//!
//! Rules and algorithms are a Rust port of the planning logic of ledwalltool
//! by Sam Anderson (MIT). Copyright (c) 2026 Sam Anderson. The licence text is
//! reproduced in `docs/third-party/ledwalltool-LICENSE.txt`. Nothing here is
//! a copy of the Swift source; see ADR-0009 for what was ported.
//!
//! Spec figures are planning inputs, not guarantees: every result must be
//! checked against current manufacturer documentation (ledwalltool disclaimer).

pub mod analysis;
pub mod catalog;
pub mod routing;

pub use analysis::{
    CanvasSlot, DataRun, Finding, FindingKind, Level, PortLoad, PowerRun, ProcessorReport, Report,
    Totals, WallReport, analyze, circuit_capacity, port_capacity, port_capacity_rule,
};
use cablepath_domain::Length;
use std::collections::{BTreeMap, BTreeSet};

/// One panel position. `r = 0` is the bottom row, `c = 0` the left column.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Cell {
    pub c: u32,
    pub r: u32,
}

impl Cell {
    pub const fn new(c: u32, r: u32) -> Cell {
        Cell { c, r }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelSpec {
    pub mfr: String,
    pub name: String,
    pub px_w: u32,
    pub px_h: u32,
    pub width: Length,
    pub height: Length,
    pub depth: Length,
    pub grams: u32,
    pub w_max: u32,
    pub w_avg: u32,
    /// 0 = no limit beyond pixel capacity.
    pub max_per_port: u32,
    /// Max panels on one power daisy chain; 0 = no limit.
    pub max_per_power_link: u32,
    /// `Some(false)` = a catalog estimate; `None` = entered by the user.
    pub verified: Option<bool>,
}

impl PanelSpec {
    pub fn pixels(&self) -> u64 {
        u64::from(self.px_w) * u64::from(self.px_h)
    }
    pub fn needs_check(&self) -> bool {
        self.verified == Some(false)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatternPreset {
    Recommend,
    SnakeV,
    SnakeH,
    RasterV,
    RasterH,
    UV,
    CH,
    CenterV,
    CenterH,
}

impl PatternPreset {
    pub const ALL: [PatternPreset; 9] = [
        Self::Recommend,
        Self::SnakeV,
        Self::SnakeH,
        Self::RasterV,
        Self::RasterH,
        Self::UV,
        Self::CH,
        Self::CenterV,
        Self::CenterH,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartCorner {
    Auto,
    BottomLeft,
    BottomRight,
    TopLeft,
    TopRight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chunking {
    /// Whole lines per run.
    Lines,
    /// Fill each run to the cap.
    Fill,
    /// Equal-sized runs.
    Balanced,
}

impl Chunking {
    pub const ALL: [Chunking; 3] = [Self::Lines, Self::Fill, Self::Balanced];
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunPattern {
    pub preset: PatternPreset,
    pub start: StartCorner,
    pub chunk: Chunking,
    /// 0 = limited only by the port or circuit capacity.
    pub max_per_run: u32,
    /// Power only: chains per circuit (2-fer to 4-fer). `None` = 1.
    pub fer: Option<u32>,
}

impl Default for RunPattern {
    fn default() -> Self {
        RunPattern {
            preset: PatternPreset::Recommend,
            start: StartCorner::Auto,
            chunk: Chunking::Lines,
            max_per_run: 0,
            fer: None,
        }
    }
}

/// A hand-wired run; `port` pins it to a processor port (0-based).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub cells: Vec<Cell>,
    pub port: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wiring {
    pub custom: bool,
    pub pattern: RunPattern,
    pub runs: Vec<Run>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WiringKind {
    Data,
    Power,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wall {
    pub name: String,
    /// Label prefix; empty = derived from the name ("Main Wall" -> MW).
    pub code: String,
    pub panel_type: usize,
    pub cols: u32,
    pub rows: u32,
    pub disabled: BTreeSet<Cell>,
    pub flown: bool,
    pub extra_grams_per_panel: u32,
    /// Processor id (see [`Processor::id`]).
    pub processor: Option<u32>,
    pub canvas_x: i64,
    pub canvas_y: i64,
    pub data: Wiring,
    pub power: Wiring,
}

impl Wall {
    pub fn new(name: &str, panel_type: usize, cols: u32, rows: u32) -> Wall {
        Wall {
            name: name.to_string(),
            code: String::new(),
            panel_type,
            cols,
            rows,
            disabled: BTreeSet::new(),
            flown: false,
            extra_grams_per_panel: 0,
            processor: None,
            canvas_x: 0,
            canvas_y: 0,
            data: Wiring::default(),
            power: Wiring::default(),
        }
    }
    pub fn is_enabled(&self, cell: Cell) -> bool {
        !self.disabled.contains(&cell)
    }
    pub fn panel_count(&self) -> u32 {
        (self.cols * self.rows).saturating_sub(self.disabled.len() as u32)
    }
    /// "Main Wall" -> MW, "Header" -> HEAD, "Wall 2" -> W2.
    pub fn label_code(&self) -> String {
        if !self.code.is_empty() {
            return self.code.clone();
        }
        let words: Vec<&str> = self.name.split_whitespace().collect();
        if words.len() > 1 {
            words
                .iter()
                .map(|w| {
                    if w.chars().all(|c| c.is_ascii_digit()) {
                        (*w).to_string()
                    } else {
                        w.chars().take(1).collect()
                    }
                })
                .collect::<String>()
                .to_uppercase()
        } else {
            words
                .first()
                .copied()
                .unwrap_or("W")
                .chars()
                .take(4)
                .collect::<String>()
                .to_uppercase()
        }
    }
}

/// Pixels per port for one operating mode. Empty fields match every mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortModeOverride {
    pub frame_rate_mhz: Option<u32>,
    pub bit_depth: Option<u8>,
    pub receiving_card: String,
    pub port_pixels: u64,
}

impl PortModeOverride {
    pub fn matches(&self, frame_rate_mhz: u32, bit_depth: u8, card: &str) -> bool {
        self.frame_rate_mhz
            .is_none_or(|f| f.abs_diff(frame_rate_mhz) < 10)
            && self.bit_depth.is_none_or(|b| b == bit_depth)
            && (self.receiving_card.is_empty() || self.receiving_card.eq_ignore_ascii_case(card))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcessorSpec {
    pub vendor: String,
    pub name: String,
    pub max_input_w: u32,
    pub max_input_h: u32,
    pub max_pixels: u64,
    /// Ethernet ports on the processor itself.
    pub direct_ports: u32,
    /// Trunks to distribution units (Brompton SX40 -> XD). 0 = no distros.
    pub trunks: u32,
    pub distributor_name: String,
    pub ports_per_distributor: u32,
    /// Pixels per 1G port at 60 Hz, 8-bit.
    pub port_pixels: u64,
    /// Port capacity halves above 8-bit.
    pub half_above_8bit: bool,
    /// Optical outputs carrying Ethernet ports to a fiber converter. 0 = none.
    pub optical_ports: u32,
    pub ports_per_optical: u32,
    /// Optical outputs that back up the main ones rather than add capacity.
    pub optical_backups: u32,
    pub converter_name: String,
    pub mode_overrides: Vec<PortModeOverride>,
}

impl ProcessorSpec {
    pub fn uses_distros(&self) -> bool {
        self.trunks > 0
    }
    pub fn max_ports(&self) -> u32 {
        if self.uses_distros() {
            self.trunks * self.ports_per_distributor
        } else {
            self.direct_ports
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Processor {
    pub id: u32,
    pub name: String,
    /// Short number used in labels: "1" -> ports 1A-3 or 1-P3.
    pub number: String,
    pub spec: ProcessorSpec,
    pub input_w: u32,
    pub input_h: u32,
    pub distros: u32,
    pub auto_distros: bool,
    /// Redundant backfeed: half the ports carry the backups.
    pub backup: bool,
    pub port_pixels_override: u64,
    pub receiving_card: String,
}

impl Processor {
    /// "1A", "1B"...
    pub fn distro_name(&self, d: u32) -> String {
        format!("{}{}", self.number, char::from(b'A' + (d % 26) as u8))
    }
    /// "1A-3" (processor 1, distro A, port 3) or "1-P3" for direct-port processors.
    pub fn port_label(&self, i: u32) -> String {
        if self.spec.uses_distros() {
            let ppd = self.spec.ports_per_distributor.max(1);
            format!("{}-{}", self.distro_name(i / ppd), i % ppd + 1)
        } else {
            format!("{}-P{}", self.number, i + 1)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// 60 Hz = 60_000, 59.94 Hz = 59_940.
    pub frame_rate_mhz: u32,
    pub bit_depth: u8,
    pub volts: u32,
    pub breaker_amps: u32,
    /// Continuous-load limit, e.g. 80.
    pub derate_pct: u32,
    pub three_phase: bool,
    pub socapex: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            frame_rate_mhz: 60_000,
            bit_depth: 8,
            volts: 208,
            breaker_amps: 20,
            derate_pct: 80,
            three_phase: true,
            socapex: false,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LedProject {
    pub name: String,
    pub settings: Settings,
    pub panel_types: Vec<PanelSpec>,
    pub walls: Vec<Wall>,
    pub processors: Vec<Processor>,
}

impl LedProject {
    pub fn processor(&self, id: Option<u32>) -> Option<&Processor> {
        id.and_then(|i| self.processors.iter().find(|p| p.id == i))
    }
}

/// Phase legs and per-line load, shared by power results.
pub type LineMilliamps = BTreeMap<String, u64>;
