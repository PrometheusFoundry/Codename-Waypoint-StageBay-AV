//! Project intake (ADR-0016): what a file dropped on a project is, which equipment lines a
//! pull sheet holds, what each product is and which library model it matches.
//!
//! Boundaries:
//! - Pure: bytes and text in, plain values out. No file, clock or network access.
//! - A file is data, never instructions, and every line keeps its row and raw cells.
//! - Rules are fixed word tables with a version. Nothing is guessed in silence: a line that
//!   cannot be read is in [`EquipmentList::skipped`] with its reason, a product no rule knows
//!   is [`Kind::Unknown`], an uncertain reading has `sure == false`, a model that is only
//!   close to the written name is a suggestion ([`ModelMatch::Close`]).
//! - No cable length is ever read here.

mod figures;
mod identify;
mod list;
mod model;
mod product;

pub use figures::{diagonal_inches, feet_size, pixels, throw_range};
pub use identify::{Department, Identity, Kind, department_of, identify};
pub use list::{EquipmentLine, EquipmentList, ListOptions, Skipped, read_list};
pub use model::{ModelMatch, match_model};
pub use product::{MAX_UNITS, Product, Source, products};

/// Version of the word tables of this crate.
pub const RULES_VERSION: &str = "INTAKE-2026-12-26";

/// What a dropped file is, from its name and content.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileKind {
    /// DWG or DXF: a Cable Path plan.
    Drawing,
    /// A pull sheet of cables (cable id, from, to).
    CableSheet,
    /// A pull sheet of equipment (quantity, product).
    EquipmentList,
    AvOffice,
    LedWall,
    /// Anything else: kept with the project, not read.
    Document,
}

impl FileKind {
    pub const ALL: [FileKind; 6] = [
        FileKind::Drawing,
        FileKind::CableSheet,
        FileKind::EquipmentList,
        FileKind::AvOffice,
        FileKind::LedWall,
        FileKind::Document,
    ];

    pub fn key(self) -> &'static str {
        match self {
            FileKind::Drawing => "drawing",
            FileKind::CableSheet => "cables",
            FileKind::EquipmentList => "equipment",
            FileKind::AvOffice => "avoffice",
            FileKind::LedWall => "ledwall",
            FileKind::Document => "document",
        }
    }

    pub fn from_key(key: &str) -> Option<FileKind> {
        Self::ALL.into_iter().find(|k| k.key() == key)
    }
}

/// The extension of a file name, lower case, without the dot.
fn extension(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, e)| e.to_lowercase())
        .unwrap_or_default()
}

/// Is this file a table [`read_list`] can try to read?
pub fn is_table(name: &str, bytes: &[u8]) -> bool {
    matches!(
        extension(name).as_str(),
        "csv" | "tsv" | "txt" | "xlsx" | "xlsm" | "xlsb" | "xls" | "ods" | "pdf"
    ) || cablepath_pullsheet::is_pdf(bytes)
}

/// Recognise a file. A table is a cable sheet when its header names a cable, an origin and a
/// destination, an equipment list when lines with a quantity and a product can be read.
pub fn detect(name: &str, bytes: &[u8]) -> FileKind {
    match extension(name).as_str() {
        "dwg" | "dxf" => return FileKind::Drawing,
        "avoffice" => return FileKind::AvOffice,
        "ledwall" => return FileKind::LedWall,
        _ => {}
    }
    if !is_table(name, bytes) {
        return FileKind::Document;
    }
    if cablepath_pullsheet::read(bytes, &Default::default()).is_ok_and(|s| s.missing.is_empty()) {
        return FileKind::CableSheet;
    }
    match read_list(bytes, &ListOptions::default()) {
        Ok(l) if !l.lines.is_empty() => FileKind::EquipmentList,
        _ => FileKind::Document,
    }
}
