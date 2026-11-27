//! Pull sheet adapter (M2.1, CSV first). Turns a cable pull sheet exported
//! from Excel into planned cable lines: cable id, from, to, cable type,
//! notes, and the sheet's own length kept **raw, as evidence only**.
//!
//! Boundaries:
//! - Pure: [`parse`] works on bytes. No file, clock or network access.
//! - The file is data, never instructions. Cells are kept as text.
//! - A length written on the sheet is never used in a calculation: lengths
//!   come only from measured routes (CLAUDE.md). It is kept for comparison.
//! - Nothing is guessed: a header that cannot be mapped is an error naming
//!   what was expected; a row without a cable id or with a duplicate id is
//!   reported and left out, never merged.
//! - Excel in French saves "CSV (séparateur : point-virgule)" in
//!   Windows-1252. Both that and UTF-8 (with or without BOM), and the comma,
//!   semicolon and tab delimiters, are read; the preview says which.
//! - Workbooks (.xlsx, .xlsm, .xlsb, .xls, .ods; ADR-0005) are read with
//!   `calamine`: one worksheet, each cell turned into text exactly (see
//!   [`parse_workbook`]). Formulas are never evaluated: the value the file
//!   saved is read. Dates and error cells are kept as written and flagged.

use sha2::{Digest, Sha256};

/// Version of the header alias table below.
pub const MAPPING_RULES_VERSION: &str = "PS-MAP-2026-11-25";

/// Largest sheet accepted (rows after the header).
pub const MAX_ROWS: usize = 20_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PullSheetError {
    Empty,
    UnterminatedQuote {
        record: usize,
    },
    /// Required columns not found; lists what each one may be called.
    MissingColumns(Vec<String>),
    /// An explicit mapping points past the last column.
    BadMapping(String),
    TooManyRows(usize),
    /// The workbook cannot be opened or has no such worksheet.
    Workbook(String),
}

impl std::fmt::Display for PullSheetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PullSheetError::Empty => write!(f, "fichier vide : aucune ligne d'en-tête"),
            PullSheetError::UnterminatedQuote { record } => {
                write!(f, "guillemet non fermé (enregistrement {record})")
            }
            PullSheetError::MissingColumns(m) => {
                write!(f, "colonnes introuvables : {}", m.join(" ; "))
            }
            PullSheetError::BadMapping(m) => write!(f, "correspondance de colonnes invalide : {m}"),
            PullSheetError::TooManyRows(n) => {
                write!(f, "trop de lignes ({n}, limite {MAX_ROWS})")
            }
            PullSheetError::Workbook(m) => write!(f, "classeur : {m}"),
        }
    }
}

impl std::error::Error for PullSheetError {}

/// Which column (0-based) holds each field.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ColumnMapping {
    pub cable_id: usize,
    pub from: usize,
    pub to: usize,
    pub cable_type: Option<usize>,
    pub length: Option<usize>,
    pub notes: Option<usize>,
    pub description: Option<usize>,
    pub quantity: Option<usize>,
    pub event: Option<usize>,
    pub room: Option<usize>,
    pub system: Option<usize>,
}

/// One planned cable line from the sheet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SheetRow {
    /// 1-based line number in the file (header = 1).
    pub row: usize,
    pub cable_id: String,
    pub from: String,
    pub to: String,
    pub cable_type: String,
    /// The sheet's length cell, verbatim. Evidence only, never calculated.
    pub length_raw: String,
    pub notes: String,
    /// Optional columns, verbatim (spec §9). The quantity stays text here;
    /// reconciliation reads it and reports a cell that is not a count.
    pub description: String,
    pub quantity_raw: String,
    pub event: String,
    pub room: String,
    pub system: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowIssue {
    pub row: usize,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PullSheet {
    /// `PS-` + first 12 hex of the file's SHA-256.
    pub revision: String,
    /// Text encoding of a CSV, or the workbook format (`Excel (.xlsx)`...).
    pub encoding: &'static str,
    /// CSV delimiter; `None` for a workbook.
    pub delimiter: Option<char>,
    /// Worksheet read (workbooks only) and every worksheet of the file.
    pub sheet: Option<String>,
    pub sheets: Vec<String>,
    pub headers: Vec<String>,
    pub mapping: ColumnMapping,
    /// Whether the mapping was found from the headers (else given).
    pub auto_mapped: bool,
    pub rows: Vec<SheetRow>,
    pub issues: Vec<RowIssue>,
}

/// Header names (after [`normalize`]) for each field, in priority order.
const CABLE_ID: &[&str] = &[
    "cable id",
    "id cable",
    "no cable",
    "n cable",
    "numero cable",
    "numero de cable",
    "cable no",
    "cable number",
    "cable #",
    "# cable",
    "item number",
    "item no",
    "item #",
    "no item",
    "n item",
    "numero d item",
    "item",
    "cable",
    "id",
    "tag",
    "etiquette",
    "label",
    "#",
];
const FROM: &[&str] = &[
    "de",
    "from",
    "source",
    "origine",
    "depart",
    "point a",
    "equipement source",
];
const TO: &[&str] = &[
    "a",
    "to",
    "destination",
    "dest",
    "arrivee",
    "point b",
    "equipement destination",
];
const CABLE_TYPE: &[&str] = &[
    "type de cable",
    "type cable",
    "cable type",
    "type",
    "signal",
    "famille",
];
const LENGTH: &[&str] = &[
    "longueur",
    "length",
    "long",
    "len",
    "longueur ft",
    "length ft",
];
const NOTES: &[&str] = &[
    "notes",
    "note",
    "commentaire",
    "commentaires",
    "remarques",
    "comments",
    "comment",
];

const DESCRIPTION: &[&str] = &["description", "designation", "libelle", "desc"];
const QUANTITY: &[&str] = &["quantite", "qte", "qty", "quantity", "nombre", "nb"];
const EVENT: &[&str] = &["evenement", "event", "evt"];
const ROOM: &[&str] = &["salle", "room", "local", "piece"];
const SYSTEM: &[&str] = &["systeme", "system", "sys"];

/// Lower-case, accents removed, punctuation other than `#` turned into
/// spaces, spaces collapsed. `N° câble` -> `n cable`.
pub fn normalize(header: &str) -> String {
    let mut out = String::new();
    for c in header
        .trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}' || c == '\u{200b}')
        .chars()
    {
        let c = match c {
            'à' | 'â' | 'ä' | 'À' | 'Â' | 'Ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
            'î' | 'ï' | 'Î' | 'Ï' => 'i',
            'ô' | 'ö' | 'Ô' | 'Ö' => 'o',
            'ù' | 'û' | 'ü' | 'Ù' | 'Û' | 'Ü' => 'u',
            'ç' | 'Ç' => 'c',
            c => c,
        };
        let c = c.to_ascii_lowercase();
        if c.is_ascii_alphanumeric() || c == '#' {
            out.push(c);
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    out.trim().to_string()
}

fn find(headers: &[String], names: &[&str], taken: &[usize]) -> Option<usize> {
    names.iter().find_map(|n| {
        headers
            .iter()
            .enumerate()
            .find(|(i, h)| !taken.contains(i) && normalize(h) == *n)
            .map(|(i, _)| i)
    })
}

/// Map columns from the header names. Required: cable id, from, to.
pub fn auto_mapping(headers: &[String]) -> Result<ColumnMapping, PullSheetError> {
    let mut taken = Vec::new();
    let mut pick = |names: &[&str]| {
        let i = find(headers, names, &taken);
        if let Some(i) = i {
            taken.push(i);
        }
        i
    };
    // Specific names first, so "Type de câble" is not taken as the cable id.
    let cable_type = pick(CABLE_TYPE);
    let from = pick(FROM);
    let to = pick(TO);
    let length = pick(LENGTH);
    let notes = pick(NOTES);
    let description = pick(DESCRIPTION);
    let quantity = pick(QUANTITY);
    let event = pick(EVENT);
    let room = pick(ROOM);
    let system = pick(SYSTEM);
    let cable_id = pick(CABLE_ID);
    let mut missing = Vec::new();
    if cable_id.is_none() {
        missing.push("n° de câble (Câble, Cable ID, Tag, Étiquette, #)".to_string());
    }
    if from.is_none() {
        missing.push("origine (De, From, Source, Départ)".to_string());
    }
    if to.is_none() {
        missing.push("destination (À, To, Destination, Arrivée)".to_string());
    }
    match (cable_id, from, to) {
        (Some(cable_id), Some(from), Some(to)) => Ok(ColumnMapping {
            cable_id,
            from,
            to,
            cable_type,
            length,
            notes,
            description,
            quantity,
            event,
            room,
            system,
        }),
        _ => Err(PullSheetError::MissingColumns(missing)),
    }
}

/// Windows-1252 bytes 0x80..=0x9F (the rest is Latin-1).
const CP1252: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
];

fn decode(bytes: &[u8]) -> (String, &'static str) {
    match std::str::from_utf8(bytes) {
        Ok(s) => (s.trim_start_matches('\u{feff}').to_string(), "UTF-8"),
        Err(_) => (
            bytes
                .iter()
                .map(|&b| match b {
                    0x80..=0x9f => CP1252[(b - 0x80) as usize],
                    b => b as char,
                })
                .collect(),
            "Windows-1252",
        ),
    }
}

/// The delimiter with the most occurrences outside quotes on the first
/// non-empty line (`,` on a tie).
fn sniff(text: &str) -> char {
    let line = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let mut counts = [(',', 0), (';', 0), ('\t', 0)];
    let mut quoted = false;
    for c in line.chars() {
        if c == '"' {
            quoted = !quoted;
        } else if !quoted {
            for (d, n) in counts.iter_mut() {
                if c == *d {
                    *n += 1;
                }
            }
        }
    }
    counts
        .iter()
        .fold(
            (',', 0),
            |best, &(d, n)| if n > best.1 { (d, n) } else { best },
        )
        .0
}

fn read_records(text: &str, delim: char) -> Result<Vec<(usize, Vec<String>)>, PullSheetError> {
    let mut records = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut in_quotes = false;
    let mut started = false;
    let mut line = 1usize;
    let mut start_line = 1usize;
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
                if c == '\n' {
                    line += 1;
                }
                cell.push(c);
            }
            continue;
        }
        if c == '"' {
            in_quotes = true;
            started = true;
        } else if c == delim {
            row.push(std::mem::take(&mut cell));
            started = true;
        } else if c == '\r' || c == '\n' {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            if started {
                row.push(std::mem::take(&mut cell));
                records.push((start_line, std::mem::take(&mut row)));
                started = false;
            }
            line += 1;
            start_line = line;
        } else {
            cell.push(c);
            started = true;
        }
    }
    if in_quotes {
        return Err(PullSheetError::UnterminatedQuote {
            record: records.len() + 1,
        });
    }
    if started {
        row.push(cell);
        records.push((start_line, row));
    }
    Ok(records)
}

fn clean(cell: &str) -> String {
    cell.trim_matches(|c: char| c.is_whitespace() || c == '\u{200b}')
        .to_string()
}

/// A delimited text table as cleaned cells, with the line each record
/// starts on (UTF-8 with or without BOM, else Windows-1252; `,` `;` or TAB
/// sniffed from the first line). Blank records are dropped. Shared with
/// other CSV adapters (the cable library) so quoting rules stay identical.
pub fn read_table(bytes: &[u8]) -> Result<Vec<(usize, Vec<String>)>, PullSheetError> {
    let (text, _) = decode(bytes);
    let delimiter = sniff(&text);
    Ok(read_records(&text, delimiter)?
        .into_iter()
        .map(|(line, r)| (line, r.iter().map(|c| clean(c)).collect::<Vec<_>>()))
        .filter(|(_, r)| r.iter().any(|c| !c.is_empty()))
        .collect())
}

/// Read a CSV pull sheet. `mapping: None` maps columns from the headers.
pub fn parse(bytes: &[u8], mapping: Option<&ColumnMapping>) -> Result<PullSheet, PullSheetError> {
    let (text, encoding) = decode(bytes);
    let delimiter = sniff(&text);
    let records = read_records(&text, delimiter)?
        .into_iter()
        .map(|(line, r)| (line, r.iter().map(|c| clean(c)).collect::<Vec<_>>()))
        .filter(|(_, r)| r.iter().any(|c| !c.is_empty()));
    let body = parse_records(records, mapping)?;
    Ok(PullSheet {
        revision: revision(bytes, None),
        encoding,
        delimiter: Some(delimiter),
        sheet: None,
        sheets: Vec::new(),
        headers: body.headers,
        mapping: body.mapping,
        auto_mapped: body.auto_mapped,
        rows: body.rows,
        issues: body.issues,
    })
}

/// Largest worksheet width read (a pull sheet has a dozen columns).
pub const MAX_COLUMNS: usize = 256;

/// Does this look like a workbook rather than text? (ZIP or OLE header.)
pub fn is_workbook(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0])
}

/// Spreadsheet error values, as Excel and LibreOffice write them.
const ERROR_CODES: [&str; 8] = [
    "#DIV/0!", "#N/A", "#NAME?", "#NULL!", "#NUM!", "#REF!", "#VALUE!", "#DATA!",
];

/// One cell as text, exactly. Whole numbers have no decimal; other numbers
/// use Rust's shortest exact form. A date or an error cell is kept as
/// written and returns a note for the preview.
fn cell_text(cell: &calamine::Data) -> (String, Option<String>) {
    use calamine::Data;
    match cell {
        Data::Empty => (String::new(), None),
        // OpenDocument saves an error cell as its text: flag it the same.
        Data::String(s) if ERROR_CODES.contains(&s.trim()) => {
            (clean(s), Some(format!("cellule en erreur {}", s.trim())))
        }
        Data::String(s) => (clean(s), None),
        Data::Int(i) => (i.to_string(), None),
        Data::Float(f) => {
            if f.fract() == 0.0 && f.abs() < 9_007_199_254_740_992.0 {
                (format!("{}", *f as i64), None)
            } else {
                (format!("{f}"), None)
            }
        }
        Data::Bool(b) => ((if *b { "VRAI" } else { "FAUX" }).to_string(), None),
        Data::DateTime(d) => {
            let serial = format!("{}", d.as_f64());
            let note = format!("date Excel gardée en nombre de série {serial} (non convertie)");
            (serial, Some(note))
        }
        Data::DateTimeIso(s) | Data::DurationIso(s) => {
            (s.clone(), Some(format!("date « {s} » gardée telle quelle")))
        }
        Data::Error(e) => (e.to_string(), Some(format!("cellule en erreur {e}"))),
    }
}

/// A1-style column letters for a 0-based column.
fn column_letters(mut c: usize) -> String {
    let mut out = Vec::new();
    loop {
        out.push((b'A' + (c % 26) as u8) as char);
        if c < 26 {
            break;
        }
        c = c / 26 - 1;
    }
    out.iter().rev().collect()
}

/// Read one worksheet of an Excel or OpenDocument pull sheet. `sheet:
/// None` reads the first visible worksheet. Rows keep their worksheet row
/// number, so findings point at the same row in Excel.
pub fn parse_workbook(
    bytes: &[u8],
    sheet: Option<&str>,
    mapping: Option<&ColumnMapping>,
) -> Result<PullSheet, PullSheetError> {
    use calamine::{Reader, SheetType, SheetVisible, Sheets};
    let mut book = calamine::open_workbook_auto_from_rs(std::io::Cursor::new(bytes))
        .map_err(|e| PullSheetError::Workbook(format!("lecture impossible ({e})")))?;
    let format = match &book {
        Sheets::Xls(_) => "Excel 97-2003 (.xls)",
        Sheets::Xlsx(_) => "Excel (.xlsx)",
        Sheets::Xlsb(_) => "Excel binaire (.xlsb)",
        Sheets::Ods(_) => "OpenDocument (.ods)",
    };
    let worksheets: Vec<(String, bool)> = book
        .sheets_metadata()
        .iter()
        .filter(|s| s.typ == SheetType::WorkSheet)
        .map(|s| (s.name.clone(), s.visible == SheetVisible::Visible))
        .collect();
    let names: Vec<String> = worksheets.iter().map(|(n, _)| n.clone()).collect();
    let chosen = match sheet {
        Some(s) => names
            .iter()
            .find(|n| n.as_str() == s)
            .cloned()
            .ok_or_else(|| {
                PullSheetError::Workbook(format!(
                    "feuille « {s} » introuvable (feuilles : {})",
                    names.join(", ")
                ))
            })?,
        None => worksheets
            .iter()
            .find(|(_, v)| *v)
            .or(worksheets.first())
            .map(|(n, _)| n.clone())
            .ok_or_else(|| PullSheetError::Workbook("aucune feuille de calcul".into()))?,
    };
    let range = book
        .worksheet_range(&chosen)
        .map_err(|e| PullSheetError::Workbook(format!("feuille « {chosen} » illisible ({e})")))?;
    let (height, width) = range.get_size();
    if width > MAX_COLUMNS {
        return Err(PullSheetError::Workbook(format!(
            "trop de colonnes ({width}, limite {MAX_COLUMNS})"
        )));
    }
    if height > MAX_ROWS + 1 {
        return Err(PullSheetError::TooManyRows(height - 1));
    }
    let (row0, col0) = range.start().unwrap_or((0, 0));
    let mut notes: Vec<RowIssue> = Vec::new();
    let mut records = Vec::new();
    for (i, cells) in range.rows().enumerate() {
        let line = row0 as usize + i + 1;
        let mut texts = Vec::with_capacity(cells.len());
        for (j, c) in cells.iter().enumerate() {
            let (text, note) = cell_text(c);
            if let Some(n) = note {
                notes.push(RowIssue {
                    row: line,
                    message: format!("cellule {}{line} : {n}", column_letters(col0 as usize + j)),
                });
            }
            texts.push(text);
        }
        if texts.iter().any(|c| !c.is_empty()) {
            records.push((line, texts));
        }
    }
    let header_line = records.first().map(|(l, _)| *l).unwrap_or(0);
    let body = parse_records(records.into_iter(), mapping)?;
    let mut issues: Vec<RowIssue> = notes
        .into_iter()
        .filter(|n| n.row != header_line)
        .chain(body.issues)
        .collect();
    issues.sort_by_key(|i| i.row);
    Ok(PullSheet {
        revision: revision(bytes, Some(&chosen)),
        encoding: format,
        delimiter: None,
        sheet: Some(chosen),
        sheets: names,
        headers: body.headers,
        mapping: body.mapping,
        auto_mapped: body.auto_mapped,
        rows: body.rows,
        issues,
    })
}

/// `PS-` + first 12 hex of SHA-256 of the file (and the worksheet read, so
/// another worksheet of the same file is another revision).
fn revision(bytes: &[u8], sheet: Option<&str>) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    if let Some(s) = sheet {
        h.update(b"\0sheet\0");
        h.update(s.as_bytes());
    }
    let hex: String = h
        .finalize()
        .iter()
        .take(6)
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("PS-{hex}")
}

struct Body {
    headers: Vec<String>,
    mapping: ColumnMapping,
    auto_mapped: bool,
    rows: Vec<SheetRow>,
    issues: Vec<RowIssue>,
}

/// Header, mapping and lines from cleaned, non-blank records (any source).
fn parse_records(
    mut records: impl Iterator<Item = (usize, Vec<String>)>,
    mapping: Option<&ColumnMapping>,
) -> Result<Body, PullSheetError> {
    let (_, headers) = records.next().ok_or(PullSheetError::Empty)?;
    let (mapping, auto_mapped) = match mapping {
        Some(m) => {
            let width = headers.len();
            let all = [
                Some(m.cable_id),
                Some(m.from),
                Some(m.to),
                m.cable_type,
                m.length,
                m.notes,
                m.description,
                m.quantity,
                m.event,
                m.room,
                m.system,
            ];
            if let Some(bad) = all.iter().flatten().find(|i| **i >= width) {
                return Err(PullSheetError::BadMapping(format!(
                    "colonne {} (le fichier en a {width})",
                    bad + 1
                )));
            }
            (m.clone(), false)
        }
        None => (auto_mapping(&headers)?, true),
    };
    let mut rows = Vec::new();
    let mut issues = Vec::new();
    let mut seen = std::collections::BTreeMap::new();
    for (row, cells) in records {
        if rows.len() + issues.len() >= MAX_ROWS {
            return Err(PullSheetError::TooManyRows(MAX_ROWS + 1));
        }
        let get = |i: Option<usize>| {
            i.and_then(|i| cells.get(i))
                .map(|c| clean(c))
                .unwrap_or_default()
        };
        let cable_id = get(Some(mapping.cable_id));
        if cable_id.is_empty() {
            issues.push(RowIssue {
                row,
                message: "ligne sans n° de câble : ignorée".into(),
            });
            continue;
        }
        if let Some(first) = seen.get(&cable_id) {
            issues.push(RowIssue {
                row,
                message: format!(
                    "n° de câble {cable_id} en double (déjà à la ligne {first}) : ignorée"
                ),
            });
            continue;
        }
        seen.insert(cable_id.clone(), row);
        let from = get(Some(mapping.from));
        let to = get(Some(mapping.to));
        if from.is_empty() || to.is_empty() {
            issues.push(RowIssue {
                row,
                message: format!("câble {cable_id} : origine ou destination vide"),
            });
        }
        rows.push(SheetRow {
            row,
            cable_id,
            from,
            to,
            cable_type: get(mapping.cable_type),
            length_raw: get(mapping.length),
            notes: get(mapping.notes),
            description: get(mapping.description),
            quantity_raw: get(mapping.quantity),
            event: get(mapping.event),
            room: get(mapping.room),
            system: get(mapping.system),
        });
    }
    Ok(Body {
        headers,
        mapping,
        auto_mapped,
        rows,
        issues,
    })
}

/// Change of one cable line between the current sheet and a new one.
// A diff is a short list built once per preview: boxing buys nothing.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LineChange {
    Added(SheetRow),
    Removed(SheetRow),
    Changed { before: SheetRow, after: SheetRow },
}

/// Line-by-line diff by cable id (the row number is ignored).
pub fn diff(current: &[SheetRow], new: &[SheetRow]) -> Vec<LineChange> {
    let same = |a: &SheetRow, b: &SheetRow| {
        a.from == b.from
            && a.to == b.to
            && a.cable_type == b.cable_type
            && a.length_raw == b.length_raw
            && a.notes == b.notes
            && a.description == b.description
            && a.quantity_raw == b.quantity_raw
            && a.event == b.event
            && a.room == b.room
            && a.system == b.system
    };
    let mut out = Vec::new();
    for n in new {
        match current.iter().find(|c| c.cable_id == n.cable_id) {
            None => out.push(LineChange::Added(n.clone())),
            Some(c) if !same(c, n) => out.push(LineChange::Changed {
                before: c.clone(),
                after: n.clone(),
            }),
            Some(_) => {}
        }
    }
    for c in current {
        if !new.iter().any(|n| n.cable_id == c.cable_id) {
            out.push(LineChange::Removed(c.clone()));
        }
    }
    out
}
