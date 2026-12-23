//! Reader for AV OFFICE `.avoffice` project files (UTF-8 JSON, `version` 1).
//!
//! Pure: bytes in, plain structs out. Nothing is executed or fetched; the file is data.
//! The format was learned from the app's manual and the key structure of one demo file
//! (ADR-0014); it is NOT a published specification, so everything here is tolerant:
//! unknown keys are counted, never dropped silently, and anything that cannot be read
//! becomes a [`Warning`] instead of a guess. Device `libraryId`s refer to a library that
//! lives inside the AV OFFICE app, so they are kept verbatim and mapped by the caller.
//! Positions are the file's own numbers (no unit conversion here). Tested on synthetic
//! files only.

use serde_json::Value;
use std::collections::BTreeSet;

pub const MAX_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_NODES: usize = 100_000;
pub const SUPPORTED_VERSION: i64 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AvOfficeError {
    TooLarge(usize),
    NotJson(String),
    NotAnObject,
    /// More nodes or edges than [`MAX_NODES`].
    TooMany(&'static str),
}
impl std::fmt::Display for AvOfficeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLarge(n) => write!(f, "file is {n} bytes, over the {MAX_BYTES} limit"),
            Self::NotJson(e) => write!(f, "not valid JSON: {e}"),
            Self::NotAnObject => write!(f, "top level is not a JSON object"),
            Self::TooMany(what) => write!(f, "too many {what}"),
        }
    }
}
impl std::error::Error for AvOfficeError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Warning {
    /// `version` missing or not [`SUPPORTED_VERSION`]; read as far as possible.
    UnsupportedVersion(Option<i64>),
    /// Edge names a node id that is not in `nodes`.
    DanglingEdge { edge: String, node: String },
    /// Rack slot names a node id that is not in `nodes`.
    DanglingRackSlot { rack: String, node: String },
    /// An entry in `nodes` or `edges` had no usable id and was skipped.
    SkippedEntry(&'static str),
    /// Two nodes share an id (the later one is kept as given, both are listed).
    DuplicateNodeId(String),
    /// Top-level keys this reader does not interpret, kept in `Project::unread_keys`.
    UnreadKeys(usize),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Info {
    pub name: String,
    pub department: String,
    pub date: String,
    pub venue: String,
    pub client: String,
    pub version: String,
    pub author: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PortData {
    pub port: String,
    pub ip: Option<String>,
    pub name: Option<String>,
    pub resolution: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Node {
    pub id: String,
    pub x: f64,
    pub y: f64,
    /// Built-in AV OFFICE library id, for example `srv-a6000`. Not resolvable here.
    pub library_id: String,
    pub label: String,
    pub section: String,
    pub ports: Vec<PortData>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Edge {
    pub id: String,
    pub source: String,
    pub source_port: String,
    pub target: String,
    pub target_port: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Slot {
    /// The device in the slot; empty for an accessory (then `library_id` names it).
    pub node_id: String,
    /// Built-in library id of an accessory slot (for example `acc-drawer3`); empty otherwise.
    pub library_id: String,
    /// 0-based from the TOP of the rack (verified against the app's own drawing code).
    pub row: i64,
    /// Side-by-side bay of a multi-bay rack, 0 when absent.
    pub bay: i64,
    /// `left` or `right` for a half-width device, empty for a full-width one.
    pub half: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Rack {
    pub id: String,
    pub name: String,
    pub units: i64,
    pub section: String,
    pub slots: Vec<Slot>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Network {
    pub id: String,
    pub name: String,
    pub prefix: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Screen {
    pub id: String,
    pub name: String,
    pub tile_id: String,
    pub cols: i64,
    pub rows: i64,
    pub removed_tiles: usize,
    pub data_tiles: usize,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Project {
    pub version: Option<i64>,
    pub info: Info,
    pub sections: Vec<String>,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub racks: Vec<Rack>,
    pub networks: Vec<Network>,
    pub screens: Vec<Screen>,
    /// Number of CADs in the file. Their content is NOT read: StageBay has no rigging
    /// drawing editor (ADR-0014, data only), so CAD objects stay in the original file.
    pub cad_count: usize,
    /// Top-level keys this reader did not interpret (sorted).
    pub unread_keys: Vec<String>,
    pub warnings: Vec<Warning>,
}

const READ_KEYS: &[&str] = &[
    "version", "info", "sections", "nodes", "edges", "racks", "networks", "screens", "cads",
];

fn s(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(x)) => x.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}
fn opt(v: Option<&Value>) -> Option<String> {
    match v {
        Some(Value::String(x)) if !x.is_empty() => Some(x.clone()),
        _ => None,
    }
}
fn arr<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

/// Parse an `.avoffice` file. The caller keeps the original bytes; this never modifies them.
pub fn parse(bytes: &[u8]) -> Result<Project, AvOfficeError> {
    if bytes.len() > MAX_BYTES {
        return Err(AvOfficeError::TooLarge(bytes.len()));
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|e| AvOfficeError::NotJson(e.to_string()))?
        .trim_start_matches('\u{feff}');
    let root: Value =
        serde_json::from_str(text).map_err(|e| AvOfficeError::NotJson(e.to_string()))?;
    let obj = root.as_object().ok_or(AvOfficeError::NotAnObject)?;
    if arr(&root, "nodes").len() > MAX_NODES {
        return Err(AvOfficeError::TooMany("nodes"));
    }
    if arr(&root, "edges").len() > MAX_NODES {
        return Err(AvOfficeError::TooMany("edges"));
    }

    let mut p = Project {
        version: root.get("version").and_then(Value::as_i64),
        ..Project::default()
    };
    if p.version != Some(SUPPORTED_VERSION) {
        p.warnings.push(Warning::UnsupportedVersion(p.version));
    }
    if let Some(i) = root.get("info") {
        p.info = Info {
            name: s(i.get("name")),
            department: s(i.get("department")),
            date: s(i.get("date")),
            venue: s(i.get("venue")),
            client: s(i.get("client")),
            version: s(i.get("version")),
            author: s(i.get("author")),
        };
    }
    p.sections = arr(&root, "sections").iter().map(|x| s(Some(x))).collect();

    let mut ids = BTreeSet::new();
    for n in arr(&root, "nodes") {
        let id = s(n.get("id"));
        if id.is_empty() {
            p.warnings.push(Warning::SkippedEntry("nodes"));
            continue;
        }
        if !ids.insert(id.clone()) {
            p.warnings.push(Warning::DuplicateNodeId(id.clone()));
        }
        let d = n.get("data").cloned().unwrap_or(Value::Null);
        let mut ports = Vec::new();
        if let Some(m) = d.get("ports").and_then(Value::as_object) {
            for (port, pv) in m {
                ports.push(PortData {
                    port: port.clone(),
                    ip: opt(pv.get("ip")),
                    name: opt(pv.get("name")),
                    resolution: opt(pv.get("resolution")),
                });
            }
        }
        p.nodes.push(Node {
            id,
            x: n.pointer("/position/x")
                .and_then(Value::as_f64)
                .unwrap_or(0.0),
            y: n.pointer("/position/y")
                .and_then(Value::as_f64)
                .unwrap_or(0.0),
            library_id: s(d.get("libraryId")),
            label: s(d.get("label")),
            section: s(d.get("section")),
            ports,
        });
    }
    for e in arr(&root, "edges") {
        let id = s(e.get("id"));
        if id.is_empty() {
            p.warnings.push(Warning::SkippedEntry("edges"));
            continue;
        }
        let edge = Edge {
            source: s(e.get("source")),
            source_port: s(e.get("sourceHandle")),
            target: s(e.get("target")),
            target_port: s(e.get("targetHandle")),
            id,
        };
        for end in [&edge.source, &edge.target] {
            if !ids.contains(end) {
                p.warnings.push(Warning::DanglingEdge {
                    edge: edge.id.clone(),
                    node: end.clone(),
                });
            }
        }
        p.edges.push(edge);
    }
    for r in arr(&root, "racks") {
        let mut rack = Rack {
            id: s(r.get("id")),
            name: s(r.get("name")),
            units: r.get("units").and_then(Value::as_i64).unwrap_or(0),
            section: s(r.get("section")),
            slots: Vec::new(),
        };
        for sl in arr(r, "slots") {
            let node_id = s(sl.get("nodeId"));
            if !node_id.is_empty() && !ids.contains(&node_id) {
                p.warnings.push(Warning::DanglingRackSlot {
                    rack: rack.name.clone(),
                    node: node_id.clone(),
                });
            }
            rack.slots.push(Slot {
                node_id,
                library_id: s(sl.get("libraryId")),
                row: sl.get("row").and_then(Value::as_i64).unwrap_or(0),
                bay: sl.get("bay").and_then(Value::as_i64).unwrap_or(0),
                half: s(sl.get("half")),
            });
        }
        p.racks.push(rack);
    }
    for n in arr(&root, "networks") {
        p.networks.push(Network {
            id: s(n.get("id")),
            name: s(n.get("name")),
            prefix: s(n.get("prefix")),
        });
    }
    for sc in arr(&root, "screens") {
        p.screens.push(Screen {
            id: s(sc.get("id")),
            name: s(sc.get("name")),
            tile_id: s(sc.get("tileId")),
            cols: sc.get("cols").and_then(Value::as_i64).unwrap_or(0),
            rows: sc.get("rows").and_then(Value::as_i64).unwrap_or(0),
            removed_tiles: arr(sc, "off").len(),
            data_tiles: sc
                .get("data")
                .and_then(Value::as_object)
                .map_or(0, |m| m.len()),
        });
    }
    p.cad_count = arr(&root, "cads").len();
    p.unread_keys = obj
        .keys()
        .filter(|k| !READ_KEYS.contains(&k.as_str()))
        .cloned()
        .collect();
    p.unread_keys.sort();
    if !p.unread_keys.is_empty() {
        p.warnings.push(Warning::UnreadKeys(p.unread_keys.len()));
    }
    Ok(p)
}
