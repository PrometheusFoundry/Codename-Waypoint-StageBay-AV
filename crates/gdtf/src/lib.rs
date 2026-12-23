//! GDTF (General Device Type Format, DIN SPEC 15800) reader.
//!
//! Pure: bytes in, plain structs out, no file or network access. A `.gdtf`
//! file is a ZIP whose `description.xml` describes one fixture type. Only that
//! entry is read; nothing is extracted to disk, so entry names cannot escape
//! anywhere. Raw values are kept as the file spelled them (`raw_*` fields,
//! `properties`) next to the typed ones, so a later review can see exactly
//! what was parsed.
//!
//! Behaviour follows the public format and the field names read by the MIT
//! Python library `pygdtf` 1.4.5 (see `docs/third-party/pygdtf-NOTICE.md`).
//! Tested only against synthetic fixtures, not real manufacturer files.

use std::collections::BTreeMap;
use std::io::{Cursor, Read};

use quick_xml::events::Event;
use sha2::{Digest, Sha256};

/// Limits applied to every file. Hostile or broken archives fail early.
pub const MAX_ARCHIVE_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_ENTRIES: usize = 4096;
pub const MAX_DESCRIPTION_BYTES: u64 = 16 * 1024 * 1024;
pub const MAX_XML_DEPTH: usize = 64;
pub const MAX_XML_NODES: usize = 500_000;

#[derive(Debug, Clone, PartialEq)]
pub enum GdtfError {
    TooLarge { bytes: usize },
    NotAZip(String),
    TooManyEntries(usize),
    MissingDescription,
    MissingEntry(String),
    EntryTooLarge { limit: u64 },
    DescriptionTooLarge,
    Xml(String),
    DoctypeNotAllowed,
    TooDeep,
    TooManyNodes,
    NoFixtureType,
}

impl std::fmt::Display for GdtfError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLarge { bytes } => write!(
                f,
                "file is {bytes} bytes, over the {MAX_ARCHIVE_BYTES} limit"
            ),
            Self::NotAZip(e) => write!(f, "not a readable ZIP archive: {e}"),
            Self::TooManyEntries(n) => {
                write!(f, "archive has {n} entries, over the {MAX_ENTRIES} limit")
            }
            Self::MissingEntry(n) => write!(f, "archive has no entry {n}"),
            Self::EntryTooLarge { limit } => write!(f, "entry is over {limit} bytes uncompressed"),
            Self::MissingDescription => write!(f, "archive has no description.xml"),
            Self::DescriptionTooLarge => write!(
                f,
                "description.xml is over {MAX_DESCRIPTION_BYTES} bytes uncompressed"
            ),
            Self::Xml(e) => write!(f, "description.xml is not valid XML: {e}"),
            Self::DoctypeNotAllowed => write!(f, "description.xml has a DOCTYPE, which is refused"),
            Self::TooDeep => write!(f, "XML nesting is deeper than {MAX_XML_DEPTH}"),
            Self::TooManyNodes => write!(f, "XML has more than {MAX_XML_NODES} elements"),
            Self::NoFixtureType => write!(f, "description.xml has no FixtureType element"),
        }
    }
}
impl std::error::Error for GdtfError {}

/// One element kept verbatim (name and attributes), for values StageBay does not type yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawElement {
    pub name: String,
    pub attrs: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    pub name: String,
    /// Metres, as the format defines them.
    pub length_m: f64,
    pub width_m: f64,
    pub height_m: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DmxChannel {
    /// The Attribute of the first logical channel (for example `Pan`, `Dimmer`), when present.
    pub attribute: Option<String>,
    pub geometry: String,
    pub raw_break: String,
    /// `None` when the file says `Overwrite` or gives no usable break.
    pub dmx_break: Option<u32>,
    pub raw_offset: String,
    /// 1-based DMX slots, most significant byte first. Empty for `None` or a missing offset.
    pub offsets: Vec<u16>,
    pub raw_default: String,
    pub raw_highlight: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DmxMode {
    pub name: String,
    pub geometry: String,
    pub channels: Vec<DmxChannel>,
    /// Highest used slot per DMX break (break number to slot count).
    pub footprint_by_break: BTreeMap<u32, u16>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FixtureType {
    pub data_version: String,
    pub name: String,
    pub short_name: String,
    pub long_name: String,
    pub manufacturer: String,
    pub description: String,
    pub fixture_type_id: String,
    pub ref_ft: String,
    pub weight_kg: Option<f64>,
    pub leg_height_m: Option<f64>,
    /// Every child of `PhysicalDescriptions/Properties`, verbatim (power, temperature, ...).
    pub properties: Vec<RawElement>,
    pub models: Vec<Model>,
    pub modes: Vec<DmxMode>,
    /// SHA-256 of the whole file as read, lowercase hex.
    pub source_sha256: String,
    /// Things that were odd but not fatal.
    pub warnings: Vec<String>,
}

// ---- minimal tree ----

/// One XML element: name, attributes, trimmed text, children. Shared with the MVR reader.
#[derive(Debug, Default)]
pub struct Node {
    pub name: String,
    pub attrs: BTreeMap<String, String>,
    pub text: String,
    pub children: Vec<Node>,
}

impl Node {
    pub fn attr(&self, k: &str) -> &str {
        self.attrs.get(k).map(String::as_str).unwrap_or("")
    }
    pub fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == name)
    }
    pub fn kids<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> {
        self.children.iter().filter(move |c| c.name == name)
    }
}

fn open_node(e: &quick_xml::events::BytesStart<'_>) -> Result<Node, GdtfError> {
    let name = e.name().as_ref().to_string();
    let mut attrs = BTreeMap::new();
    for a in e.attributes() {
        let a = a.map_err(|x| GdtfError::Xml(x.to_string()))?;
        let key = a.key.as_ref().to_string();
        let val = a
            .normalized_value(quick_xml::XmlVersion::Implicit1_0)
            .map_err(|x| GdtfError::Xml(x.to_string()))?
            .into_owned();
        attrs.insert(key, val);
    }
    Ok(Node {
        name,
        attrs,
        text: String::new(),
        children: Vec::new(),
    })
}

/// Parse an XML document with the depth, node-count and DOCTYPE limits.
pub fn parse_xml(xml: &[u8]) -> Result<Node, GdtfError> {
    let mut reader = quick_xml::Reader::from_reader(xml);
    let mut stack: Vec<Node> = Vec::new();
    let mut root: Option<Node> = None;
    let mut count = 0usize;
    loop {
        match reader
            .read_event()
            .map_err(|e| GdtfError::Xml(e.to_string()))?
        {
            Event::DocType(_) => return Err(GdtfError::DoctypeNotAllowed),
            Event::Start(e) => {
                count += 1;
                if count > MAX_XML_NODES {
                    return Err(GdtfError::TooManyNodes);
                }
                if stack.len() >= MAX_XML_DEPTH {
                    return Err(GdtfError::TooDeep);
                }
                stack.push(open_node(&e)?);
            }
            Event::Empty(e) => {
                count += 1;
                if count > MAX_XML_NODES {
                    return Err(GdtfError::TooManyNodes);
                }
                let n = open_node(&e)?;
                match stack.last_mut() {
                    Some(p) => p.children.push(n),
                    None => root = Some(n),
                }
            }
            Event::End(_) => {
                let mut n = stack
                    .pop()
                    .ok_or_else(|| GdtfError::Xml("unbalanced end tag".into()))?;
                n.text = n.text.trim().to_string();
                match stack.last_mut() {
                    Some(p) => p.children.push(n),
                    None => root = Some(n),
                }
            }
            Event::Text(t) => {
                if let Some(top) = stack.last_mut() {
                    top.text.push_str(&t.xml10_content());
                }
            }
            Event::CData(t) => {
                if let Some(top) = stack.last_mut() {
                    top.text.push_str(&t.xml10_content());
                }
            }
            Event::GeneralRef(r) => {
                // Only the five predefined entities and numeric references; no custom entities.
                let resolved = match r.resolve_char_ref() {
                    Ok(Some(c)) => c,
                    _ => match &*r {
                        "amp" => '&',
                        "lt" => '<',
                        "gt" => '>',
                        "quot" => '"',
                        "apos" => '\'',
                        other => {
                            return Err(GdtfError::Xml(format!("unknown entity &{other};")));
                        }
                    },
                };
                if let Some(top) = stack.last_mut() {
                    top.text.push(resolved);
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if !stack.is_empty() {
        return Err(GdtfError::Xml("unclosed element".into()));
    }
    root.ok_or_else(|| GdtfError::Xml("no root element".into()))
}

// ---- extraction ----

fn f64_or_none(s: &str) -> Option<f64> {
    s.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

fn parse_channel(n: &Node, warnings: &mut Vec<String>, mode: &str) -> DmxChannel {
    let raw_break = n.attr("DMXBreak").to_string();
    let dmx_break = if raw_break.is_empty() {
        Some(1) // the format's default break
    } else {
        match raw_break.trim().parse::<u32>() {
            Ok(b) if b >= 1 => Some(b),
            _ => {
                warnings.push(format!("mode {mode}: DMXBreak '{raw_break}' is not a break number; footprint ignores it"));
                None
            }
        }
    };
    let raw_offset = n.attr("Offset").to_string();
    let mut offsets = Vec::new();
    if !raw_offset.is_empty() && !raw_offset.eq_ignore_ascii_case("none") {
        for part in raw_offset.split(',') {
            match part.trim().parse::<u16>() {
                Ok(v) if (1..=512).contains(&v) => offsets.push(v),
                _ => {
                    warnings.push(format!("mode {mode}: Offset '{raw_offset}' has a slot outside 1 to 512; channel ignored in footprint"));
                    offsets.clear();
                    break;
                }
            }
        }
    }
    let attribute = n
        .child("LogicalChannel")
        .map(|l| l.attr("Attribute").to_string())
        .filter(|a| !a.is_empty());
    DmxChannel {
        attribute,
        geometry: n.attr("Geometry").to_string(),
        raw_break,
        dmx_break,
        raw_offset,
        offsets,
        raw_default: n.attr("Default").to_string(),
        raw_highlight: n.attr("Highlight").to_string(),
    }
}

fn parse_mode(n: &Node, warnings: &mut Vec<String>) -> DmxMode {
    let name = n.attr("Name").to_string();
    let mut channels = Vec::new();
    if let Some(list) = n.child("DMXChannels") {
        for c in list.kids("DMXChannel") {
            channels.push(parse_channel(c, warnings, &name));
        }
    }
    let mut footprint_by_break: BTreeMap<u32, u16> = BTreeMap::new();
    for c in &channels {
        if let (Some(b), Some(max)) = (c.dmx_break, c.offsets.iter().max()) {
            let e = footprint_by_break.entry(b).or_insert(0);
            *e = (*e).max(*max);
        }
    }
    DmxMode {
        name,
        geometry: n.attr("Geometry").to_string(),
        channels,
        footprint_by_break,
    }
}

fn extract(gdtf: &Node, sha: String) -> Result<FixtureType, GdtfError> {
    let ft = gdtf.child("FixtureType").ok_or(GdtfError::NoFixtureType)?;
    let mut warnings = Vec::new();
    let mut weight_kg = None;
    let mut leg_height_m = None;
    let mut properties = Vec::new();
    if let Some(props) = ft
        .child("PhysicalDescriptions")
        .and_then(|p| p.child("Properties"))
    {
        for c in &props.children {
            if c.name == "Weight" {
                weight_kg = f64_or_none(c.attr("Value"));
            }
            if c.name == "LegHeight" {
                leg_height_m = f64_or_none(c.attr("Value"));
            }
            properties.push(RawElement {
                name: c.name.clone(),
                attrs: c.attrs.clone(),
            });
        }
    }
    let models = ft
        .child("Models")
        .map(|m| {
            m.kids("Model")
                .map(|x| Model {
                    name: x.attr("Name").to_string(),
                    length_m: f64_or_none(x.attr("Length")).unwrap_or(0.0),
                    width_m: f64_or_none(x.attr("Width")).unwrap_or(0.0),
                    height_m: f64_or_none(x.attr("Height")).unwrap_or(0.0),
                })
                .collect()
        })
        .unwrap_or_default();
    let modes = ft
        .child("DMXModes")
        .map(|m| {
            m.kids("DMXMode")
                .map(|x| parse_mode(x, &mut warnings))
                .collect()
        })
        .unwrap_or_default();
    if ft.attr("Name").is_empty() {
        warnings.push("FixtureType has no Name".into());
    }
    Ok(FixtureType {
        data_version: gdtf.attr("DataVersion").to_string(),
        name: ft.attr("Name").to_string(),
        short_name: ft.attr("ShortName").to_string(),
        long_name: ft.attr("LongName").to_string(),
        manufacturer: ft.attr("Manufacturer").to_string(),
        description: ft.attr("Description").to_string(),
        fixture_type_id: ft.attr("FixtureTypeID").to_string(),
        ref_ft: ft.attr("RefFT").to_string(),
        weight_kg,
        leg_height_m,
        properties,
        models,
        modes,
        source_sha256: sha,
        warnings,
    })
}

/// Name of every DMX slot of a mode, for the lowest DMX break it uses, slot 1 first.
///
/// The name is the channel's `Attribute` (for example `Dimmer`, `ColorAdd_R`). Characters the
/// patch syntax cannot hold (whitespace, quote, `=`, `,`, `.`) become `-`. A 16-bit channel
/// names its second slot `<name>Fine`, a third `<name>Ultra`. Two slots with the same name get
/// a suffix `2`, `3`, ... so that a cue can address each one. A slot no channel claims is
/// `Ch<slot>`; nothing is guessed. Empty when the mode has no usable slot.
pub fn slot_names(mode: &DmxMode) -> Vec<String> {
    let Some(brk) = mode.footprint_by_break.keys().next().copied() else {
        return Vec::new();
    };
    let width = mode.footprint_by_break[&brk] as usize;
    let mut raw: Vec<Option<String>> = vec![None; width];
    for c in mode.channels.iter().filter(|c| c.dmx_break == Some(brk)) {
        let base: String = c
            .attribute
            .as_deref()
            .unwrap_or("")
            .chars()
            .map(|ch| {
                if ch.is_whitespace() || matches!(ch, '"' | '=' | ',' | '.') {
                    '-'
                } else {
                    ch
                }
            })
            .collect();
        for (k, slot) in c.offsets.iter().enumerate() {
            let i = *slot as usize - 1;
            if i >= width || raw[i].is_some() || base.is_empty() {
                continue;
            }
            raw[i] = Some(match k {
                0 => base.clone(),
                1 => format!("{base}Fine"),
                _ => format!("{base}Ultra"),
            });
        }
    }
    let mut seen: BTreeMap<String, u32> = BTreeMap::new();
    raw.into_iter()
        .enumerate()
        .map(|(i, n)| {
            let n = n.unwrap_or_else(|| format!("Ch{}", i + 1));
            let k = seen.entry(n.to_lowercase()).or_insert(0);
            *k += 1;
            if *k == 1 { n } else { format!("{n}{k}") }
        })
        .collect()
}

/// Parse a description.xml document that is already unpacked.
pub fn parse_description(xml: &[u8], source_sha256: String) -> Result<FixtureType, GdtfError> {
    let root = parse_xml(xml)?;
    extract(&root, source_sha256)
}

/// One entry read out of a ZIP held in memory (shared with the MVR reader).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZipEntry {
    /// Entry bytes; `read_zip_entry` removes trailing NUL bytes (some writers add one).
    pub data: Vec<u8>,
    /// SHA-256 of the whole archive, lowercase hex.
    pub archive_sha256: String,
    /// Names of every other safe entry, in archive order (nothing is read from them).
    pub names: Vec<String>,
    /// Unsafe entry names are listed here as warnings; they are never read.
    pub warnings: Vec<String>,
}

/// Read one named entry from a ZIP with the archive limits. Nothing is extracted to disk.
/// `Err(MissingEntry)` when the entry is absent; `Err(EntryTooLarge)` past `max_bytes`.
pub fn read_zip_entry(bytes: &[u8], entry: &str, max_bytes: u64) -> Result<ZipEntry, GdtfError> {
    let mut e = read_zip_entry_raw(bytes, entry, max_bytes)?;
    while e.data.last() == Some(&0) {
        e.data.pop();
    }
    Ok(e)
}

/// Like [`read_zip_entry`] but the bytes are returned exactly as stored. Use it for an entry
/// that is itself binary (a `.gdtf` inside an `.mvr`), where a trailing zero byte is data.
pub fn read_zip_entry_raw(
    bytes: &[u8],
    entry: &str,
    max_bytes: u64,
) -> Result<ZipEntry, GdtfError> {
    if bytes.len() > MAX_ARCHIVE_BYTES {
        return Err(GdtfError::TooLarge { bytes: bytes.len() });
    }
    let archive_sha256 = hex(&Sha256::digest(bytes));
    let mut zip =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| GdtfError::NotAZip(e.to_string()))?;
    if zip.len() > MAX_ENTRIES {
        return Err(GdtfError::TooManyEntries(zip.len()));
    }
    let mut names = Vec::new();
    let mut warnings = Vec::new();
    for name in zip.file_names().filter_map(|n| n.ok()) {
        let bad = name.starts_with('/')
            || name.starts_with('\\')
            || name.split(['/', '\\']).any(|s| s == "..");
        if bad {
            warnings.push(format!(
                "archive entry name '{name}' is unsafe; it was not read (nothing is extracted)"
            ));
        } else {
            names.push(name.to_string());
        }
    }
    let mut data = Vec::new();
    {
        let e = zip
            .by_name(entry)
            .map_err(|_| GdtfError::MissingEntry(entry.to_string()))?;
        let mut limited = e.take(max_bytes + 1);
        limited
            .read_to_end(&mut data)
            .map_err(|e| GdtfError::NotAZip(e.to_string()))?;
    }
    if data.len() as u64 > max_bytes {
        return Err(GdtfError::EntryTooLarge { limit: max_bytes });
    }
    Ok(ZipEntry {
        data,
        archive_sha256,
        names,
        warnings,
    })
}

/// Read a `.gdtf` file (ZIP) from memory.
pub fn read_gdtf(bytes: &[u8]) -> Result<FixtureType, GdtfError> {
    let e = match read_zip_entry(bytes, "description.xml", MAX_DESCRIPTION_BYTES) {
        Err(GdtfError::MissingEntry(_)) => return Err(GdtfError::MissingDescription),
        Err(GdtfError::EntryTooLarge { .. }) => return Err(GdtfError::DescriptionTooLarge),
        other => other?,
    };
    let mut ft = parse_description(&e.data, e.archive_sha256)?;
    ft.warnings.extend(e.warnings);
    Ok(ft)
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[cfg(test)]
mod tests;
