//! Read-only import of ledwalltool `.ledwall` files (Swift `Codable` JSON). The file is data: it is
//! parsed, every number is range-checked and converted to StageBay's integer units, and anything the
//! planner does not model is listed in `ImportReport::skipped` instead of being dropped silently.
//! Written to match ledwalltool 1.3 (MIT, Copyright (c) 2026 Sam Anderson); older files with fewer
//! fields open with defaults. Ids (UUIDs) become small integers in file order.

use crate::equipment::{Equipment, EquipmentKind};
use crate::lengths::CableMedium;
use crate::{
    Attachment, Cell, Chunking, CompPlacement, CompSettings, Edge, InputKind, LedProject,
    MediaServer, PanelSpec, PatternPreset, PortModeOverride, Processor, ProcessorSpec, RigItem,
    Run, RunPattern, Settings, StartCorner, UnitSystem, VideoOutput, Wall, WallZone, Wiring,
    catalog,
};
use cablepath_domain::Length;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportError {
    /// The text is not JSON.
    NotJson(String),
    /// The JSON is not a project (not an object).
    NotAProject,
    /// A value is out of range or the wrong type; the path says where.
    Invalid(String),
}

impl std::fmt::Display for ImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImportError::NotJson(e) => write!(f, "not JSON: {e}"),
            ImportError::NotAProject => write!(f, "not a ledwalltool project"),
            ImportError::Invalid(p) => write!(f, "invalid value at {p}"),
        }
    }
}
impl std::error::Error for ImportError {}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportReport {
    pub project: LedProject,
    /// File sections the planner does not model, by name (for example "room", "drawing").
    pub skipped: Vec<String>,
    /// Processors whose model id is unknown: they were imported as a custom processor.
    pub unknown_models: Vec<String>,
    /// Cable length overrides that were not a usable length.
    pub bad_overrides: Vec<String>,
}

type R<T> = Result<T, ImportError>;

fn bad(path: &str) -> ImportError {
    ImportError::Invalid(path.to_string())
}

fn num(v: Option<&Value>, path: &str, default: f64) -> R<f64> {
    match v {
        None | Some(Value::Null) => Ok(default),
        Some(x) => x
            .as_f64()
            .filter(|f| f.is_finite())
            .ok_or_else(|| bad(path)),
    }
}

fn int(v: Option<&Value>, path: &str, default: i64, min: i64, max: i64) -> R<i64> {
    let f = num(v, path, default as f64)?;
    let r = f.round();
    if r < min as f64 || r > max as f64 {
        return Err(bad(path));
    }
    Ok(r as i64)
}

fn uint(v: Option<&Value>, path: &str, default: u32, max: u32) -> R<u32> {
    Ok(int(v, path, i64::from(default), 0, i64::from(max))? as u32)
}

fn string(v: Option<&Value>) -> String {
    v.and_then(Value::as_str).unwrap_or("").to_string()
}

fn flag(v: Option<&Value>, default: bool) -> bool {
    v.and_then(Value::as_bool).unwrap_or(default)
}

fn arr(v: Option<&Value>) -> &[Value] {
    v.and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

/// Metres (or any f64 unit) to micrometres, rejecting anything outside +-100 km.
fn um(v: Option<&Value>, path: &str, scale: f64, default: f64) -> R<i64> {
    let f = num(v, path, default)? * scale;
    if f.abs() > 1.0e11 {
        return Err(bad(path));
    }
    Ok(f.round() as i64)
}

fn cell(v: &Value, path: &str) -> R<Cell> {
    Ok(Cell::new(
        uint(v.get("c"), path, 0, 100_000)?,
        uint(v.get("r"), path, 0, 100_000)?,
    ))
}

fn cells(v: Option<&Value>, path: &str) -> R<Vec<Cell>> {
    arr(v).iter().map(|c| cell(c, path)).collect()
}

fn preset(s: &str) -> PatternPreset {
    match s {
        "snakeV" => PatternPreset::SnakeV,
        "snakeH" => PatternPreset::SnakeH,
        "rasterV" => PatternPreset::RasterV,
        "rasterH" => PatternPreset::RasterH,
        "uV" => PatternPreset::UV,
        "cH" => PatternPreset::CH,
        "centerV" => PatternPreset::CenterV,
        "centerH" => PatternPreset::CenterH,
        _ => PatternPreset::Recommend,
    }
}

fn wiring(v: Option<&Value>, path: &str) -> R<Wiring> {
    let mut w = Wiring::default();
    let Some(v) = v else { return Ok(w) };
    w.custom = flag(v.get("custom"), false);
    if let Some(p) = v.get("pattern") {
        w.pattern = RunPattern {
            preset: preset(&string(p.get("preset"))),
            start: match string(p.get("start")).as_str() {
                "bottomLeft" => StartCorner::BottomLeft,
                "bottomRight" => StartCorner::BottomRight,
                "topLeft" => StartCorner::TopLeft,
                "topRight" => StartCorner::TopRight,
                _ => StartCorner::Auto,
            },
            chunk: match string(p.get("chunk")).as_str() {
                "fill" => Chunking::Fill,
                "balanced" => Chunking::Balanced,
                _ => Chunking::Lines,
            },
            max_per_run: uint(p.get("maxPerRun"), path, 0, 1_000_000)?,
            fer: match p.get("fer") {
                Some(f) if !f.is_null() => Some(uint(Some(f), path, 1, 4)?),
                _ => None,
            },
        };
    }
    for r in arr(v.get("runs")) {
        w.runs.push(Run {
            cells: cells(r.get("cells"), path)?,
            port: match r.get("port") {
                Some(p) if !p.is_null() => Some(uint(Some(p), path, 0, 10_000)?),
                _ => None,
            },
        });
    }
    // Swift encodes [Int: Int] as a flat [k, v, k, v, ...] array.
    let flat = arr(v.get("ferOverrides"));
    for pair in flat.chunks(2) {
        if let [k, n] = pair {
            w.fer_overrides.insert(
                uint(Some(k), path, 0, 100_000)? as usize,
                uint(Some(n), path, 1, 4)?,
            );
        }
    }
    Ok(w)
}

fn spec_of(v: &Value, path: &str) -> R<ProcessorSpec> {
    let mut s = catalog::custom_processor();
    s.vendor = string(v.get("vendor"));
    s.name = v
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("Processor")
        .to_string();
    s.max_input_w = uint(v.get("maxInputW"), path, 3840, 1_000_000)?;
    s.max_input_h = uint(v.get("maxInputH"), path, 2160, 1_000_000)?;
    s.max_pixels = int(v.get("maxPixels"), path, 8_294_400, 0, 4_000_000_000)? as u64;
    s.direct_ports = uint(v.get("directPorts"), path, 8, 10_000)?;
    s.trunks = uint(v.get("trunks"), path, 0, 10_000)?;
    s.distributor_name = string(v.get("distributorName"));
    s.ports_per_distributor = uint(v.get("portsPerDistributor"), path, 0, 10_000)?;
    s.port_pixels = int(v.get("portPixels"), path, 650_000, 0, 4_000_000_000)? as u64;
    s.half_above_8bit = flag(v.get("halfAbove8Bit"), false);
    s.optical_ports = uint(v.get("opticalPorts"), path, 0, 10_000)?;
    s.ports_per_optical = uint(v.get("portsPerOptical"), path, 0, 10_000)?;
    s.optical_backups = uint(v.get("opticalBackups"), path, 0, 10_000)?;
    s.converter_name = string(v.get("converterName"));
    s.mode_overrides = arr(v.get("modeOverrides"))
        .iter()
        .map(|m| {
            Ok(PortModeOverride {
                frame_rate_mhz: match m.get("frameRate") {
                    Some(f) if !f.is_null() => Some(um(Some(f), path, 1000.0, 60.0)? as u32),
                    _ => None,
                },
                bit_depth: match m.get("bitDepth") {
                    Some(b) if !b.is_null() => Some(uint(Some(b), path, 8, 32)? as u8),
                    _ => None,
                },
                receiving_card: string(m.get("receivingCard")),
                port_pixels: int(m.get("portPixels"), path, 0, 0, 4_000_000_000)? as u64,
            })
        })
        .collect::<R<_>>()?;
    Ok(s)
}

/// Parse `.ledwall` text.
pub fn import_ledwall(text: &str) -> R<ImportReport> {
    let root: Value =
        serde_json::from_str(text).map_err(|e| ImportError::NotJson(e.to_string()))?;
    if !root.is_object() {
        return Err(ImportError::NotAProject);
    }
    let mut rep = ImportReport::default();
    let mut p = LedProject {
        name: root
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("Untitled Set")
            .to_string(),
        client: string(root.get("client")),
        venue: string(root.get("venue")),
        designer: string(root.get("designer")),
        ..Default::default()
    };
    if let Some(tb) = root.get("titleBlock") {
        p.company = string(tb.get("company"));
    }

    // Settings.
    let mut s = Settings::default();
    if let Some(v) = root.get("settings") {
        s.frame_rate_mhz =
            um(v.get("frameRate"), "settings.frameRate", 1000.0, 60.0)?.clamp(1, 1_000_000) as u32;
        s.bit_depth = uint(v.get("bitDepth"), "settings.bitDepth", 8, 32)? as u8;
        s.volts = match v.get("voltage") {
            Some(Value::String(t)) => t.trim().parse().map_err(|_| bad("settings.voltage"))?,
            Some(x) if x.is_number() => uint(Some(x), "settings.voltage", 208, 1000)?,
            _ => 208,
        };
        s.breaker_amps = uint(v.get("breakerAmps"), "settings.breakerAmps", 20, 1000)?;
        s.derate_pct = um(v.get("derate"), "settings.derate", 100.0, 0.8)?.clamp(1, 100) as u32;
        s.three_phase = flag(v.get("threePhase"), true);
        s.socapex = flag(v.get("socapex"), false);
        s.units = if string(v.get("units")) == "metric" {
            UnitSystem::Metric
        } else {
            UnitSystem::Imperial
        };
        s.cable_lengths = flag(v.get("cableLengths"), true);
        s.cable_slack_percent = uint(
            v.get("cableSlackPercent"),
            "settings.cableSlackPercent",
            10,
            1000,
        )?;
        s.cable_service_loop = Length::from_um(
            um(
                v.get("cableServiceLoop"),
                "settings.cableServiceLoop",
                1.0e6,
                1.0,
            )?
            .max(0),
        );
        if string(v.get("powerBasis")) == "typical" {
            rep.skipped.push("settings.powerBasis (typical)".into());
        }
        if let Some(stock) = v.get("cableStock").and_then(Value::as_object) {
            let metric = s.units == UnitSystem::Metric;
            let unit = if metric { 1_000_000.0 } else { 304_800.0 };
            for (k, list) in stock {
                let medium = match k.as_str() {
                    "Cat" | "cat" => Some(CableMedium::Cat),
                    _ => None,
                };
                let lens: Vec<Length> = arr(Some(list))
                    .iter()
                    .filter_map(Value::as_f64)
                    .filter(|f| f.is_finite() && *f > 0.0 && *f < 100_000.0)
                    .map(|f| Length::from_um((f * unit).round() as i64))
                    .collect();
                match medium {
                    Some(m) if !lens.is_empty() => {
                        p.cable_stock.insert(m, lens);
                    }
                    _ => rep.skipped.push(format!("settings.cableStock.{k}")),
                }
            }
        }
    }
    p.settings = s;

    // Panel types: ids by file order.
    let mut panel_ix: BTreeMap<String, usize> = BTreeMap::new();
    for (i, pt) in arr(root.get("panelTypes")).iter().enumerate() {
        let path = format!("panelTypes[{i}]");
        let sp = pt.get("spec").ok_or_else(|| bad(&path))?;
        panel_ix.insert(string(pt.get("id")), i);
        p.panel_types.push(PanelSpec {
            mfr: string(sp.get("mfr")),
            name: string(sp.get("name")),
            px_w: uint(sp.get("pxW"), &path, 1, 100_000)?,
            px_h: uint(sp.get("pxH"), &path, 1, 100_000)?,
            width: Length::from_um(um(sp.get("mmW"), &path, 1000.0, 500.0)?.max(0)),
            height: Length::from_um(um(sp.get("mmH"), &path, 1000.0, 500.0)?.max(0)),
            depth: Length::from_um(um(sp.get("mmD"), &path, 1000.0, 0.0)?.max(0)),
            grams: um(sp.get("kg"), &path, 1000.0, 0.0)?.clamp(0, 10_000_000) as u32,
            w_max: uint(sp.get("wMax"), &path, 0, 1_000_000)?,
            w_avg: uint(sp.get("wAvg"), &path, 0, 1_000_000)?,
            max_per_port: uint(sp.get("maxPerPort"), &path, 0, 1_000_000)?,
            max_per_power_link: uint(sp.get("maxPerPowerLink"), &path, 0, 1_000_000)?,
            verified: sp.get("verified").and_then(Value::as_bool),
        });
    }

    // Inputs (media servers etc.).
    let mut server_id: BTreeMap<String, u32> = BTreeMap::new();
    for (i, sv) in arr(root.get("servers")).iter().enumerate() {
        let path = format!("servers[{i}]");
        let id = i as u32 + 1;
        server_id.insert(string(sv.get("id")), id);
        let kind = match string(sv.get("kind")).as_str() {
            "computer" => InputKind::Computer,
            "switcher" => InputKind::Switcher,
            "sdi" => InputKind::Sdi,
            "other" => InputKind::Other,
            _ => InputKind::MediaServer,
        };
        let mut m = MediaServer::new(id, &string(sv.get("name")), kind);
        let outs = arr(sv.get("outputs"));
        if !outs.is_empty() {
            m.outputs = outs
                .iter()
                .map(|o| {
                    Ok(VideoOutput {
                        w: uint(o.get("w"), &path, 1920, 100_000)?,
                        h: uint(o.get("h"), &path, 1080, 100_000)?,
                        hz_mhz: um(o.get("hz"), &path, 1000.0, 60.0)?.clamp(1, 1_000_000) as u32,
                    })
                })
                .collect::<R<_>>()?;
        }
        m.mosaic_cols = uint(sv.get("mosaicCols"), &path, m.mosaic_cols, 1000)?.max(1);
        m.mosaic_rows = uint(sv.get("mosaicRows"), &path, m.mosaic_rows, 1000)?.max(1);
        p.servers.push(m);
    }

    // Processors.
    let by_model: BTreeMap<&'static str, ProcessorSpec> =
        catalog::processors().into_iter().collect();
    let mut proc_id: BTreeMap<String, u32> = BTreeMap::new();
    for (i, pr) in arr(root.get("processors")).iter().enumerate() {
        let path = format!("processors[{i}]");
        let id = i as u32 + 1;
        proc_id.insert(string(pr.get("id")), id);
        let model = string(pr.get("model"));
        let spec = if let Some(profile) = pr.get("profile").filter(|v| v.is_object()) {
            spec_of(profile, &path)?
        } else if let Some(s) = by_model.get(model.as_str()) {
            s.clone()
        } else {
            rep.unknown_models.push(model.clone());
            catalog::custom_processor()
        };
        p.processors.push(Processor {
            id,
            name: string(pr.get("name")),
            number: pr
                .get("number")
                .and_then(Value::as_str)
                .map_or_else(|| id.to_string(), str::to_string),
            spec,
            input_w: uint(pr.get("inputW"), &path, 3840, 1_000_000)?,
            input_h: uint(pr.get("inputH"), &path, 2160, 1_000_000)?,
            distros: uint(pr.get("distros"), &path, 0, 1000)?,
            auto_distros: flag(pr.get("autoDistros"), false),
            backup: flag(pr.get("backup"), false),
            port_pixels_override: int(pr.get("portPixelsOverride"), &path, 0, 0, 4_000_000_000)?
                as u64,
            receiving_card: string(pr.get("receivingCard")),
            use_fiber: flag(pr.get("useFiber"), false),
            fiber_backup: flag(pr.get("fiberBackup"), false),
            source: pr
                .get("sourceID")
                .and_then(Value::as_str)
                .and_then(|u| server_id.get(u).copied()),
            source_output: uint(pr.get("sourceOutput"), &path, 0, 10_000)? as usize,
        });
    }

    // Walls.
    let wall_ix: BTreeMap<String, usize> = arr(root.get("walls"))
        .iter()
        .enumerate()
        .map(|(i, w)| (string(w.get("id")), i))
        .collect();
    let mut zone_seq = 0u32;
    for (i, w) in arr(root.get("walls")).iter().enumerate() {
        let path = format!("walls[{i}]");
        let cols = uint(w.get("cols"), &path, 1, 4096)?.max(1);
        let rows = uint(w.get("rows"), &path, 1, 4096)?.max(1);
        let panel_type = w
            .get("panelTypeID")
            .and_then(Value::as_str)
            .and_then(|u| panel_ix.get(u).copied())
            .unwrap_or(0);
        let mut wall = Wall::new(&string(w.get("name")), panel_type, cols, rows);
        wall.code = string(w.get("code"));
        if let Some(c) = w.get("colorHex").and_then(Value::as_str) {
            wall.color_hex = c.trim_start_matches('#').to_string();
        }
        wall.disabled = cells(w.get("disabled"), &path)?
            .into_iter()
            .filter(|c| c.c < cols && c.r < rows)
            .collect();
        wall.flown = string(w.get("rigging")) == "flown";
        wall.extra_grams_per_panel =
            um(w.get("extraKgPerPanel"), &path, 1000.0, 0.0)?.clamp(0, 10_000_000) as u32;
        wall.processor = w
            .get("processorID")
            .and_then(Value::as_str)
            .and_then(|u| proc_id.get(u).copied());
        wall.canvas_x = int(w.get("canvasX"), &path, 0, -1_000_000, 1_000_000)?;
        wall.canvas_y = int(w.get("canvasY"), &path, 0, -1_000_000, 1_000_000)?;
        if let Some(pos) = w.get("position") {
            wall.position = [
                um(pos.get("x"), &path, 1.0e6, 0.0)?,
                um(pos.get("y"), &path, 1.0e6, 0.0)?,
                um(pos.get("z"), &path, 1.0e6, 0.0)?,
            ];
        }
        let deg = |k: &str| -> R<i32> {
            Ok(um(w.get(k), &path, 1000.0, 0.0)?.clamp(-720_000, 720_000) as i32)
        };
        wall.yaw_mdeg = deg("yaw")?;
        wall.pitch_mdeg = deg("pitch")?;
        wall.roll_mdeg = deg("roll")?;
        let angles = |k: &str, n: u32| -> R<Vec<i32>> {
            let mut out: Vec<i32> = arr(w.get(k))
                .iter()
                .map(|a| Ok(um(Some(a), &path, 1000.0, 0.0)?.clamp(-180_000, 180_000) as i32))
                .collect::<R<_>>()?;
            out.resize(n.saturating_sub(1) as usize, 0);
            Ok(out)
        };
        wall.col_angles = angles("colAngles", cols)?;
        wall.row_angles = angles("rowAngles", rows)?;
        if let Some(a) = w.get("attach").filter(|a| a.is_object()) {
            let edge = match string(a.get("edge")).as_str() {
                "left" => Edge::Left,
                "top" => Edge::Top,
                _ => Edge::Right,
            };
            let parent = a
                .get("wallID")
                .and_then(Value::as_str)
                .and_then(|u| wall_ix.get(u).copied());
            if let Some(parent) = parent {
                let off = num(a.get("offset"), &path, 0.0)?;
                wall.attach = Some(Attachment {
                    parent,
                    edge,
                    offset_cols: if edge == Edge::Top {
                        off.round() as i32
                    } else {
                        0
                    },
                    offset: if edge == Edge::Top {
                        Length::ZERO
                    } else {
                        Length::from_um((off * 1.0e6).round().max(0.0) as i64)
                    },
                    angle_mdeg: um(a.get("angle"), &path, 1000.0, 0.0)?.clamp(-180_000, 180_000)
                        as i32,
                });
            } else {
                rep.skipped
                    .push(format!("{path}.attach (unknown parent wall)"));
            }
        }
        for r in arr(w.get("rigHardware")) {
            wall.rig.push(RigItem {
                name: string(r.get("name")),
                every: uint(r.get("every"), &path, 2, 10_000)?.max(1),
                per_point: uint(r.get("perPoint"), &path, 1, 10_000)?,
                grams: um(r.get("kg"), &path, 1000.0, 0.0)?.clamp(0, 10_000_000) as u32,
                columns: match r.get("columns") {
                    Some(c) if c.is_array() => Some(
                        arr(Some(c))
                            .iter()
                            .map(|x| uint(Some(x), &path, 0, 100_000))
                            .collect::<R<_>>()?,
                    ),
                    _ => None,
                },
            });
        }
        // Older range-based splits are converted by ledwalltool on edit; here they are reported.
        if w.get("split").is_some_and(|s| !s.is_null()) {
            rep.skipped.push(format!(
                "{path}.split (older split format; reassign panels)"
            ));
        }
        for z in arr(w.get("zones")) {
            zone_seq += 1;
            wall.zones.push(WallZone {
                id: zone_seq,
                processor: z
                    .get("processorID")
                    .and_then(Value::as_str)
                    .and_then(|u| proc_id.get(u).copied()),
                canvas_x: int(z.get("canvasX"), &path, 0, -1_000_000, 1_000_000)?,
                canvas_y: int(z.get("canvasY"), &path, 0, -1_000_000, 1_000_000)?,
                cells: cells(z.get("cells"), &path)?
                    .into_iter()
                    .filter(|c| c.c < cols && c.r < rows)
                    .collect(),
            });
        }
        if let Some(c) = w.get("comp").filter(|c| c.is_object()) {
            wall.comp = Some(CompPlacement {
                x: int(c.get("x"), &path, 0, -1_000_000, 1_000_000)?,
                y: int(c.get("y"), &path, 0, -1_000_000, 1_000_000)?,
                hidden: flag(c.get("hidden"), false),
            });
        }
        wall.data = wiring(w.get("data"), &path)?;
        wall.power = wiring(w.get("power"), &path)?;
        if w.get("colorHex2").is_some_and(|c| !c.is_null()) {
            rep.skipped
                .push(format!("{path}.colorHex2 (second screen color)"));
        }
        p.walls.push(wall);
    }

    // Comp.
    if let Some(c) = root.get("comp") {
        p.comp = CompSettings {
            width: uint(c.get("width"), "comp.width", 3840, 100_000)?.max(1),
            height: uint(c.get("height"), "comp.height", 2160, 100_000)?.max(1),
        };
    }

    // Placed equipment.
    for (i, e) in arr(root.get("equipment")).iter().enumerate() {
        let path = format!("equipment[{i}]");
        let kind = e.get("kind").ok_or_else(|| bad(&path))?;
        let pid = |k: &Value| {
            k.get("_0")
                .and_then(Value::as_str)
                .and_then(|u| proc_id.get(u).copied())
        };
        let kind = if let Some(k) = kind.get("processor") {
            pid(k).map(EquipmentKind::Processor)
        } else if let Some(k) = kind.get("distro") {
            pid(k)
                .map(|id| EquipmentKind::Distro(id, uint(k.get("_1"), &path, 0, 1000).unwrap_or(0)))
        } else if let Some(k) = kind.get("converter") {
            pid(k).map(|id| {
                EquipmentKind::Converter(id, uint(k.get("_1"), &path, 0, 1000).unwrap_or(0))
            })
        } else if kind.get("powerDistro").is_some() || kind.as_str() == Some("powerDistro") {
            Some(EquipmentKind::PowerDistro)
        } else {
            Some(EquipmentKind::Other)
        };
        let Some(kind) = kind else {
            rep.skipped.push(format!("{path} (unknown processor)"));
            continue;
        };
        let pos = e.get("position");
        p.equipment.push(Equipment {
            kind,
            name: string(e.get("name")),
            position: [
                um(pos.and_then(|v| v.get("x")), &path, 1.0e6, 0.0)?,
                um(pos.and_then(|v| v.get("y")), &path, 1.0e6, 0.0)?,
                um(pos.and_then(|v| v.get("z")), &path, 1.0e6, 0.0)?,
            ],
            yaw_mdeg: um(e.get("yaw"), &path, 1000.0, 0.0)?.clamp(-720_000, 720_000) as i32,
            walls: arr(e.get("walls"))
                .iter()
                .filter_map(Value::as_str)
                .filter_map(|u| wall_ix.get(u).copied())
                .collect(),
        });
    }

    // Typed cable lengths, metres.
    if let Some(o) = root.get("cableOverrides").and_then(Value::as_object) {
        for (k, v) in o {
            match v
                .as_f64()
                .filter(|m| m.is_finite() && *m >= 0.0 && *m < 100_000.0)
            {
                Some(m) => {
                    p.cable_overrides
                        .insert(k.clone(), Length::from_um((m * 1.0e6).round() as i64));
                }
                None => rep.bad_overrides.push(k.clone()),
            }
        }
    }

    // What the planner does not model.
    for key in ["room", "drawing", "processorProfiles", "labelLogo"] {
        if root.get(key).is_some_and(|v| match v {
            Value::Null => false,
            Value::Array(a) => !a.is_empty(),
            _ => true,
        }) {
            rep.skipped.push(key.to_string());
        }
    }
    if !arr(root.get("labelTemplates")).is_empty() {
        rep.skipped
            .push("labelTemplates (Swift label templates are not converted)".into());
    }
    rep.project = p;
    Ok(rep)
}
