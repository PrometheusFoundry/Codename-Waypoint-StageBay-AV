#![allow(clippy::too_many_arguments)] // sheet-spec constructors mirror the printed Avery tables
//! Cable labels for LED walls: free-form templates (shapes, text with `{field}` tokens, colors that follow
//! the cable) laid out on label sheets or one label per page. Port of ledwalltool `Labels` (MIT,
//! Copyright (c) 2026 Sam Anderson). Sizes are integer micrometres, rotation in thousandths of a degree,
//! font sizes in tenths of a point and stroke widths in hundredths of a point. The generic sheet and
//! CSV tools for takeoff labels live in `cablepath-labels`; these are the LED-specific templates,
//! records and colors. Rendering to PDF/screen belongs to the export and UI layers.
//!
//! The only floating point is the luminance test that picks black or white text.

use crate::analysis::Report;
use crate::lengths::{CableMedium, unit_um};
use crate::schedule::{self, CableLine, CableNote};
use crate::{LedProject, UnitSystem, WiringKind};
use std::collections::{BTreeMap, BTreeSet};

/// Language of the words a label prints (medium names, notes). English is the default.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    Fr,
    #[default]
    En,
}

/// Where an element's color comes from.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LabelColor {
    None,
    Fixed(String),
    /// The wall's color; for trunks and fiber, the distro's.
    Screen,
    /// The wall's second color (falls back to its first).
    Screen2,
    /// The data run or power circuit's color, as drawn on the maps.
    Port,
    /// The distro, converter or power distro the cable leaves from.
    Source,
    /// The power circuit's phase (L1 black, L2 red, L3 blue).
    Phase,
    /// TIA-598 color of the cable's nth fiber core (0 = first core listed).
    FiberCore(usize),
    /// Black or white, whichever reads better on what is behind it (text only).
    Contrast,
}

impl LabelColor {
    /// The kinds an editor offers, in menu order. `Fixed` carries its own hex; `FiberCore` its core.
    pub const KIND_NAMES: [&'static str; 9] = [
        "none", "fixed", "screen", "screen2", "port", "source", "phase", "fiber", "contrast",
    ];

    /// Index into [`Self::KIND_NAMES`].
    pub fn kind_index(&self) -> usize {
        match self {
            LabelColor::None => 0,
            LabelColor::Fixed(_) => 1,
            LabelColor::Screen => 2,
            LabelColor::Screen2 => 3,
            LabelColor::Port => 4,
            LabelColor::Source => 5,
            LabelColor::Phase => 6,
            LabelColor::FiberCore(_) => 7,
            LabelColor::Contrast => 8,
        }
    }

    /// Builds the kind at `idx`. `Fixed` keeps `hex` (six hex digits, else black); `FiberCore` is core 0.
    pub fn from_kind(idx: usize, hex: &str) -> LabelColor {
        match idx {
            1 => {
                let h = hex.trim().trim_start_matches('#');
                if h.len() == 6 && h.chars().all(|c| c.is_ascii_hexdigit()) {
                    LabelColor::Fixed(h.to_uppercase())
                } else {
                    LabelColor::black()
                }
            }
            2 => LabelColor::Screen,
            3 => LabelColor::Screen2,
            4 => LabelColor::Port,
            5 => LabelColor::Source,
            6 => LabelColor::Phase,
            7 => LabelColor::FiberCore(0),
            8 => LabelColor::Contrast,
            _ => LabelColor::None,
        }
    }

    pub fn black() -> LabelColor {
        LabelColor::Fixed("000000".into())
    }
    pub fn white() -> LabelColor {
        LabelColor::Fixed("FFFFFF".into())
    }
}

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelShape {
    Rect,
    Ellipse,
    Text,
    Image,
    Line,
    /// The project's company logo, or the company name when there is no logo.
    Logo,
}

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelAlign {
    Left,
    Center,
    Right,
}

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LabelElement {
    pub shape: LabelShape,
    /// Frame in micrometres from the label's top-left, before rotation (about the frame's center).
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
    /// Thousandths of a degree, clockwise.
    pub rotation_mdeg: i32,
    pub fill: LabelColor,
    pub stroke: LabelColor,
    /// Hundredths of a point.
    pub stroke_cpt: u32,
    /// Corner radius in micrometres (rectangles).
    pub radius: i64,
    /// Text with fields, e.g. "{port}" or "{wall} \u{b7} {length}".
    pub text: String,
    /// Tenths of a point; shrinks to fit the frame when `shrink` is on.
    pub font_dpt: u32,
    pub bold: bool,
    pub mono: bool,
    pub align: LabelAlign,
    pub text_color: LabelColor,
    pub shrink: bool,
    /// PNG data for image elements.
    pub image: Option<Vec<u8>>,
}

/// Millimetres (as typed in a template) to micrometres.
fn mm(v: f64) -> i64 {
    (v * 1000.0).round() as i64
}

impl LabelElement {
    pub fn new(shape: LabelShape, x: i64, y: i64, w: i64, h: i64) -> LabelElement {
        LabelElement {
            shape,
            x,
            y,
            w,
            h,
            rotation_mdeg: 0,
            fill: LabelColor::None,
            stroke: LabelColor::None,
            stroke_cpt: 50,
            radius: 0,
            text: String::new(),
            font_dpt: 100,
            bold: false,
            mono: false,
            align: LabelAlign::Center,
            text_color: LabelColor::Contrast,
            shrink: true,
            image: None,
        }
    }
}

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LabelTemplate {
    pub id: String,
    pub name: String,
    pub width: i64,
    pub height: i64,
    pub background: LabelColor,
    /// Back to front.
    pub elements: Vec<LabelElement>,
    /// Labels printed per cable (one for each end = 2).
    pub copies: u32,
    /// Cables this template prints by default; empty = all.
    pub media: Vec<CableMedium>,
    /// The sheet it was designed for.
    pub sheet_id: Option<String>,
}

impl LabelTemplate {
    pub fn new(id: &str, name: &str, width: i64, height: i64) -> LabelTemplate {
        LabelTemplate {
            id: id.into(),
            name: name.into(),
            width,
            height,
            background: LabelColor::white(),
            elements: Vec::new(),
            copies: 2,
            media: Vec::new(),
            sheet_id: None,
        }
    }
    pub fn is_built_in(&self) -> bool {
        self.id.starts_with("builtin-")
    }

    /// An editable copy: a new id and name, elements and settings kept (the sheet link is kept too).
    pub fn duplicate(&self, id: &str, name: &str) -> LabelTemplate {
        LabelTemplate {
            id: id.into(),
            name: name.into(),
            ..self.clone()
        }
    }

    /// An id not used by `existing` custom templates ("custom-1", "custom-2", ...).
    pub fn next_custom_id(existing: &[LabelTemplate]) -> String {
        (1u32..)
            .map(|n| format!("custom-{n}"))
            .find(|id| !existing.iter().any(|t| &t.id == id))
            .unwrap_or_default()
    }

    /// Moves element `i` one step toward the front (`up`) or the back; returns its new index.
    pub fn move_element(&mut self, i: usize, up: bool) -> usize {
        let j = if up { i + 1 } else { i.wrapping_sub(1) };
        if i < self.elements.len() && j < self.elements.len() {
            self.elements.swap(i, j);
            j
        } else {
            i
        }
    }
}

/// A sheet of labels in micrometres; pitch = distance from one label's left/top edge to the next.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LabelSheet {
    pub id: String,
    pub name: String,
    pub page_w: i64,
    pub page_h: i64,
    pub cols: u32,
    pub rows: u32,
    pub label_w: i64,
    pub label_h: i64,
    pub left: i64,
    pub top: i64,
    pub h_pitch: i64,
    pub v_pitch: i64,
}

impl LabelSheet {
    pub fn per_sheet(&self) -> u32 {
        self.cols * self.rows
    }
    /// Frame of label `i` (row-major) on its page: (x, y, w, h) from the top-left.
    pub fn frame(&self, i: u32) -> (i64, i64, i64, i64) {
        let k = i % self.per_sheet().max(1);
        (
            self.left + i64::from(k % self.cols) * self.h_pitch,
            self.top + i64::from(k / self.cols) * self.v_pitch,
            self.label_w,
            self.label_h,
        )
    }
    /// One label per page, for label printers: the page is the label.
    pub fn single(w: i64, h: i64) -> LabelSheet {
        LabelSheet {
            id: "single".into(),
            name: "Label printer (one per page)".into(),
            page_w: w,
            page_h: h,
            cols: 1,
            rows: 1,
            label_w: w,
            label_h: h,
            left: 0,
            top: 0,
            h_pitch: w,
            v_pitch: h,
        }
    }
}

fn inch(
    id: &str,
    name: &str,
    cols: u32,
    rows: u32,
    w: f64,
    h: f64,
    left: f64,
    top: f64,
    hp: f64,
    vp: f64,
) -> LabelSheet {
    let i = |v: f64| (v * 25_400.0).round() as i64;
    LabelSheet {
        id: id.into(),
        name: name.into(),
        page_w: i(8.5),
        page_h: i(11.0),
        cols,
        rows,
        label_w: i(w),
        label_h: i(h),
        left: i(left),
        top: i(top),
        h_pitch: i(hp),
        v_pitch: i(vp),
    }
}

fn a4(
    id: &str,
    name: &str,
    cols: u32,
    rows: u32,
    w: f64,
    h: f64,
    left: f64,
    top: f64,
    hp: f64,
    vp: f64,
) -> LabelSheet {
    LabelSheet {
        id: id.into(),
        name: name.into(),
        page_w: mm(210.0),
        page_h: mm(297.0),
        cols,
        rows,
        label_w: mm(w),
        label_h: mm(h),
        left: mm(left),
        top: mm(top),
        h_pitch: mm(hp),
        v_pitch: mm(vp),
    }
}

/// The ten built-in sheet layouts (Avery US Letter and A4). Verify against a printed test page before real use.
pub fn sheet_presets() -> Vec<LabelSheet> {
    vec![
        inch(
            "avery-5160",
            "Avery 5160 / 8160 \u{2014} 1 \u{d7} 2\u{215d}\u{2033}, 30",
            3,
            10,
            2.625,
            1.0,
            0.1875,
            0.5,
            2.75,
            1.0,
        ),
        inch(
            "avery-5161",
            "Avery 5161 / 8161 \u{2014} 1 \u{d7} 4\u{2033}, 20",
            2,
            10,
            4.0,
            1.0,
            0.15625,
            0.5,
            4.1875,
            1.0,
        ),
        inch(
            "avery-5162",
            "Avery 5162 / 8162 \u{2014} 1\u{2153} \u{d7} 4\u{2033}, 14",
            2,
            7,
            4.0,
            4.0 / 3.0,
            0.15625,
            0.8333,
            4.1875,
            4.0 / 3.0,
        ),
        inch(
            "avery-5163",
            "Avery 5163 / 8163 \u{2014} 2 \u{d7} 4\u{2033}, 10",
            2,
            5,
            4.0,
            2.0,
            0.15625,
            0.5,
            4.1875,
            2.0,
        ),
        inch(
            "avery-5164",
            "Avery 5164 / 8164 \u{2014} 3\u{2153} \u{d7} 4\u{2033}, 6",
            2,
            3,
            4.0,
            10.0 / 3.0,
            0.15625,
            0.5,
            4.1875,
            10.0 / 3.0,
        ),
        inch(
            "avery-5167",
            "Avery 5167 / 8167 \u{2014} \u{bd} \u{d7} 1\u{be}\u{2033}, 80",
            4,
            20,
            1.75,
            0.5,
            0.28125,
            0.5,
            2.0625,
            0.5,
        ),
        inch(
            "avery-5195",
            "Avery 5195 / 6430 \u{2014} \u{2154} \u{d7} 1\u{be}\u{2033}, 60",
            4,
            15,
            1.75,
            2.0 / 3.0,
            0.28125,
            0.5,
            2.0625,
            2.0 / 3.0,
        ),
        a4(
            "avery-l7160",
            "Avery L7160 (A4) \u{2014} 63.5 \u{d7} 38.1 mm, 21",
            3,
            7,
            63.5,
            38.1,
            7.2,
            15.1,
            66.0,
            38.1,
        ),
        a4(
            "avery-l7163",
            "Avery L7163 (A4) \u{2014} 99.1 \u{d7} 38.1 mm, 14",
            2,
            7,
            99.1,
            38.1,
            4.65,
            15.15,
            101.6,
            38.1,
        ),
        a4(
            "avery-l7651",
            "Avery L7651 (A4) \u{2014} 38.1 \u{d7} 21.2 mm, 65",
            5,
            13,
            38.1,
            21.2,
            4.75,
            10.7,
            40.6,
            21.2,
        ),
    ]
}

pub fn sheet_preset(id: &str) -> Option<LabelSheet> {
    sheet_presets().into_iter().find(|s| s.id == id)
}

/// (page, slot) for each of `count` labels, starting at `start_slot` on the first page (a part-used sheet).
pub fn placements(count: u32, per_sheet: u32, start_slot: u32) -> Vec<(u32, u32)> {
    let per = per_sheet.max(1);
    (0..count)
        .map(|i| ((start_slot + i) / per, (start_slot + i) % per))
        .collect()
}

/// Fields a text element can use.
pub const FIELD_TOKENS: [&str; 22] = [
    "port",
    "wall",
    "wallCode",
    "source",
    "distro",
    "processor",
    "length",
    "from",
    "to",
    "medium",
    "phase",
    "soca",
    "cores",
    "panels",
    "load",
    "copy",
    "copies",
    "company",
    "project",
    "venue",
    "client",
    "note",
];

/// TIA-598 fiber colors, core 1 = blue.
pub const FIBER_HEX: [&str; 12] = [
    "1F6FEB", "FF8C1A", "2FB344", "8B5A2B", "8A9199", "FFFFFF", "E03131", "000000", "FAD02C",
    "8E44AD", "F4A6C1", "3BC9DB",
];

pub fn fiber_hex(core: u32) -> &'static str {
    FIBER_HEX[((core as i64 - 1).rem_euclid(12)) as usize]
}

/// L1 black, L2 red, L3 blue (from the first line of "L1-L2").
pub fn phase_hex(phase: &str) -> Option<&'static str> {
    match phase.split('-').next()? {
        "L1" => Some("000000"),
        "L2" => Some("E03131"),
        "L3" => Some("1F6FEB"),
        _ => None,
    }
}

/// One label to print: a cable, which copy, and its field values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LabelRecord {
    pub line: CableLine,
    pub copy: u32,
    pub values: BTreeMap<String, String>,
    pub colors: BTreeMap<String, String>,
    pub logo: Option<Vec<u8>>,
}

impl LabelRecord {
    pub fn id(&self) -> String {
        format!("{}#{}", self.line.key, self.copy)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filter {
    pub media: BTreeSet<CableMedium>,
    /// Wall indices; empty = every wall.
    pub walls: BTreeSet<usize>,
    pub copies: u32,
}

impl Default for Filter {
    fn default() -> Self {
        Filter {
            media: BTreeSet::from([CableMedium::Cat]),
            walls: BTreeSet::new(),
            copies: 2,
        }
    }
}

impl Filter {
    /// What printing `t` covers: its media (none listed = every cable) and its copies per cable.
    pub fn for_template(t: &LabelTemplate) -> Filter {
        use CableMedium::*;
        let media = if t.media.is_empty() {
            BTreeSet::from([Cat, Backfeed, Fiber, FiberBackup, Trunk, Power, Socapex])
        } else {
            t.media.iter().copied().collect()
        };
        Filter {
            media,
            walls: BTreeSet::new(),
            copies: t.copies.max(1),
        }
    }
}

/// Largest picture a template or logo may hold: it is saved inside the project.
pub const MAX_IMAGE_BYTES: usize = 256 * 1024;
/// Largest picture in pixels: a drawing stores it uncompressed.
pub const MAX_IMAGE_PIXELS: u64 = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageError {
    NotPng,
    TooLarge,
}

/// Width and height of a PNG that a label can hold, read from its header.
pub fn check_image(png: &[u8]) -> Result<(u32, u32), ImageError> {
    const HEAD: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
    if !png.starts_with(HEAD) || png.len() < 24 {
        return Err(ImageError::NotPng);
    }
    let be = |at: usize| u32::from_be_bytes([png[at], png[at + 1], png[at + 2], png[at + 3]]);
    let (w, h) = (be(16), be(20));
    if w == 0 || h == 0 {
        Err(ImageError::NotPng)
    } else if png.len() > MAX_IMAGE_BYTES || u64::from(w) * u64::from(h) > MAX_IMAGE_PIXELS {
        Err(ImageError::TooLarge)
    } else {
        Ok((w, h))
    }
}

pub fn medium_name(m: CableMedium, lang: Lang) -> &'static str {
    use CableMedium::*;
    match (m, lang) {
        (Cat, _) => "Cat5e",
        (Backfeed, Lang::En) => "Cat5e backfeed",
        (Backfeed, Lang::Fr) => "Cat5e retour",
        (Fiber, Lang::En) => "Fiber",
        (Fiber, Lang::Fr) => "Fibre",
        (FiberBackup, Lang::En) => "Fiber backup",
        (FiberBackup, Lang::Fr) => "Fibre secours",
        (Trunk, Lang::En) => "Fiber trunk",
        (Trunk, Lang::Fr) => "Jonction fibre",
        (Power, Lang::En) => "Power",
        (Power, Lang::Fr) => "Alimentation",
        (Socapex, _) => "Socapex",
    }
}

pub fn note_text(n: &CableNote, lang: Lang) -> String {
    match (n, lang) {
        (CableNote::None, _) => String::new(),
        (CableNote::EthernetRange { first, last }, _) => format!("Ethernet {first}\u{2013}{last}"),
        (CableNote::BackupFor(x), Lang::En) => format!("Backup for {x}"),
        (CableNote::BackupFor(x), Lang::Fr) => format!("Secours de {x}"),
        (CableNote::BackfeedFor(x), Lang::En) => format!("Backfeed for {x}"),
        (CableNote::BackfeedFor(x), Lang::Fr) => format!("Retour de {x}"),
        (CableNote::FerLeg { chains, leg }, Lang::En) => format!("{chains}-fer leg {leg}"),
        (CableNote::FerLeg { chains, leg }, Lang::Fr) => format!("{chains}-fer, branche {leg}"),
        (CableNote::Circuits { first, last }, _) => {
            if first == last {
                first.clone()
            } else {
                format!("{first} \u{2013} {last}")
            }
        }
    }
}

/// "25\u{2032}" or "10 m": whole units when within 0.05, else one decimal. Input is micrometres.
pub fn length_text(um: i64, units: UnitSystem) -> String {
    let unit = unit_um(units);
    let tenths = (um * 10 + unit / 2).div_euclid(unit);
    let n = if tenths % 10 == 0 {
        (tenths / 10).to_string()
    } else {
        format!("{}.{}", tenths / 10, tenths % 10)
    };
    if units == UnitSystem::Metric {
        format!("{n} m")
    } else {
        format!("{n}\u{2032}")
    }
}

/// Labels for every cable that passes the filter, `copies` of each.
pub fn records(p: &LedProject, rep: &Report, f: &Filter, lang: Lang) -> Vec<LabelRecord> {
    let all: Vec<usize> = (0..p.walls.len()).collect();
    let copies = f.copies.max(1);
    schedule::cables(p, rep, &all)
        .into_iter()
        .filter(|l| {
            f.media.contains(&l.medium)
                && (f.walls.is_empty() || l.wall_index.is_none_or(|w| f.walls.contains(&w)))
        })
        .flat_map(|l| {
            (1..=copies)
                .map(|c| record(p, &l, c, copies, lang))
                .collect::<Vec<_>>()
        })
        .collect()
}

pub fn record(p: &LedProject, l: &CableLine, copy: u32, copies: u32, lang: Lang) -> LabelRecord {
    let wall = l.wall_index.and_then(|w| p.walls.get(w));
    let proc = p.processor(l.processor);
    let soca = if l.from.contains(" \u{b7} ") {
        l.from.clone()
    } else {
        String::new()
    };
    let last_word = |s: &str| s.split(' ').next_back().unwrap_or("").to_string();
    let load = match (l.load_permille, l.load_milliamps) {
        (Some(pm), _) => format!("{}%", (pm + 5) / 10),
        (None, Some(ma)) => format!("{}.{} A", (ma + 50) / 1000, ((ma + 50) % 1000) / 100),
        _ => String::new(),
    };
    let mut v: BTreeMap<String, String> = BTreeMap::new();
    let mut put = |k: &str, s: String| {
        v.insert(k.to_string(), s);
    };
    put("port", l.run.clone());
    put(
        "wall",
        wall.map_or_else(|| l.wall.clone(), |w| w.name.clone()),
    );
    put("wallCode", wall.map(|w| w.label_code()).unwrap_or_default());
    put("source", l.source.clone());
    put("distro", last_word(&l.source));
    put(
        "processor",
        proc.map(|x| x.name.clone()).unwrap_or_default(),
    );
    put(
        "length",
        l.length
            .map(|x| length_text(x.um(), p.settings.units))
            .unwrap_or_default(),
    );
    put("from", l.from.clone());
    put("to", l.to.clone());
    put("medium", medium_name(l.medium, lang).to_string());
    put("phase", l.phase.clone().unwrap_or_default());
    put("soca", soca);
    put(
        "cores",
        l.fiber_cores
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join("-"),
    );
    put(
        "panels",
        if l.panels > 0 {
            l.panels.to_string()
        } else {
            String::new()
        },
    );
    put("load", load);
    put("copy", copy.to_string());
    put("copies", copies.to_string());
    put("company", p.company.clone());
    put("project", p.name.clone());
    put("venue", p.venue.clone());
    put("client", p.client.clone());
    put("note", note_text(&l.note, lang));
    if matches!(
        l.medium,
        CableMedium::Trunk | CableMedium::Fiber | CableMedium::FiberBackup
    ) {
        v.insert("distro".into(), last_word(&l.to));
    }
    let screen = wall
        .map(|w| w.color_hex.clone())
        .or_else(|| l.source_color_hex.map(str::to_string))
        .or_else(|| l.color_hex.map(str::to_string))
        .unwrap_or_else(|| "CCCCCC".into());
    let mut c: BTreeMap<String, String> = BTreeMap::new();
    c.insert("screen".into(), screen.clone());
    c.insert("screen2".into(), screen.clone());
    c.insert(
        "port".into(),
        l.color_hex.map_or_else(|| screen.clone(), str::to_string),
    );
    c.insert(
        "source".into(),
        l.source_color_hex.map_or(screen, str::to_string),
    );
    if let Some(h) = l.phase.as_deref().and_then(phase_hex) {
        c.insert("phase".into(), h.into());
    }
    for (i, core) in l.fiber_cores.iter().enumerate() {
        c.insert(format!("core{i}"), fiber_hex(*core).into());
    }
    LabelRecord {
        line: l.clone(),
        copy,
        values: v,
        colors: c,
        logo: p.label_logo.clone(),
    }
}

/// Replaces {field} tokens; unknown fields stay as typed so mistakes show on the preview. A " \u{b7} "
/// separated part whose fields are all empty is dropped, so "{panels} panels \u{b7} {load}" does not print "panels \u{b7}".
pub fn fill(text: &str, r: &LabelRecord) -> String {
    if !text.contains('{') {
        return text.to_string();
    }
    let parts: Vec<String> = text
        .split(" \u{b7} ")
        .filter_map(|part| {
            let (mut out, mut fields, mut filled) = (String::new(), 0, 0);
            let mut rest = part;
            while let Some(open) = rest.find('{') {
                out.push_str(&rest[..open]);
                let after = &rest[open + 1..];
                match after.find('}') {
                    Some(close) => {
                        let key = &after[..close];
                        if let Some(val) = r.values.get(key) {
                            out.push_str(val);
                            fields += 1;
                            if !val.is_empty() {
                                filled += 1;
                            }
                        } else {
                            out.push('{');
                            out.push_str(key);
                            out.push('}');
                        }
                        rest = &after[close + 1..];
                    }
                    None => {
                        out.push_str(&rest[open..]);
                        rest = "";
                    }
                }
            }
            out.push_str(rest);
            (!(fields > 0 && filled == 0)).then_some(out)
        })
        .collect();
    parts.join(" \u{b7} ").trim().to_string()
}

/// Hex for a color source on this record; `None` = draw nothing.
pub fn color(c: &LabelColor, r: &LabelRecord) -> Option<String> {
    match c {
        LabelColor::None | LabelColor::Contrast => None,
        LabelColor::Fixed(h) => Some(h.clone()),
        LabelColor::Screen => r.colors.get("screen").cloned(),
        LabelColor::Screen2 => r.colors.get("screen2").cloned(),
        LabelColor::Port => r.colors.get("port").cloned(),
        LabelColor::Source => r.colors.get("source").cloned(),
        LabelColor::Phase => Some(
            r.colors
                .get("phase")
                .cloned()
                .unwrap_or_else(|| "868E96".into()),
        ),
        LabelColor::FiberCore(n) => r.colors.get(&format!("core{n}")).cloned(),
    }
}

/// Relative luminance 0..1 of a hex color.
pub fn luminance(hex: &str) -> f64 {
    let v = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0);
    let ch = |x: u32| {
        let c = f64::from(x & 0xFF) / 255.0;
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(v >> 16) + 0.7152 * ch(v >> 8) + 0.0722 * ch(v)
}

/// Black or white for text on `hex`.
pub fn contrast_on(hex: &str) -> &'static str {
    if luminance(hex) > 0.3 {
        "000000"
    } else {
        "FFFFFF"
    }
}

/// The fill under a point of the label: the topmost filled shape below element `index`, else the background.
pub fn backdrop(t: &LabelTemplate, below: usize, at: (i64, i64), r: &LabelRecord) -> String {
    for e in t.elements[..below.min(t.elements.len())].iter().rev() {
        if !matches!(e.shape, LabelShape::Rect | LabelShape::Ellipse) {
            continue;
        }
        let Some(hex) = color(&e.fill, r) else {
            continue;
        };
        if at.0 >= e.x && at.0 <= e.x + e.w && at.1 >= e.y && at.1 <= e.y + e.h {
            return hex;
        }
    }
    color(&t.background, r).unwrap_or_else(|| "FFFFFF".into())
}

/// CSV of every field and color for other label software. Fields containing commas, quotes or line
/// breaks are quoted.
pub fn to_csv(records: &[LabelRecord]) -> String {
    let color_cols = [
        "screen", "screen2", "port", "source", "phase", "core0", "core1",
    ];
    let q = |s: &str| {
        if s.contains([',', '"', '\n', '\r']) {
            format!("\"{}\"", s.replace('"', "\"\""))
        } else {
            s.to_string()
        }
    };
    let mut out: Vec<String> = Vec::new();
    let header: Vec<String> = FIELD_TOKENS
        .iter()
        .map(|s| (*s).to_string())
        .chain(color_cols.iter().map(|c| format!("color_{c}")))
        .collect();
    out.push(header.join(","));
    for r in records {
        let row: Vec<String> = FIELD_TOKENS
            .iter()
            .map(|k| q(r.values.get(*k).map_or("", String::as_str)))
            .chain(
                color_cols
                    .iter()
                    .map(|k| r.colors.get(*k).cloned().unwrap_or_default()),
            )
            .collect();
        out.push(row.join(","));
    }
    out.join("\n") + "\n"
}

/// A sample record for designing without a project, or when the filter matches nothing.
pub fn sample(p: &LedProject) -> LabelRecord {
    let mut l = schedule::sample_line();
    l.length = Some(cablepath_domain::Length::from_um(
        25 * crate::lengths::FOOT_UM,
    ));
    let mut r = record(p, &l, 1, 2, Lang::En);
    r.values.insert("wall".into(), "Main Wall".into());
    r.values.insert("wallCode".into(), "MW".into());
    r.colors.insert("screen".into(), "7B61FF".into());
    r.colors.insert("screen2".into(), "9AA0A6".into());
    r
}

// ---- Built-in templates (modeled on working show labels) ----

fn el(shape: LabelShape, x: f64, y: f64, w: f64, h: f64) -> LabelElement {
    LabelElement::new(shape, mm(x), mm(y), mm(w), mm(h))
}

fn txt(
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    text: &str,
    pt: f64,
    align: LabelAlign,
    bold: bool,
) -> LabelElement {
    let mut e = el(LabelShape::Text, x, y, w, h);
    e.text = text.into();
    e.font_dpt = (pt * 10.0).round() as u32;
    e.align = align;
    e.bold = bold;
    e
}

fn dot(x: f64, y: f64, d: f64, core: usize, stroke_cpt: u32) -> LabelElement {
    let mut e = el(LabelShape::Ellipse, x, y, d, d);
    e.fill = LabelColor::FiberCore(core);
    e.stroke = LabelColor::black();
    e.stroke_cpt = stroke_cpt;
    e
}

const AVERY_5160: (f64, f64) = (66.675, 25.4);

/// Cable flag: screen-color band, port-color body with a big port ID, fiber dots and a wall name strip.
pub fn cable_flag() -> LabelTemplate {
    let (w, h) = AVERY_5160;
    let mut t = LabelTemplate::new("builtin-1", "Cable Flag", mm(w), mm(h));
    t.sheet_id = Some("avery-5160".into());
    t.media = vec![CableMedium::Cat, CableMedium::Backfeed];
    let mut band = el(LabelShape::Rect, 0.0, 0.0, w, 4.5);
    band.fill = LabelColor::Screen;
    let mut body = el(LabelShape::Rect, 0.0, 4.5, w, 13.5);
    body.fill = LabelColor::Port;
    body.stroke = LabelColor::black();
    body.stroke_cpt = 60;
    let mut logo = txt(
        1.5,
        5.5,
        13.0,
        7.0,
        "{company}",
        9.0,
        LabelAlign::Left,
        true,
    );
    logo.shape = LabelShape::Logo;
    let port = txt(
        15.5,
        4.8,
        33.5,
        13.0,
        "{port}",
        26.0,
        LabelAlign::Center,
        true,
    );
    let copy = txt(
        54.0,
        4.8,
        11.0,
        3.6,
        "X{copy}",
        6.0,
        LabelAlign::Right,
        false,
    );
    let len = txt(
        1.5,
        12.5,
        13.0,
        4.5,
        "{length}",
        7.0,
        LabelAlign::Left,
        true,
    );
    let mut strip = el(LabelShape::Rect, 0.0, 18.0, w, h - 18.0);
    strip.fill = LabelColor::Screen2;
    let wall = txt(
        2.0,
        18.3,
        w - 4.0,
        h - 18.6,
        "{wall}",
        10.0,
        LabelAlign::Center,
        true,
    );
    t.elements = vec![
        band,
        body,
        logo,
        port,
        dot(50.0, 9.2, 5.0, 0, 30),
        dot(56.5, 9.2, 5.0, 1, 30),
        copy,
        len,
        strip,
        wall,
    ];
    t
}

/// Distro strip: two-tone screen background, wall/distro header, big port, rotated logo, lengths and fiber cores.
pub fn distro_strip() -> LabelTemplate {
    let (w, h) = AVERY_5160;
    let mut t = LabelTemplate::new("builtin-2", "Distro Strip", mm(w), mm(h));
    t.sheet_id = Some("avery-5160".into());
    t.media = vec![CableMedium::Cat];
    let mut top = el(LabelShape::Rect, 0.0, 0.0, w, h / 2.0);
    top.fill = LabelColor::Screen;
    let mut bottom = el(LabelShape::Rect, 0.0, h / 2.0, w, h / 2.0);
    bottom.fill = LabelColor::Screen2;
    let wall = txt(1.5, 0.6, 30.0, 3.6, "{wall}", 6.0, LabelAlign::Left, false);
    let port = txt(1.5, 5.0, 24.0, 9.0, "{port}", 17.0, LabelAlign::Left, false);
    let to = txt(
        1.5,
        13.5,
        24.0,
        6.0,
        "\u{2192} {to}",
        9.0,
        LabelAlign::Left,
        false,
    );
    let mut len_l = txt(
        19.0,
        9.0,
        14.0,
        4.0,
        "{length}",
        6.5,
        LabelAlign::Center,
        false,
    );
    len_l.rotation_mdeg = -90_000;
    let mut logo = txt(
        24.5,
        9.7,
        18.0,
        6.0,
        "{company}",
        10.0,
        LabelAlign::Center,
        true,
    );
    logo.shape = LabelShape::Logo;
    logo.rotation_mdeg = -90_000;
    let mut len_r = txt(
        30.5,
        9.0,
        14.0,
        4.0,
        "{length}",
        6.5,
        LabelAlign::Center,
        false,
    );
    len_r.rotation_mdeg = -90_000;
    let hdr = txt(
        40.0,
        0.6,
        25.0,
        3.6,
        "{source}",
        6.5,
        LabelAlign::Right,
        false,
    );
    let dist = txt(
        44.0,
        3.6,
        21.0,
        6.0,
        "{distro}",
        11.0,
        LabelAlign::Right,
        false,
    );
    let cores = txt(
        54.5,
        10.6,
        11.0,
        4.0,
        "{cores}",
        6.0,
        LabelAlign::Left,
        true,
    );
    let foot = txt(
        1.5,
        21.0,
        30.0,
        3.6,
        "{medium}",
        5.5,
        LabelAlign::Left,
        false,
    );
    let foot_r = txt(
        40.0,
        21.0,
        25.0,
        3.6,
        "{processor}",
        5.5,
        LabelAlign::Right,
        false,
    );
    t.elements = vec![
        top,
        bottom,
        wall,
        port,
        to,
        len_l,
        logo,
        len_r,
        hdr,
        dist,
        dot(47.0, 11.0, 3.2, 0, 25),
        dot(50.6, 11.0, 3.2, 1, 25),
        cores,
        foot,
        foot_r,
    ];
    t
}

/// Simple wrap: port color tab, big port, wall and length, small enough for 5167 return-address labels.
pub fn simple_wrap() -> LabelTemplate {
    let mut t = LabelTemplate::new("builtin-3", "Simple Wrap", mm(44.45), mm(12.7));
    t.sheet_id = Some("avery-5167".into());
    t.media = vec![CableMedium::Cat, CableMedium::Backfeed, CableMedium::Power];
    let mut tab = el(LabelShape::Rect, 0.0, 0.0, 5.0, 12.7);
    tab.fill = LabelColor::Port;
    t.elements = vec![
        tab,
        txt(6.0, 0.5, 26.0, 7.5, "{port}", 13.0, LabelAlign::Left, true),
        txt(
            31.0,
            0.5,
            12.5,
            7.5,
            "{length}",
            8.0,
            LabelAlign::Right,
            false,
        ),
        txt(
            6.0,
            8.0,
            37.5,
            4.2,
            "{wall} \u{2192} {to}",
            6.0,
            LabelAlign::Left,
            false,
        ),
    ];
    t
}

/// Power circuit: phase color tab, circuit, Socapex position and length.
pub fn power_circuit() -> LabelTemplate {
    let (w, h) = AVERY_5160;
    let mut t = LabelTemplate::new("builtin-4", "Power Circuit", mm(w), mm(h));
    t.sheet_id = Some("avery-5160".into());
    t.media = vec![CableMedium::Power, CableMedium::Socapex];
    let mut band = el(LabelShape::Rect, 0.0, 0.0, w, 4.5);
    band.fill = LabelColor::Screen;
    let mut tab = el(LabelShape::Rect, 0.0, 4.5, 10.0, h - 4.5);
    tab.fill = LabelColor::Phase;
    let mut ph = txt(
        0.0,
        4.5,
        10.0,
        h - 4.5,
        "{phase}",
        8.0,
        LabelAlign::Center,
        true,
    );
    ph.rotation_mdeg = -90_000;
    t.elements = vec![
        band,
        tab,
        ph,
        txt(
            12.0,
            5.0,
            40.0,
            11.0,
            "{port}",
            20.0,
            LabelAlign::Left,
            true,
        ),
        txt(
            48.0,
            5.0,
            17.0,
            6.0,
            "{length}",
            9.0,
            LabelAlign::Right,
            true,
        ),
        txt(
            12.0,
            16.0,
            52.0,
            4.0,
            "{soca}",
            7.0,
            LabelAlign::Left,
            false,
        ),
        txt(
            2.0,
            0.0,
            w - 4.0,
            4.5,
            "{wall}",
            7.0,
            LabelAlign::Center,
            false,
        ),
        txt(
            12.0,
            20.5,
            52.0,
            4.0,
            "{panels} panels \u{b7} {load}",
            6.0,
            LabelAlign::Left,
            false,
        ),
    ];
    t
}

/// Fiber / trunk: distro color body, cores as dots.
pub fn fiber_trunk() -> LabelTemplate {
    let (w, h) = AVERY_5160;
    let mut t = LabelTemplate::new("builtin-5", "Fiber Trunk", mm(w), mm(h));
    t.sheet_id = Some("avery-5160".into());
    t.media = vec![
        CableMedium::Trunk,
        CableMedium::Fiber,
        CableMedium::FiberBackup,
    ];
    let mut body = el(LabelShape::Rect, 0.0, 0.0, w, h);
    body.fill = LabelColor::Source;
    t.elements = vec![
        body,
        txt(2.0, 1.0, 40.0, 5.0, "{from}", 8.0, LabelAlign::Left, false),
        txt(2.0, 6.0, 44.0, 11.0, "{to}", 17.0, LabelAlign::Left, true),
        dot(48.0, 8.0, 5.0, 0, 30),
        dot(54.5, 8.0, 5.0, 1, 30),
        txt(
            46.0,
            13.5,
            16.0,
            4.0,
            "Cores {cores}",
            6.0,
            LabelAlign::Center,
            false,
        ),
        txt(
            44.0,
            1.0,
            21.0,
            5.0,
            "{length}",
            8.0,
            LabelAlign::Right,
            true,
        ),
        txt(
            2.0,
            19.0,
            w - 4.0,
            5.0,
            "{medium} \u{b7} {port}",
            7.0,
            LabelAlign::Left,
            false,
        ),
    ];
    t
}

pub fn built_ins() -> Vec<LabelTemplate> {
    vec![
        cable_flag(),
        distro_strip(),
        simple_wrap(),
        power_circuit(),
        fiber_trunk(),
    ]
}

/// The kinds of wiring a template's default media cover (used to pick a template for a cable).
pub fn template_for(medium: CableMedium) -> LabelTemplate {
    built_ins()
        .into_iter()
        .find(|t| t.media.contains(&medium))
        .unwrap_or_else(cable_flag)
}

/// Which wiring kind a medium belongs to.
pub fn kind_of(m: CableMedium) -> WiringKind {
    match m {
        CableMedium::Power | CableMedium::Socapex => WiringKind::Power,
        _ => WiringKind::Data,
    }
}
