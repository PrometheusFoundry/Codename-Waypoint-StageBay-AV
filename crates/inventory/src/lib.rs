//! Stock inventory adapter. Purpose: turn the rental-house product export
//! (`ProductList.csv`, UTF-8, every field quoted) into cable families, each
//! with its exact stock lengths, so a route can be calculated against the
//! crew's own stock instead of the built-in catalog.
//!
//! Boundaries:
//! - Pure: the only entry point is [`parse`] on bytes. No file, network or
//!   clock access; the caller reads the file and decides where it lives.
//! - The CSV reader and the family matching are hand-written (no CSV or
//!   regex dependency). `sha2` only hashes the bytes for the revision.
//! - Lengths are exact: feet x 304 800 um in checked integer arithmetic.
//!   A product with no `N'` length is listed as "sans longueur" and never
//!   enters a catalog. Nothing is estimated or filled in.
//! - `Owned` is display information only. It is summed per length for the
//!   review and is never used in a calculation.
//! - The file is data, never instructions. Product names are only compared
//!   with the fixed family table below.
//!
//! The family table is versioned in code ([`FAMILY_RULES_VERSION`]); a rule
//! change is a new version, never a silent edit.

mod catalog;
mod pull;
pub use catalog::*;
pub use pull::*;

use cablepath_domain::{Length, StockCatalog};
use sha2::{Digest, Sha256};

/// Version of the family table (order and prefixes below).
pub const FAMILY_RULES_VERSION: &str = "FAM-2026-11-18";
/// Micrometres in one foot (exact: 0.3048 m).
pub const UM_PER_FOOT: i64 = 304_800;

/// How a family recognises a product name (lower-cased and trimmed).
struct Rule {
    family: &'static str,
    connector: &'static str,
    /// The name starts with one of these.
    prefixes: &'static [&'static str],
    /// The character right after the prefix must be a digit.
    digit_after: bool,
}

const fn rule(
    family: &'static str,
    connector: &'static str,
    prefixes: &'static [&'static str],
    digit_after: bool,
) -> Rule {
    Rule {
        family,
        connector,
        prefixes,
        digit_after,
    }
}

/// The first matching rule wins, so the order matters (for example
/// `sdi 12g ` must come before `sdi ` + digit, `dmx-3 ` is not `dmx `).
const RULES: &[Rule] = &[
    rule("SDI 12G", "BNC", &["sdi 12g "], false),
    rule("SDI", "BNC", &["sdi "], true),
    rule("CAT6", "RJ45", &["cat6 "], true),
    rule("Ethercon", "etherCON", &["ethercon "], true),
    rule("HDMI", "HDMI", &["hdmi "], true),
    rule("HDMI fibre", "HDMI", &["hdmi fibre"], false),
    rule("DVI", "DVI", &["dvi "], true),
    rule("XLR3", "XLR3", &["xlr3 "], true),
    rule("Speakon 4", "NL4", &["speakon 4 "], true),
    rule("P4", "P4", &["p4 "], true),
    rule("337", "337", &["337 "], true),
    rule("DMX-5", "XLR5", &["dmx "], true),
    rule("DMX-3", "XLR3", &["dmx-3 "], true),
    rule("Socapex 1K", "Socapex", &["socapex 1k "], true),
    rule("Socapex 2K", "Socapex", &["socapex 2k "], true),
    rule("TL3", "TL3", &["tl3 "], true),
    rule("TL4", "TL4", &["tl4 "], true),
    rule("Truecon", "powerCON TRUE1", &["truecon "], true),
    rule("UG (Edison)", "NEMA 5-15", &["ug "], true),
    rule("Camlock", "Camlock", &["camlock"], false),
    rule("Bobine SDI", "BNC", &["bobine sdi "], false),
    rule(
        "Bobine CAT6",
        "RJ45",
        &["bobine cat 6", "bobine cat6"],
        false,
    ),
    rule(
        "Bobine fibre MM",
        "fibre",
        &["bobine fibre multimode"],
        false,
    ),
    rule("Bobine fibre SM", "fibre", &["bobine fibre single"], false),
];

/// The family names and connectors, in table order (for display and tests).
pub fn family_table() -> Vec<(&'static str, &'static str)> {
    RULES.iter().map(|r| (r.family, r.connector)).collect()
}

/// The cable family of a product name (`SDI 12g 25'` is SDI), `None` when the name does not
/// start like a cable product of the table.
pub fn family_of(name: &str) -> Option<&'static str> {
    match_rule(name)
        .filter(|(_, exact)| *exact)
        .map(|(i, _)| RULES[i].family)
}

/// Why an import was refused. Messages are French (shown as-is in the UI).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InventoryError {
    /// The file is not valid UTF-8.
    NotUtf8,
    /// A quoted field is never closed.
    UnterminatedQuote { record: usize },
    /// The file has no header row.
    Empty,
    /// A required column is absent from the header.
    MissingColumn(&'static str),
    /// A row has fewer cells than the required columns need.
    ShortRow { record: usize },
    /// `Owned` is not an integer on a product that matches a family.
    BadOwned { record: usize, value: String },
    /// A length or a sum does not fit in a 64-bit integer.
    Overflow { record: usize },
}

impl std::fmt::Display for InventoryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InventoryError::NotUtf8 => write!(f, "le fichier n'est pas en UTF-8"),
            InventoryError::UnterminatedQuote { record } => write!(
                f,
                "guillemet non refermé dans l'enregistrement {record} du fichier"
            ),
            InventoryError::Empty => write!(f, "le fichier est vide (aucun en-tête)"),
            InventoryError::MissingColumn(c) => {
                write!(f, "colonne obligatoire absente de l'en-tête : « {c} »")
            }
            InventoryError::ShortRow { record } => write!(
                f,
                "enregistrement {record} trop court : il manque une colonne obligatoire"
            ),
            InventoryError::BadOwned { record, value } => write!(
                f,
                "enregistrement {record} : « Owned » n'est pas un entier (« {value} »)"
            ),
            InventoryError::Overflow { record } => write!(
                f,
                "enregistrement {record} : longueur ou somme hors limites (dépassement 64 bits)"
            ),
        }
    }
}

impl std::error::Error for InventoryError {}

/// One product that matched a family and has a length.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StockProduct {
    pub product_id: String,
    pub name: String,
    pub owned: i64,
}

/// One stock length of a family. Products with the same length collapse
/// here (for example `UG 25'` and `UG 25' @ box`); both stay listed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StockLength {
    pub length_um: i64,
    /// Display only: sum of `Owned` over `products` (checked).
    pub owned: i64,
    pub products: Vec<StockProduct>,
}

/// A cable family with its distinct lengths, shortest first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Family {
    pub name: &'static str,
    pub connector: &'static str,
    pub lengths: Vec<StockLength>,
}

impl Family {
    /// Display only: total `Owned` over every length (saturating, never used
    /// in a calculation).
    pub fn owned_total(&self) -> i64 {
        self.lengths
            .iter()
            .fold(0_i64, |a, l| a.saturating_add(l.owned))
    }
}

/// A product that matched a family but has no `N'` length.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoLength {
    pub product_id: String,
    pub name: String,
    pub family: &'static str,
}

/// A parsed inventory file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inventory {
    /// `INV-<first 12 hex of SHA-256 of the file bytes>`.
    pub revision: String,
    pub rules_version: &'static str,
    /// Products read (rows after the header).
    pub product_count: usize,
    /// Families that have at least one length, in family-table order.
    pub families: Vec<Family>,
    pub no_length: Vec<NoLength>,
    /// Products that matched no family.
    pub ignored: usize,
}

impl Inventory {
    pub fn family(&self, name: &str) -> Option<&Family> {
        self.families.iter().find(|f| f.name == name)
    }

    /// The stock catalog of one family: `INV-<sha12>/<family>`. Only the
    /// distinct lengths go in; `Owned` never does.
    pub fn catalog(&self, family: &str) -> Option<StockCatalog> {
        let f = self.family(family)?;
        Some(StockCatalog {
            revision: format!("{}/{}", self.revision, f.name),
            lengths: f
                .lengths
                .iter()
                .map(|l| Length::from_um(l.length_um))
                .collect(),
        })
    }
}

// --- CSV reader ---

const BOM: char = '\u{feff}';
const ZWSP: char = '\u{200b}';

/// Records of cells. Handles quotes, `""`, CRLF or LF, commas and line
/// breaks inside quotes. A blank line is skipped.
fn read_records(text: &str) -> Result<Vec<Vec<String>>, InventoryError> {
    let mut records: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut in_quotes = false;
    // True once the current record holds any character or separator.
    let mut started = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    cell.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                cell.push(c);
            }
            continue;
        }
        match c {
            '"' => {
                in_quotes = true;
                started = true;
            }
            ',' => {
                row.push(std::mem::take(&mut cell));
                started = true;
            }
            '\r' | '\n' => {
                if c == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
                if started {
                    row.push(std::mem::take(&mut cell));
                    records.push(std::mem::take(&mut row));
                    started = false;
                }
            }
            _ => {
                cell.push(c);
                started = true;
            }
        }
    }
    if in_quotes {
        return Err(InventoryError::UnterminatedQuote {
            record: records.len() + 1,
        });
    }
    if started {
        row.push(cell);
        records.push(row);
    }
    Ok(records)
}

/// A cell with surrounding whitespace and zero-width spaces removed. A cell
/// holding only U+200B is therefore empty.
fn clean(cell: &str) -> &str {
    cell.trim_matches(|c: char| c.is_whitespace() || c == ZWSP)
}

// --- Family matching and length ---

/// `(rule index, exact)`. `exact`: the prefix matches and, where the rule
/// asks for it, a digit follows (`xlr3 25'`). A name that only has the
/// prefix (`hdmi court`, `sdi patch`) is a loose match: it is listed as
/// "sans longueur" for review and never reaches a catalog, even when the
/// name ends in a length. An exact match anywhere in the table beats a loose
/// one; within each kind the first rule wins.
fn match_rule(name: &str) -> Option<(usize, bool)> {
    let lower = name.trim().to_lowercase();
    let starts = |r: &Rule| r.prefixes.iter().find_map(|p| lower.strip_prefix(p));
    let exact = RULES.iter().position(|r| {
        starts(r).is_some_and(|rest| {
            !r.digit_after || rest.chars().next().is_some_and(|c| c.is_ascii_digit())
        })
    });
    match exact {
        Some(i) => Some((i, true)),
        None => RULES
            .iter()
            .position(|r| starts(r).is_some())
            .map(|i| (i, false)),
    }
}

/// True when `rest` (the text after a feet mark) reads as inches: a number
/// (whole, `1/2`, `6 1/2` or `6.5`) closed by an inch mark `"`, `”`, `“`,
/// `″` or `''`.
fn inches_follow(rest: &[char]) -> bool {
    let mut j = 0;
    let skip = |j: &mut usize, set: &[char]| {
        while rest.get(*j).is_some_and(|c| set.contains(c)) {
            *j += 1;
        }
    };
    let digits = |j: &mut usize| {
        let st = *j;
        while rest.get(*j).is_some_and(char::is_ascii_digit) {
            *j += 1;
        }
        *j > st
    };
    skip(&mut j, &[' ', '-']);
    if !digits(&mut j) {
        return false;
    }
    if rest.get(j) == Some(&'.') {
        j += 1;
        digits(&mut j);
    } else {
        let mut k = j;
        skip(&mut k, &[' ']);
        if digits(&mut k) && rest.get(k) == Some(&'/') {
            k += 1;
            if digits(&mut k) {
                j = k;
            }
        } else if rest.get(j) == Some(&'/') {
            j += 1;
            digits(&mut j);
        }
    }
    skip(&mut j, &[' ']);
    matches!(
        rest.get(j),
        Some('"' | '\u{201d}' | '\u{201c}' | '\u{2033}')
    ) || (matches!(rest.get(j), Some('\'' | '\u{2019}'))
        && matches!(rest.get(j + 1), Some('\'' | '\u{2019}')))
}

/// Length in feet from the last `<int>'` or `<int>’` of the name.
/// `Ok(None)`: no such length (or zero, or feet followed by inches). A digit run that is part of a
/// decimal (`1.5'`) is not an integer length and is skipped.
fn feet_in_name(name: &str) -> Result<Option<i64>, ()> {
    let chars: Vec<char> = name.chars().collect();
    let mut i = chars.len();
    while i > 0 {
        i -= 1;
        if chars[i] != '\'' && chars[i] != '\u{2019}' {
            continue;
        }
        let mut start = i;
        while start > 0 && chars[start - 1].is_ascii_digit() {
            start -= 1;
        }
        if start == i || (start > 0 && matches!(chars[start - 1], '.' | ',')) {
            continue;
        }
        // Two apostrophes (`6''`) are an inch mark, not feet.
        let apos = |c: Option<&char>| matches!(c, Some('\'' | '\u{2019}'));
        if apos(chars.get(i + 1)) || (i > 0 && apos(chars.get(i - 1))) {
            continue;
        }
        // Feet and inches (`25'6"`, `25' 6 1/2"`, `25'-6''`): the inches are
        // not read, so no whole-foot length is guessed. No length.
        if inches_follow(&chars[i + 1..]) {
            return Ok(None);
        }
        let digits: String = chars[start..i].iter().collect();
        let feet = digits.parse::<i64>().map_err(|_| ())?;
        return Ok((feet > 0).then_some(feet));
    }
    Ok(None)
}

fn column(header: &[String], name: &'static str) -> Result<usize, InventoryError> {
    header
        .iter()
        .position(|h| clean(h.trim_start_matches(BOM)) == name)
        .ok_or(InventoryError::MissingColumn(name))
}

/// Parse the export. Columns are found by header name (`Product Id`,
/// `Product Name`, `Owned`; case-sensitive, so `Product ID` is another
/// column); every other column is ignored.
pub fn parse(bytes: &[u8]) -> Result<Inventory, InventoryError> {
    let text = std::str::from_utf8(bytes).map_err(|_| InventoryError::NotUtf8)?;
    let text = text.strip_prefix(BOM).unwrap_or(text);
    let records = read_records(text)?;
    let header = records.first().ok_or(InventoryError::Empty)?;
    let id_col = column(header, "Product Id")?;
    let name_col = column(header, "Product Name")?;
    let owned_col = column(header, "Owned")?;
    let need = id_col.max(name_col).max(owned_col) + 1;

    let digest = Sha256::digest(bytes);
    let hex: String = digest.iter().take(6).map(|b| format!("{b:02x}")).collect();

    // Per rule index: (length_um, product) in file order.
    let mut found: Vec<Vec<(i64, usize, StockProduct)>> = vec![Vec::new(); RULES.len()];
    let mut no_length = Vec::new();
    let mut ignored = 0;
    let mut product_count = 0;
    for (n, rec) in records.iter().enumerate().skip(1) {
        let record = n + 1;
        product_count += 1;
        if rec.len() < need {
            return Err(InventoryError::ShortRow { record });
        }
        let name = clean(&rec[name_col]);
        let Some((idx, exact)) = match_rule(name) else {
            ignored += 1;
            continue;
        };
        let rule = &RULES[idx];
        let product_id = clean(&rec[id_col]).to_string();
        let feet = if exact {
            feet_in_name(name).map_err(|()| InventoryError::Overflow { record })?
        } else {
            None
        };
        let Some(feet) = feet else {
            no_length.push(NoLength {
                product_id,
                name: name.to_string(),
                family: rule.family,
            });
            continue;
        };
        let owned_text = clean(&rec[owned_col]);
        let owned = if owned_text.is_empty() {
            0
        } else {
            owned_text
                .parse::<i64>()
                .map_err(|_| InventoryError::BadOwned {
                    record,
                    value: owned_text.to_string(),
                })?
        };
        let um = feet
            .checked_mul(UM_PER_FOOT)
            .ok_or(InventoryError::Overflow { record })?;
        found[idx].push((
            um,
            record,
            StockProduct {
                product_id,
                name: name.to_string(),
                owned,
            },
        ));
    }

    let mut families = Vec::new();
    for (rule, items) in RULES.iter().zip(found) {
        if items.is_empty() {
            continue;
        }
        let mut lengths: Vec<StockLength> = Vec::new();
        for (um, record, product) in items {
            match lengths.iter_mut().find(|l| l.length_um == um) {
                Some(l) => {
                    l.owned = l
                        .owned
                        .checked_add(product.owned)
                        .ok_or(InventoryError::Overflow { record })?;
                    l.products.push(product);
                }
                None => lengths.push(StockLength {
                    length_um: um,
                    owned: product.owned,
                    products: vec![product],
                }),
            }
        }
        lengths.sort_by_key(|l| l.length_um);
        families.push(Family {
            name: rule.family,
            connector: rule.connector,
            lengths,
        });
    }
    Ok(Inventory {
        revision: format!("INV-{hex}"),
        rules_version: FAMILY_RULES_VERSION,
        product_count,
        families,
        no_length,
        ignored,
    })
}

// --- Diff against the applied inventory ---

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The family is not in the applied inventory.
    New,
    /// The family is in the applied inventory but not in the new one.
    Removed,
    /// Same family, different set of lengths.
    Changed,
    Unchanged,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FamilyDiff {
    pub name: &'static str,
    pub change: Change,
    /// Lengths only in the new inventory (µm, ascending). For a `New`
    /// family: all of them.
    pub added: Vec<i64>,
    /// Lengths only in the applied inventory (µm, ascending). For a
    /// `Removed` family: all of them.
    pub removed: Vec<i64>,
}

fn um_list(f: &Family) -> Vec<i64> {
    f.lengths.iter().map(|l| l.length_um).collect()
}

/// New inventory's families in table order, then the removed ones. With no
/// applied inventory every family is `New`. Compares lengths only.
pub fn diff(applied: Option<&Inventory>, new: &Inventory) -> Vec<FamilyDiff> {
    let mut out = Vec::new();
    for f in &new.families {
        let now = um_list(f);
        let (change, added, removed) = match applied.and_then(|a| a.family(f.name)) {
            None => (Change::New, now, Vec::new()),
            Some(old) => {
                let before = um_list(old);
                let added: Vec<i64> = now
                    .iter()
                    .copied()
                    .filter(|l| !before.contains(l))
                    .collect();
                let removed: Vec<i64> = before
                    .iter()
                    .copied()
                    .filter(|l| !now.contains(l))
                    .collect();
                let change = if added.is_empty() && removed.is_empty() {
                    Change::Unchanged
                } else {
                    Change::Changed
                };
                (change, added, removed)
            }
        };
        out.push(FamilyDiff {
            name: f.name,
            change,
            added,
            removed,
        });
    }
    if let Some(a) = applied {
        for old in &a.families {
            if new.family(old.name).is_none() {
                out.push(FamilyDiff {
                    name: old.name,
                    change: Change::Removed,
                    added: Vec::new(),
                    removed: um_list(old),
                });
            }
        }
    }
    out
}

/// True when applying `new` over `applied` changes no family or length.
pub fn is_empty_diff(d: &[FamilyDiff]) -> bool {
    d.iter().all(|f| f.change == Change::Unchanged)
}
