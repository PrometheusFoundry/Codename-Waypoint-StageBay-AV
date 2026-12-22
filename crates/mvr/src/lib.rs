//! MVR (My Virtual Rig, DIN SPEC 15801) reader.
//!
//! Pure: bytes in, plain structs out. An `.mvr` file is a ZIP holding
//! `GeneralSceneDescription.xml` plus GDTF and 3D files. Only the XML entry is
//! read; the other entry names are listed so a fixture's `GDTFSpec` can be
//! matched to a `.gdtf` file by the caller. Nothing is extracted.
//!
//! Positions are kept exactly as the file gives them (raw text and parsed
//! numbers, no unit conversion, no composition of group matrices): MVR units
//! and matrix conventions must cross into StageBay's measurement service
//! through an explicit, separately tested step (ADR-0013).
//! Field names follow the MIT library `pymvr` 1.0.7 (see
//! `docs/third-party/pygdtf-NOTICE.md`). Tested only on synthetic files.

use cablepath_gdtf::{GdtfError, Node, parse_xml, read_zip_entry};

pub const MAX_SCENE_BYTES: u64 = 64 * 1024 * 1024;
const SCENE_ENTRY: &str = "GeneralSceneDescription.xml";

#[derive(Debug, Clone, PartialEq)]
pub enum MvrError {
    /// Archive or XML problem, from the shared hardened reader.
    Container(GdtfError),
    MissingScene,
    NoScene,
}

impl std::fmt::Display for MvrError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Container(e) => write!(f, "{e}"),
            Self::MissingScene => write!(f, "archive has no {SCENE_ENTRY}"),
            Self::NoScene => write!(f, "{SCENE_ENTRY} has no Scene element"),
        }
    }
}
impl std::error::Error for MvrError {}
impl From<GdtfError> for MvrError {
    fn from(e: GdtfError) -> Self {
        Self::Container(e)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Fixture,
    Truss,
    Support,
    VideoScreen,
    Projector,
    SceneObject,
}

/// Rows u, v, w and origin of the 4x3 matrix as the file wrote them: `{u}{v}{w}{o}`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix {
    pub u: [f64; 3],
    pub v: [f64; 3],
    pub w: [f64; 3],
    pub origin: [f64; 3],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    pub raw: String,
    pub dmx_break: u32,
    /// 1-based universe and slot. `None` when the text cannot be read as a valid address.
    pub universe: Option<u32>,
    pub slot: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupRef {
    pub name: String,
    pub uuid: String,
    pub raw_matrix: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub kind: Kind,
    pub uuid: String,
    pub name: String,
    pub layer: String,
    /// Enclosing groups, outermost first. The item's matrix is relative to the innermost one.
    pub groups: Vec<GroupRef>,
    pub multipatch: String,
    pub classing: String,
    pub gdtf_spec: String,
    pub gdtf_mode: String,
    pub fixture_id: String,
    pub fixture_id_numeric: Option<i64>,
    pub unit_number: Option<i64>,
    pub custom_id: Option<i64>,
    pub raw_matrix: String,
    pub matrix: Option<Matrix>,
    pub addresses: Vec<Address>,
    /// True when `gdtf_spec` names an entry that exists in the archive.
    pub gdtf_in_archive: Option<bool>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub uuid: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rig {
    pub ver_major: String,
    pub ver_minor: String,
    pub provider: String,
    pub provider_version: String,
    pub layers: Vec<Layer>,
    pub items: Vec<Item>,
    /// Names of the other entries in the archive (for matching `gdtf_spec`).
    pub archive_entries: Vec<String>,
    pub source_sha256: String,
    pub warnings: Vec<String>,
}

fn parse_matrix(raw: &str) -> Option<Matrix> {
    let cleaned: String = raw.replace("}{", ",").replace(['{', '}'], "");
    let nums: Vec<f64> = cleaned
        .split(',')
        .map(|p| p.trim().parse::<f64>())
        .collect::<Result<_, _>>()
        .ok()?;
    if nums.len() != 12 || nums.iter().any(|n| !n.is_finite()) {
        return None;
    }
    Some(Matrix {
        u: [nums[0], nums[1], nums[2]],
        v: [nums[3], nums[4], nums[5]],
        w: [nums[6], nums[7], nums[8]],
        origin: [nums[9], nums[10], nums[11]],
    })
}

fn parse_address(n: &Node) -> Address {
    let raw = n.text.clone();
    let dmx_break = n.attr("break").parse::<u32>().unwrap_or(0);
    let (universe, slot) = if let Some((u, a)) = raw.split_once('.') {
        match (u.trim().parse::<u32>(), a.trim().parse::<u16>()) {
            (Ok(u), Ok(a)) if u >= 1 && (1..=512).contains(&a) => (Some(u), Some(a)),
            _ => (None, None),
        }
    } else {
        // A single integer counts slots from 1 across universes of 512.
        match raw.trim().parse::<u64>() {
            Ok(n) if n >= 1 && n <= u32::MAX as u64 * 512 => (
                Some(((n - 1) / 512 + 1) as u32),
                Some(((n - 1) % 512 + 1) as u16),
            ),
            _ => (None, None),
        }
    };
    Address {
        raw,
        dmx_break,
        universe,
        slot,
    }
}

fn opt_i64(n: &Node, child: &str) -> Option<i64> {
    n.child(child)
        .and_then(|c| c.text.trim().parse::<i64>().ok())
}

fn kind_of(name: &str) -> Option<Kind> {
    Some(match name {
        "Fixture" => Kind::Fixture,
        "Truss" => Kind::Truss,
        "Support" => Kind::Support,
        "VideoScreen" => Kind::VideoScreen,
        "Projector" => Kind::Projector,
        "SceneObject" => Kind::SceneObject,
        _ => return None,
    })
}

struct Ctx<'a> {
    layer: &'a str,
    entries: &'a [String],
    items: &'a mut Vec<Item>,
    warnings: &'a mut Vec<String>,
}

fn walk(list: &Node, groups: &mut Vec<GroupRef>, cx: &mut Ctx<'_>, depth: usize) {
    if depth > 32 {
        cx.warnings
            .push("group nesting deeper than 32; the rest was not read".into());
        return;
    }
    for c in &list.children {
        if c.name == "GroupObject" {
            groups.push(GroupRef {
                name: c.attr("name").to_string(),
                uuid: c.attr("uuid").to_string(),
                raw_matrix: c
                    .child("Matrix")
                    .map(|m| m.text.clone())
                    .unwrap_or_default(),
            });
            if let Some(cl) = c.child("ChildList") {
                walk(cl, groups, cx, depth + 1);
            }
            groups.pop();
        } else if let Some(kind) = kind_of(&c.name) {
            let raw_matrix = c
                .child("Matrix")
                .map(|m| m.text.clone())
                .unwrap_or_default();
            let matrix = parse_matrix(&raw_matrix);
            if !raw_matrix.is_empty() && matrix.is_none() {
                cx.warnings.push(format!(
                    "{:?} '{}': Matrix '{}' is not twelve numbers; position left unset",
                    kind,
                    c.attr("name"),
                    raw_matrix
                ));
            }
            let gdtf_spec = c
                .child("GDTFSpec")
                .map(|g| g.text.clone())
                .unwrap_or_default();
            let gdtf_in_archive = (!gdtf_spec.is_empty()).then(|| cx.entries.contains(&gdtf_spec));
            let addresses: Vec<Address> = c
                .child("Addresses")
                .map(|a| a.kids("Address").map(parse_address).collect())
                .unwrap_or_default();
            for a in &addresses {
                if a.universe.is_none() {
                    cx.warnings.push(format!(
                        "{:?} '{}': address '{}' is not a valid DMX address; kept raw",
                        kind,
                        c.attr("name"),
                        a.raw
                    ));
                }
            }
            cx.items.push(Item {
                kind,
                uuid: c.attr("uuid").to_string(),
                name: c.attr("name").to_string(),
                layer: cx.layer.to_string(),
                groups: groups.clone(),
                multipatch: c.attr("multipatch").to_string(),
                classing: c
                    .child("Classing")
                    .map(|x| x.text.clone())
                    .unwrap_or_default(),
                gdtf_spec,
                gdtf_mode: c
                    .child("GDTFMode")
                    .map(|x| x.text.clone())
                    .unwrap_or_default(),
                fixture_id: c
                    .child("FixtureID")
                    .map(|x| x.text.clone())
                    .unwrap_or_default(),
                fixture_id_numeric: opt_i64(c, "FixtureIDNumeric"),
                unit_number: opt_i64(c, "UnitNumber"),
                custom_id: opt_i64(c, "CustomId"),
                raw_matrix,
                matrix,
                addresses,
                gdtf_in_archive,
            });
        }
    }
}

/// Parse an already unpacked `GeneralSceneDescription.xml`.
pub fn parse_scene(
    xml: &[u8],
    archive_entries: Vec<String>,
    source_sha256: String,
) -> Result<Rig, MvrError> {
    let root = parse_xml(xml)?;
    let scene = root.child("Scene").ok_or(MvrError::NoScene)?;
    let mut layers = Vec::new();
    let mut items = Vec::new();
    let mut warnings = Vec::new();
    if let Some(ls) = scene.child("Layers") {
        for l in ls.kids("Layer") {
            let name = l.attr("name").to_string();
            layers.push(Layer {
                uuid: l.attr("uuid").to_string(),
                name: name.clone(),
            });
            if let Some(cl) = l.child("ChildList") {
                let mut cx = Ctx {
                    layer: &name,
                    entries: &archive_entries,
                    items: &mut items,
                    warnings: &mut warnings,
                };
                walk(cl, &mut Vec::new(), &mut cx, 0);
            }
        }
    }
    Ok(Rig {
        ver_major: root.attr("verMajor").to_string(),
        ver_minor: root.attr("verMinor").to_string(),
        provider: root.attr("provider").to_string(),
        provider_version: root.attr("providerVersion").to_string(),
        layers,
        items,
        archive_entries,
        source_sha256,
        warnings,
    })
}

/// Read an `.mvr` file (ZIP) from memory.
pub fn read_mvr(bytes: &[u8]) -> Result<Rig, MvrError> {
    let e = match read_zip_entry(bytes, SCENE_ENTRY, MAX_SCENE_BYTES) {
        Err(GdtfError::MissingEntry(_)) => return Err(MvrError::MissingScene),
        other => other?,
    };
    let mut rig = parse_scene(&e.data, e.names, e.archive_sha256)?;
    rig.warnings.extend(e.warnings);
    Ok(rig)
}

#[cfg(test)]
mod tests;
