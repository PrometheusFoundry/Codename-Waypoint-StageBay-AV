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
pub mod attach_edit;
pub mod canvas;
pub mod catalog;
pub mod comp;
pub mod comp_edit;
pub mod csv;
pub mod equipment;
#[cfg(feature = "import")]
pub mod examples;
pub mod geometry;
#[cfg(feature = "import")]
pub mod import;
pub mod label_svg;
pub mod labels;
pub mod lengths;
pub mod map_svg;
pub mod pixel_map;
pub mod routing;
pub mod schedule;
pub mod screen;
pub mod split_edit;
pub mod text;
pub mod view3d;
pub mod wiring_edit;

pub use analysis::{
    CanvasSlot, CapacityBasis, DataRun, Finding, FindingKind, Level, MosaicCell, PortLoad,
    PowerRun, ProcessorReport, Report, ServerReport, Totals, WallReport, analyze, circuit_capacity,
    mosaic, port_capacity, port_capacity_rule,
};
use cablepath_domain::Length;
use std::collections::{BTreeMap, BTreeSet};

/// One panel position. `r = 0` is the bottom row, `c = 0` the left column.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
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

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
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

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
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

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartCorner {
    Auto,
    BottomLeft,
    BottomRight,
    TopLeft,
    TopRight,
}

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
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

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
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
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub cells: Vec<Cell>,
    pub port: Option<u32>,
}

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wiring {
    pub custom: bool,
    pub pattern: RunPattern,
    pub runs: Vec<Run>,
    /// Power only: circuit index (0-based) -> chains on that one circuit (1 to 4).
    pub fer_overrides: BTreeMap<usize, u32>,
}

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WiringKind {
    Data,
    Power,
}

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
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
    /// Panels driven by other processors; later zones win over earlier ones.
    pub zones: Vec<WallZone>,
    pub rig: Vec<RigItem>,
    /// Position of the wall's bottom-left corner in micrometres (x right, y up, z toward the audience).
    pub position: [i64; 3],
    pub yaw_mdeg: i32,
    pub pitch_mdeg: i32,
    pub roll_mdeg: i32,
    /// Hinge angle after each column / row, thousandths of a degree; missing = 0.
    pub col_angles: Vec<i32>,
    pub row_angles: Vec<i32>,
    pub color_hex: String,
    pub attach: Option<Attachment>,
    pub comp: Option<CompPlacement>,
}

/// Rigging hardware: a ground stack base or flying bumper, at a set of columns.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RigItem {
    pub name: String,
    /// One attach point every this many columns from the first, plus one at the last.
    pub every: u32,
    pub per_point: u32,
    pub grams: u32,
    /// Hand-set attach columns (0-based); `None` = spaced by `every`.
    pub columns: Option<Vec<u32>>,
}

impl RigItem {
    /// A new bumper: an attach point every 4 columns, one per point, weight not yet entered.
    pub fn new(name: &str) -> RigItem {
        RigItem {
            name: name.to_string(),
            every: 4,
            per_point: 1,
            grams: 0,
            columns: None,
        }
    }

    /// Hand-set attach columns as 1-based text ("1, 5, 9"); empty when spaced automatically.
    pub fn columns_text(&self) -> String {
        self.columns
            .as_ref()
            .map(|c| {
                c.iter()
                    .map(|n| (n + 1).to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default()
    }

    /// Reads 1-based column numbers separated by commas, spaces or semicolons. Empty text = spaced
    /// automatically (`None`). A number outside `1..=cols` is an error, never silently dropped.
    pub fn parse_columns(text: &str, cols: u32) -> Result<Option<Vec<u32>>, String> {
        let mut out = BTreeSet::new();
        for tok in text.split([',', ';', ' ']).filter(|t| !t.is_empty()) {
            let n: u32 = tok
                .parse()
                .map_err(|_| format!("not a column number: {tok}"))?;
            if n == 0 || n > cols {
                return Err(format!("column {n} is outside 1..{cols}"));
            }
            out.insert(n - 1);
        }
        Ok((!out.is_empty()).then(|| out.into_iter().collect()))
    }

    pub fn attach_columns(&self, wall: &Wall) -> Vec<u32> {
        let used: Vec<u32> = (0..wall.cols)
            .filter(|&c| (0..wall.rows).any(|r| wall.is_enabled(Cell::new(c, r))))
            .collect();
        if let Some(cols) = &self.columns {
            let set: BTreeSet<u32> = cols.iter().copied().filter(|c| used.contains(c)).collect();
            return set.into_iter().collect();
        }
        let (Some(&first), Some(&last)) = (used.first(), used.last()) else {
            return Vec::new();
        };
        let mut out: Vec<u32> = (first..=last).step_by(self.every.max(1) as usize).collect();
        if out.last() != Some(&last) {
            out.push(last);
        }
        out.into_iter().filter(|c| used.contains(c)).collect()
    }
    pub fn quantity(&self, wall: &Wall) -> u32 {
        self.attach_columns(wall).len() as u32 * self.per_point.max(1)
    }
}

/// Panels of a wall driven by another processor (any shape).
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WallZone {
    pub id: u32,
    pub processor: Option<u32>,
    pub canvas_x: i64,
    pub canvas_y: i64,
    pub cells: BTreeSet<Cell>,
}

/// A resolved region of a wall and the processor driving it. Feed 0 is the wall's own processor.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Feed {
    pub index: usize,
    pub zone: Option<u32>,
    pub processor: Option<u32>,
    pub canvas_x: i64,
    pub canvas_y: i64,
    pub cells: BTreeSet<Cell>,
    /// Bounding box of `cells`, half-open (start, end): the feed's footprint on its processor's canvas.
    pub cols: (u32, u32),
    pub rows: (u32, u32),
    /// "S1", "S2"... when the wall has more than one feed, empty otherwise.
    pub tag: String,
}

impl Feed {
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }
    pub fn col_count(&self) -> u32 {
        self.cols.1 - self.cols.0
    }
    pub fn row_count(&self) -> u32 {
        self.rows.1 - self.rows.0
    }
}

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Top,
    Left,
    Right,
}

/// A header or wing attached to another wall.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attachment {
    /// Parent wall index.
    pub parent: usize,
    pub edge: Edge,
    /// Top: columns the header is shifted along its parent.
    pub offset_cols: i32,
    /// Left/right: height of the wing's bottom above its parent's bottom.
    pub offset: Length,
    /// Hinge angle in thousandths of a degree (used by the geometry slice).
    pub angle_mdeg: i32,
}

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompPlacement {
    pub x: i64,
    pub y: i64,
    pub hidden: bool,
}

impl Wall {
    /// Largest wall the planner accepts, in panels per side.
    pub const MAX_SIDE: u32 = 512;

    /// Change the size. Sides are kept within 1..=[`Wall::MAX_SIDE`]. Everything that names a panel
    /// outside the new size is dropped: disabled panels and zone panels are pruned, and hand-drawn
    /// runs are cleared (back to the pattern) because a run cut in half would be wrong silently.
    /// Returns true when hand-drawn runs were cleared, so the caller can say so.
    pub fn resize(&mut self, cols: u32, rows: u32) -> bool {
        let (cols, rows) = (cols.clamp(1, Self::MAX_SIDE), rows.clamp(1, Self::MAX_SIDE));
        if (cols, rows) == (self.cols, self.rows) {
            return false;
        }
        self.cols = cols;
        self.rows = rows;
        let inside = |c: &Cell| c.c < cols && c.r < rows;
        self.disabled.retain(inside);
        self.col_angles.truncate(cols.saturating_sub(1) as usize);
        self.row_angles.truncate(rows.saturating_sub(1) as usize);
        for z in &mut self.zones {
            z.cells.retain(inside);
        }
        let mut cleared = false;
        for w in [&mut self.data, &mut self.power] {
            if w.custom || !w.runs.is_empty() {
                cleared |= w.custom;
                w.custom = false;
                w.runs.clear();
                w.fer_overrides.clear();
            }
        }
        cleared
    }

    /// Largest hinge angle the editor accepts, thousandths of a degree.
    pub const MAX_HINGE_MDEG: i32 = 90_000;

    /// Sets the hinge after column `i` (0-based; there are `cols - 1` hinges). Out-of-range hinges are
    /// ignored and the angle is clamped to +/- [`Self::MAX_HINGE_MDEG`]. Trailing zeros are dropped so a
    /// flat wall keeps an empty list.
    pub fn set_col_angle(&mut self, i: usize, mdeg: i32) {
        if i + 1 < self.cols as usize {
            Self::set_angle(&mut self.col_angles, i, mdeg);
        }
    }

    /// Sets the hinge after row `i` (0-based; there are `rows - 1` hinges). See [`Self::set_col_angle`].
    pub fn set_row_angle(&mut self, i: usize, mdeg: i32) {
        if i + 1 < self.rows as usize {
            Self::set_angle(&mut self.row_angles, i, mdeg);
        }
    }

    fn set_angle(v: &mut Vec<i32>, i: usize, mdeg: i32) {
        if v.len() <= i {
            v.resize(i + 1, 0);
        }
        v[i] = mdeg.clamp(-Self::MAX_HINGE_MDEG, Self::MAX_HINGE_MDEG);
        while v.last() == Some(&0) {
            v.pop();
        }
    }

    /// Hinge after column `i`, thousandths of a degree (0 when unset).
    pub fn col_angle(&self, i: usize) -> i32 {
        self.col_angles.get(i).copied().unwrap_or(0)
    }

    /// Hinge after row `i`, thousandths of a degree (0 when unset).
    pub fn row_angle(&self, i: usize) -> i32 {
        self.row_angles.get(i).copied().unwrap_or(0)
    }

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
            zones: Vec::new(),
            rig: Vec::new(),
            position: [0; 3],
            yaw_mdeg: 0,
            pitch_mdeg: 0,
            roll_mdeg: 0,
            col_angles: Vec::new(),
            row_angles: Vec::new(),
            color_hex: "4F8CFF".to_string(),
            attach: None,
            comp: None,
        }
    }
    pub fn is_enabled(&self, cell: Cell) -> bool {
        !self.disabled.contains(&cell)
    }
    pub fn panel_count(&self) -> u32 {
        (self.cols * self.rows).saturating_sub(self.disabled.len() as u32)
    }
    pub fn rig_grams(&self) -> u64 {
        self.rig
            .iter()
            .map(|r| u64::from(r.quantity(self)) * u64::from(r.grams))
            .sum()
    }

    /// Which zone (1-based; 0 = the wall's own processor) owns each panel position.
    pub fn feed_owner(&self) -> BTreeMap<Cell, usize> {
        let mut owner = BTreeMap::new();
        for (i, z) in self.zones.iter().enumerate() {
            for c in &z.cells {
                if c.c < self.cols && c.r < self.rows {
                    owner.insert(*c, i + 1);
                }
            }
        }
        owner
    }

    /// The regions of this wall and the processor driving each. Empty zones are dropped.
    pub fn feeds(&self) -> Vec<Feed> {
        let owner = self.feed_owner();
        let mut buckets: Vec<BTreeSet<Cell>> = vec![BTreeSet::new(); self.zones.len() + 1];
        for c in 0..self.cols {
            for r in 0..self.rows {
                let cell = Cell::new(c, r);
                buckets[owner.get(&cell).copied().unwrap_or(0)].insert(cell);
            }
        }
        let bbox = |s: &BTreeSet<Cell>| -> ((u32, u32), (u32, u32)) {
            if s.is_empty() {
                return ((0, 0), (0, 0));
            }
            let c0 = s.iter().map(|c| c.c).min().unwrap_or(0);
            let c1 = s.iter().map(|c| c.c).max().unwrap_or(0);
            let r0 = s.iter().map(|c| c.r).min().unwrap_or(0);
            let r1 = s.iter().map(|c| c.r).max().unwrap_or(0);
            ((c0, c1 + 1), (r0, r1 + 1))
        };
        let (c0, r0) = bbox(&buckets[0]);
        let mut out = vec![Feed {
            index: 0,
            zone: None,
            processor: self.processor,
            canvas_x: self.canvas_x,
            canvas_y: self.canvas_y,
            cells: buckets[0].clone(),
            cols: c0,
            rows: r0,
            tag: String::new(),
        }];
        for (i, z) in self.zones.iter().enumerate() {
            if buckets[i + 1].is_empty() {
                continue;
            }
            let (cols, rows) = bbox(&buckets[i + 1]);
            out.push(Feed {
                index: out.len(),
                zone: Some(z.id),
                processor: z.processor,
                canvas_x: z.canvas_x,
                canvas_y: z.canvas_y,
                cells: buckets[i + 1].clone(),
                cols,
                rows,
                tag: String::new(),
            });
        }
        if out.len() > 1 {
            for (i, f) in out.iter_mut().enumerate() {
                f.tag = format!("S{}", i + 1);
            }
        }
        out
    }

    pub fn feed_index(&self, cell: Cell) -> usize {
        self.feeds()
            .iter()
            .position(|f| f.cells.contains(&cell))
            .unwrap_or(0)
    }

    /// Every processor driving any part of this wall.
    pub fn processor_ids(&self) -> Vec<u32> {
        let mut out = Vec::new();
        for f in self.feeds() {
            if let Some(id) = f.processor.filter(|_| !f.is_empty())
                && !out.contains(&id)
            {
                out.push(id);
            }
        }
        out
    }

    /// Splits the wall by columns: each `(start_column, processor, canvas_x, canvas_y)` takes the columns
    /// from `start` up to the next start (or the end).
    pub fn split_columns(&mut self, sections: &[(u32, Option<u32>, i64, i64)]) {
        let mut secs: Vec<_> = sections
            .iter()
            .filter(|s| s.0 > 0 && s.0 < self.cols)
            .copied()
            .collect();
        secs.sort_by_key(|s| s.0);
        let next_id = self.zones.iter().map(|z| z.id).max().map_or(1, |m| m + 1);
        for (i, s) in secs.iter().enumerate() {
            let end = secs.get(i + 1).map_or(self.cols, |n| n.0);
            let cells = (s.0..end)
                .flat_map(|c| (0..self.rows).map(move |r| Cell::new(c, r)))
                .collect();
            self.zones.push(WallZone {
                id: next_id + i as u32,
                processor: s.1,
                canvas_x: s.2,
                canvas_y: s.3,
                cells,
            });
        }
    }

    /// Hands panels to a processor: the wall's own processor takes them back, any other gets (or grows) its zone.
    pub fn assign(&mut self, cells: &BTreeSet<Cell>, processor: Option<u32>) {
        for z in &mut self.zones {
            z.cells = z.cells.difference(cells).copied().collect();
        }
        if processor != self.processor {
            if let Some(z) = self.zones.iter_mut().find(|z| z.processor == processor) {
                z.cells.extend(cells.iter().copied());
            } else {
                let id = self.zones.iter().map(|z| z.id).max().map_or(1, |m| m + 1);
                self.zones.push(WallZone {
                    id,
                    processor,
                    canvas_x: 0,
                    canvas_y: 0,
                    cells: cells.clone(),
                });
            }
        }
        self.zones.retain(|z| !z.cells.is_empty());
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
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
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

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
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

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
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
    /// Run fiber from the optical outputs to converters, then Cat5e to the wall.
    pub use_fiber: bool,
    /// Also run the backup optical outputs to the converters.
    pub fiber_backup: bool,
    /// Input (media server id) feeding this processor, and which of its outputs.
    pub source: Option<u32>,
    pub source_output: usize,
}

impl ProcessorSpec {
    pub fn has_optical(&self) -> bool {
        self.optical_ports > 0 && self.ports_per_optical > 0
    }
}

impl Processor {
    pub fn fiber_active(&self) -> bool {
        self.spec.has_optical() && self.use_fiber
    }
    /// Optical output (0-based) carrying Ethernet port `i`, when fiber is in use.
    pub fn optical_for_port(&self, i: u32) -> Option<u32> {
        let s = &self.spec;
        (self.fiber_active() && i < s.optical_ports * s.ports_per_optical)
            .then(|| i / s.ports_per_optical)
    }
    /// "1-OPT1" for optical output 0.
    pub fn optical_label(&self, o: u32) -> String {
        format!("{}-OPT{}", self.number, o + 1)
    }
    /// "CVT10 1-2": converter fed by optical output `o`.
    pub fn converter_label(&self, o: u32) -> String {
        let n = if self.spec.converter_name.is_empty() {
            "Converter"
        } else {
            &self.spec.converter_name
        };
        format!("{n} {}-{}", self.number, o + 1)
    }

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

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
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
    pub units: UnitSystem,
    /// Estimate a length for every cable (overrides still apply when off).
    pub cable_lengths: bool,
    /// Extra run length for sag and routing, in percent.
    pub cable_slack_percent: u32,
    /// Service loop left at each end of a cable.
    pub cable_service_loop: Length,
}

/// Display and stock-length system. Imperial is StageBay's default.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UnitSystem {
    #[default]
    Imperial,
    Metric,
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
            units: UnitSystem::Imperial,
            cable_lengths: true,
            cable_slack_percent: 10,
            cable_service_loop: Length::from_um(1_000_000),
        }
    }
}

/// What kind of source feeds the processors.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputKind {
    MediaServer,
    Computer,
    Switcher,
    Sdi,
    Other,
}

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VideoOutput {
    pub w: u32,
    pub h: u32,
    pub hz_mhz: u32,
}

impl Default for VideoOutput {
    fn default() -> Self {
        VideoOutput {
            w: 3840,
            h: 2160,
            hz_mhz: 60_000,
        }
    }
}

/// An input: a media server, computer, switcher or SDI feed.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaServer {
    pub id: u32,
    pub name: String,
    pub kind: InputKind,
    pub outputs: Vec<VideoOutput>,
    pub mosaic_cols: u32,
    pub mosaic_rows: u32,
}

impl MediaServer {
    /// Defaults per kind: a media server has four 4K outputs on a mosaic; the rest one HD output.
    pub fn new(id: u32, name: &str, kind: InputKind) -> MediaServer {
        let (outputs, cols) = match kind {
            InputKind::MediaServer => (vec![VideoOutput::default(); 4], 4),
            InputKind::Sdi => (
                vec![VideoOutput {
                    w: 1920,
                    h: 1080,
                    hz_mhz: 59_940,
                }],
                1,
            ),
            _ => (
                vec![VideoOutput {
                    w: 1920,
                    h: 1080,
                    hz_mhz: 60_000,
                }],
                1,
            ),
        };
        MediaServer {
            id,
            name: name.to_string(),
            kind,
            outputs,
            mosaic_cols: cols,
            mosaic_rows: 1,
        }
    }
    /// Only a media server spans its outputs as one mosaic desktop.
    pub fn uses_mosaic(&self) -> bool {
        self.kind == InputKind::MediaServer && self.outputs.len() > 1
    }
}

/// The media-server composition content is built at.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompSettings {
    pub width: u32,
    pub height: u32,
}

impl Default for CompSettings {
    fn default() -> Self {
        CompSettings {
            width: 3840,
            height: 2160,
        }
    }
}

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LedProject {
    pub name: String,
    pub settings: Settings,
    pub panel_types: Vec<PanelSpec>,
    pub walls: Vec<Wall>,
    pub processors: Vec<Processor>,
    pub servers: Vec<MediaServer>,
    pub comp: CompSettings,
    /// Gear the user has moved; everything else in use gets a default position behind its wall.
    pub equipment: Vec<equipment::Equipment>,
    /// Hand-typed cable lengths by cable key (see `schedule::CableLine::key`).
    pub cable_overrides: BTreeMap<String, Length>,
    /// Custom stock lengths per medium; empty = the defaults for the project's units.
    pub cable_stock: BTreeMap<lengths::CableMedium, Vec<Length>>,
    pub client: String,
    pub venue: String,
    pub designer: String,
    /// Company name printed on labels and drawings when there is no logo.
    pub company: String,
    /// Company logo (PNG bytes) for labels.
    pub label_logo: Option<Vec<u8>>,
    /// Label templates saved with the project (the built-ins are in `labels::built_ins`).
    pub label_templates: Vec<labels::LabelTemplate>,
    /// Custom projection screens shown in the comp beside the walls (no panels, power or data).
    #[cfg_attr(feature = "serde", serde(default))]
    pub screens: Vec<screen::Screen>,
    /// Issue history printed on the drawing set, oldest first; the last one is current.
    #[cfg_attr(feature = "serde", serde(default))]
    pub revisions: Vec<TitleRevision>,
}

/// One line of the drawing set's revisions table. The date is the text the user typed.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TitleRevision {
    pub rev: String,
    pub date: String,
    pub description: String,
    pub by: String,
}

impl TitleRevision {
    /// The letter after the last revision's: "A" for the first. A revision that is not a single
    /// letter before Z (a number, say) is followed by nothing, for the user to type.
    pub fn next_letter(revisions: &[TitleRevision]) -> String {
        let Some(last) = revisions.last() else {
            return "A".into();
        };
        match last.rev.trim().as_bytes() {
            [c @ (b'A'..=b'Y' | b'a'..=b'y')] => ((c + 1) as char).to_string(),
            _ => String::new(),
        }
    }
}

impl LedProject {
    /// The revision the drawing set is issued at: the last one listed, else "A".
    pub fn current_revision(&self) -> &str {
        self.revisions
            .last()
            .map(|r| r.rev.trim())
            .filter(|r| !r.is_empty())
            .unwrap_or("A")
    }

    pub fn processor(&self, id: Option<u32>) -> Option<&Processor> {
        id.and_then(|i| self.processors.iter().find(|p| p.id == i))
    }
}

/// Phase legs and per-line load, shared by power results.
pub type LineMilliamps = BTreeMap<String, u64>;
