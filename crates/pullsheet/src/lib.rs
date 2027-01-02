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
//! - Text PDFs (ADR-0006, experimental) are rebuilt from character
//!   positions by [`pdf`]: lines by baseline, columns from the header words.
//!   Scans and password-protected files are refused.
//! - The header is the first of the first [`HEAD_LINES`] lines whose names
//!   map the required columns (a title above it is skipped), unless the
//!   operator names the header line. When no line maps, [`read`] still
//!   returns the sheet's first lines with what is missing, so the columns
//!   can be mapped by hand. An automatic match with another candidate
//!   column is reported in [`PullSheet::ambiguous`] for confirmation.

use sha2::{Digest, Sha256};

pub mod pdf;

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
    /// The PDF cannot be read as a text table (scan, password, damage).
    Pdf(String),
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
            PullSheetError::Pdf(m) => write!(f, "PDF : {m}"),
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
    /// Line of the header row; non-blank lines above it are skipped.
    pub header_line: usize,
    /// The first non-blank lines as read (at least up to three lines past
    /// the header), to choose the header line and see sample values.
    pub head: Vec<(usize, Vec<String>)>,
    /// Required columns the header names do not give. When not empty the
    /// sheet has no rows: the columns must be mapped by hand.
    pub missing: Vec<String>,
    /// Automatic matches where another unused column has a name for the
    /// same field. The operator confirms the mapping before applying.
    pub ambiguous: Vec<String>,
}

/// How to read a pull sheet. All `None`: first visible worksheet, header
/// found among the first lines, columns mapped from the header names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReadOptions {
    /// Worksheet to read (workbooks only).
    pub sheet: Option<String>,
    /// 1-based line (worksheet row) of the header.
    pub header_line: Option<usize>,
    pub mapping: Option<ColumnMapping>,
}

/// Lines searched for the header (and offered when choosing it).
pub const HEAD_LINES: usize = 10;

impl ColumnMapping {
    /// Every field with its French name and column, in display order.
    pub fn fields(&self) -> [(&'static str, Option<usize>); 11] {
        [
            ("n° de câble", Some(self.cable_id)),
            ("origine", Some(self.from)),
            ("destination", Some(self.to)),
            ("type de câble", self.cable_type),
            ("longueur", self.length),
            ("notes", self.notes),
            ("désignation", self.description),
            ("quantité", self.quantity),
            ("événement", self.event),
            ("salle", self.room),
            ("système", self.system),
        ]
    }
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
    "cable name",
    "nom du cable",
    "nom cable",
    "cable label",
    "numero",
    "num",
    "no",
    "run",
    "line",
    "ligne",
];
const FROM: &[&str] = &[
    "de",
    "from",
    "source",
    "origine",
    "depart",
    "point a",
    "equipement source",
    "start",
    "debut",
    "loc a",
    "location a",
    "end a",
    "orig",
];
const TO: &[&str] = &[
    "a",
    "to",
    "destination",
    "dest",
    "arrivee",
    "point b",
    "equipement destination",
    "vers",
    "end",
    "fin",
    "loc b",
    "location b",
    "end b",
    "dest",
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
    // Exact names first, in priority order.
    let exact = names.iter().find_map(|n| {
        headers
            .iter()
            .enumerate()
            .find(|(i, h)| !taken.contains(i) && normalize(h) == *n)
            .map(|(i, _)| i)
    });
    if exact.is_some() {
        return exact;
    }
    // Then a header that contains a name as whole words (`Source Location`, `From (Device)`,
    // `Destination Equipment`). A name shorter than four letters (`de`, `to`, `a`) counts only
    // at the start of the header, so `Qty to pull` is never a destination.
    names.iter().find_map(|n| {
        headers
            .iter()
            .enumerate()
            .find(|(i, h)| !taken.contains(i) && contains_words(&normalize(h), n))
            .map(|(i, _)| i)
    })
}

fn contains_words(header: &str, name: &str) -> bool {
    if name.len() < 4 {
        return header
            .strip_prefix(name)
            .is_some_and(|rest| rest.starts_with(' '));
    }
    let padded = format!(" {header} ");
    padded.contains(&format!(" {name} "))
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
        // A quote opens a quoted cell only at its start: `55"` is an inch mark.
        if c == '"' && cell.trim().is_empty() {
            cell.clear();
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

/// Read a CSV pull sheet. `mapping: None` maps columns from the headers;
/// a sheet whose required columns cannot be found is an error.
pub fn parse(bytes: &[u8], mapping: Option<&ColumnMapping>) -> Result<PullSheet, PullSheetError> {
    strict(build(
        text_source(bytes)?,
        &ReadOptions {
            mapping: mapping.cloned(),
            ..Default::default()
        },
    )?)
}

/// Read a pull sheet, CSV or workbook (by content), with the operator's
/// choices. Unlike [`parse`], required columns that cannot be found are
/// not an error: the result lists them in `missing` and has no rows.
pub fn read(bytes: &[u8], options: &ReadOptions) -> Result<PullSheet, PullSheetError> {
    if is_pdf(bytes) {
        return read_pdf(bytes, options);
    }
    let source = if is_workbook(bytes) {
        workbook_source(bytes, options.sheet.as_deref())?
    } else {
        text_source(bytes)?
    };
    build(source, options)
}

/// Lines searched by [`read_raw`] for a header: rental documents print the client, the event
/// and the dates above the table.
pub const RAW_HEAD_LINES: usize = 60;

/// Any table as cleaned cells, before its columns mean anything (see [`read_raw`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawTable {
    /// `PS-` + first 12 hex of the file's SHA-256.
    pub revision: String,
    pub encoding: &'static str,
    /// Worksheet read (workbooks only) and every worksheet of the file.
    pub sheet: Option<String>,
    pub sheets: Vec<String>,
    /// Line of the header, `None` when no line passed the caller's test.
    pub header_line: Option<usize>,
    /// Non-blank lines (the header included) with their line number.
    pub records: Vec<(usize, Vec<String>)>,
    /// Notes on single cells (dates, errors) and repeated headers, by line.
    pub notes: Vec<RowIssue>,
    /// Page of each line (index = line - 1), PDFs only.
    pages: Vec<u32>,
}

impl RawTable {
    /// The PDF page a line is printed on.
    pub fn page(&self, line: usize) -> Option<u32> {
        self.pages.get(line.checked_sub(1)?).copied()
    }
}

/// Read a CSV, workbook or text PDF as a plain table for another adapter (the equipment
/// lists of ADR-0016). The header is `header_line`, else the first of the first
/// [`RAW_HEAD_LINES`] lines that passes `is_header`. A PDF without a header has no columns:
/// each line is then one cell.
pub fn read_raw(
    bytes: &[u8],
    sheet: Option<&str>,
    header_line: Option<usize>,
    is_header: &dyn Fn(&[String]) -> bool,
) -> Result<RawTable, PullSheetError> {
    if is_pdf(bytes) {
        let lines = pdf::pdf_lines(&pdf::pdf_chars(bytes)?);
        if lines.len() > MAX_ROWS + 1 {
            return Err(PullSheetError::TooManyRows(lines.len() - 1));
        }
        let table = pdf::raw_table(&lines, header_line, is_header)?;
        return Ok(RawTable {
            revision: revision(bytes, None),
            encoding: "PDF (texte)",
            sheet: None,
            sheets: Vec::new(),
            header_line: (table.header_line > 0).then_some(table.header_line),
            records: table.records,
            notes: table.notes,
            pages: table.pages,
        });
    }
    let source = if is_workbook(bytes) {
        workbook_source(bytes, sheet)?
    } else {
        text_source_with(bytes, &|t| sniff_table(t, is_header))?
    };
    if source.records.len() > MAX_ROWS + 1 {
        return Err(PullSheetError::TooManyRows(source.records.len() - 1));
    }
    let header = match header_line {
        Some(n) if source.records.iter().any(|(l, _)| *l == n) => Some(n),
        Some(n) => {
            return Err(PullSheetError::BadMapping(format!(
                "ligne d'en-tête {n} introuvable (ligne vide ou hors de la feuille)"
            )));
        }
        None => source
            .records
            .iter()
            .take(RAW_HEAD_LINES)
            .find(|(_, r)| is_header(r))
            .map(|(l, _)| *l),
    };
    Ok(RawTable {
        revision: source.revision,
        encoding: source.encoding,
        sheet: source.sheet,
        sheets: source.sheets,
        header_line: header,
        records: source.records,
        notes: source.notes,
        pages: Vec::new(),
    })
}

/// Does this look like a PDF? (`%PDF-` within the first 1024 bytes.)
pub fn is_pdf(bytes: &[u8]) -> bool {
    bytes[..bytes.len().min(1024)]
        .windows(5)
        .any(|w| w == b"%PDF-")
}

/// A text PDF pull sheet (ADR-0006): the table rebuilt from positions,
/// then the same header, mapping and line rules as CSV. Issues name the
/// page; a later page that gives no cable id is noted, never merged.
fn read_pdf(bytes: &[u8], options: &ReadOptions) -> Result<PullSheet, PullSheetError> {
    let chars = pdf::pdf_chars(bytes)?;
    let lines = pdf::pdf_lines(&chars);
    if lines.len() > MAX_ROWS + 1 {
        return Err(PullSheetError::TooManyRows(lines.len() - 1));
    }
    let table = pdf::pdf_table(&lines, options.header_line, options.mapping.is_none())?;
    let source = Source {
        revision: revision(bytes, None),
        encoding: "PDF (texte)",
        delimiter: None,
        sheet: None,
        sheets: Vec::new(),
        records: table.records,
        notes: table.notes,
    };
    let mut sheet = build(
        source,
        &ReadOptions {
            sheet: None,
            header_line: Some(table.header_line),
            mapping: options.mapping.clone(),
        },
    )?;
    let page_of = |row: usize| table.pages.get(row.wrapping_sub(1)).copied();
    for i in &mut sheet.issues {
        if let Some(p) = page_of(i.row)
            && !i.message.starts_with("page ")
        {
            i.message = format!("page {p} : {}", i.message);
        }
    }
    if sheet.missing.is_empty() {
        // A later page whose lines never give a cable id, an origin and a
        // destination together is not a continuation of the table (a table
        // cut across pages in width, a notes page): its lines are left out
        // and the page is named, never read as cables.
        let header_page = page_of(table.header_line).unwrap_or(1);
        let mut pages: Vec<u32> = table.pages.clone();
        pages.dedup();
        for p in pages.into_iter().filter(|p| *p > header_page) {
            let on_page = |r: &SheetRow| page_of(r.row) == Some(p);
            let complete = sheet
                .rows
                .iter()
                .any(|r| on_page(r) && !r.from.is_empty() && !r.to.is_empty());
            if complete {
                continue;
            }
            let dropped: Vec<usize> = sheet
                .rows
                .iter()
                .filter(|r| on_page(r))
                .map(|r| r.row)
                .collect();
            sheet.rows.retain(|r| !on_page(r));
            sheet
                .issues
                .retain(|i| !(dropped.contains(&i.row) || page_of(i.row) == Some(p)));
            if let Some(first) = table.pages.iter().position(|q| *q == p) {
                sheet.issues.push(RowIssue {
                    row: first + 1,
                    message: format!(
                        "page {p} : aucune ligne avec n° de câble, origine et destination \
                         (tableau coupé en largeur ?) : page ignorée"
                    ),
                });
            }
        }
        sheet.issues.sort_by_key(|i| i.row);
    }
    Ok(sheet)
}

fn strict(sheet: PullSheet) -> Result<PullSheet, PullSheetError> {
    if sheet.missing.is_empty() {
        Ok(sheet)
    } else {
        Err(PullSheetError::MissingColumns(sheet.missing))
    }
}

/// A sheet's non-blank lines as text, before the header is chosen.
struct Source {
    revision: String,
    encoding: &'static str,
    delimiter: Option<char>,
    sheet: Option<String>,
    sheets: Vec<String>,
    records: Vec<(usize, Vec<String>)>,
    /// Notes on single cells (dates, errors), by line.
    notes: Vec<RowIssue>,
}

fn text_source(bytes: &[u8]) -> Result<Source, PullSheetError> {
    text_source_with(bytes, &sniff)
}

/// The delimiter that gives a header; without one, the delimiter written on the most of the
/// first lines (an address or a name with commas is one line among many).
fn sniff_table(text: &str, is_header: &dyn Fn(&[String]) -> bool) -> char {
    let candidates = [';', '\t', ','];
    let gives_header = |d: &char| {
        read_records(text, *d).is_ok_and(|r| {
            r.iter()
                .take(RAW_HEAD_LINES)
                .any(|(_, r)| is_header(&r.iter().map(|c| clean(c)).collect::<Vec<_>>()))
        })
    };
    candidates
        .into_iter()
        .find(gives_header)
        .unwrap_or_else(|| {
            let lines = |d: char| {
                text.lines()
                    .take(RAW_HEAD_LINES)
                    .filter(|l| l.contains(d))
                    .count()
            };
            // On a tie the first candidate wins.
            candidates
                .into_iter()
                .rev()
                .max_by_key(|d| lines(*d))
                .unwrap_or(',')
        })
}

fn text_source_with(bytes: &[u8], sniff: &dyn Fn(&str) -> char) -> Result<Source, PullSheetError> {
    let (text, encoding) = decode(bytes);
    let delimiter = sniff(&text);
    let records = read_records(&text, delimiter)?
        .into_iter()
        .map(|(line, r)| (line, r.iter().map(|c| clean(c)).collect::<Vec<_>>()))
        .filter(|(_, r)| r.iter().any(|c| !c.is_empty()))
        .collect();
    Ok(Source {
        revision: revision(bytes, None),
        encoding,
        delimiter: Some(delimiter),
        sheet: None,
        sheets: Vec::new(),
        records,
        notes: Vec::new(),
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
/// number, so findings point at the same row in Excel. Required columns
/// that cannot be found are an error (see [`read`]).
pub fn parse_workbook(
    bytes: &[u8],
    sheet: Option<&str>,
    mapping: Option<&ColumnMapping>,
) -> Result<PullSheet, PullSheetError> {
    strict(build(
        workbook_source(bytes, sheet)?,
        &ReadOptions {
            mapping: mapping.cloned(),
            ..Default::default()
        },
    )?)
}

fn workbook_source(bytes: &[u8], sheet: Option<&str>) -> Result<Source, PullSheetError> {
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
    Ok(Source {
        revision: revision(bytes, Some(&chosen)),
        encoding: format,
        delimiter: None,
        sheet: Some(chosen),
        sheets: names,
        records,
        notes,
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

/// Header line, mapping and lines of a source, with the operator's choices.
fn build(source: Source, options: &ReadOptions) -> Result<PullSheet, PullSheetError> {
    let Source {
        revision,
        encoding,
        delimiter,
        sheet,
        sheets,
        records,
        notes,
    } = source;
    if records.is_empty() {
        return Err(PullSheetError::Empty);
    }
    let at = match options.header_line {
        Some(line) => records
            .iter()
            .position(|(l, _)| *l == line)
            .ok_or_else(|| {
                PullSheetError::BadMapping(format!(
                    "ligne d'en-tête {line} introuvable (ligne vide ou hors de la feuille)"
                ))
            })?,
        None if options.mapping.is_some() => 0,
        None => records
            .iter()
            .take(HEAD_LINES)
            .position(|(_, r)| auto_mapping(r).is_ok())
            .unwrap_or_else(|| best_header_guess(&records)),
    };
    let header_line = records[at].0;
    let headers = records[at].1.clone();
    let head_end = (at + 4).max(HEAD_LINES).min(records.len());
    let head = records[..head_end].to_vec();
    let (mapping, auto_mapped, missing, ambiguous) = match &options.mapping {
        Some(m) => {
            check_mapping(m, headers.len())?;
            (m.clone(), false, Vec::new(), Vec::new())
        }
        None => match auto_mapping(&headers) {
            Ok(m) => {
                let ambiguous = ambiguities(&headers, &m);
                (m, true, Vec::new(), ambiguous)
            }
            Err(PullSheetError::MissingColumns(missing)) => {
                (ColumnMapping::default(), true, missing, Vec::new())
            }
            Err(e) => return Err(e),
        },
    };
    let (rows, line_issues) = if missing.is_empty() {
        lines(records.into_iter().skip(at + 1), &mapping)?
    } else {
        (Vec::new(), Vec::new())
    };
    let mut issues: Vec<RowIssue> = notes
        .into_iter()
        .filter(|n| n.row > header_line)
        .chain(line_issues)
        .collect();
    issues.sort_by_key(|i| i.row);
    Ok(PullSheet {
        revision,
        encoding,
        delimiter,
        sheet,
        sheets,
        headers,
        mapping,
        auto_mapped,
        rows,
        issues,
        header_line,
        head,
        missing,
        ambiguous,
    })
}

/// When no line maps the required columns, the line of the first lines that names the most
/// of them, so the mapping screen opens on the real header and not on a title.
fn best_header_guess(records: &[(usize, Vec<String>)]) -> usize {
    let score = |r: &[String]| {
        let headers = r.to_vec();
        [CABLE_ID, FROM, TO, CABLE_TYPE, LENGTH]
            .iter()
            .filter(|names| find(&headers, names, &[]).is_some())
            .count()
    };
    records
        .iter()
        .take(HEAD_LINES)
        .enumerate()
        .fold((0usize, 0usize), |best, (i, (_, r))| {
            let s = score(r);
            if s > best.1 { (i, s) } else { best }
        })
        .0
}

/// An explicit mapping: every column exists and none is used twice.
fn check_mapping(m: &ColumnMapping, width: usize) -> Result<(), PullSheetError> {
    let used: Vec<(&str, usize)> = m
        .fields()
        .into_iter()
        .filter_map(|(name, i)| i.map(|i| (name, i)))
        .collect();
    if let Some((_, bad)) = used.iter().find(|(_, i)| *i >= width) {
        return Err(PullSheetError::BadMapping(format!(
            "colonne {} (le fichier en a {width})",
            bad + 1
        )));
    }
    for (k, (a, i)) in used.iter().enumerate() {
        if let Some((b, _)) = used[k + 1..].iter().find(|(_, j)| j == i) {
            return Err(PullSheetError::BadMapping(format!(
                "colonne {} choisie pour {a} et pour {b}",
                column_letters(*i)
            )));
        }
    }
    Ok(())
}

/// Fields whose names also match another column that no field uses.
fn ambiguities(headers: &[String], m: &ColumnMapping) -> Vec<String> {
    let names: [&[&str]; 11] = [
        CABLE_ID,
        FROM,
        TO,
        CABLE_TYPE,
        LENGTH,
        NOTES,
        DESCRIPTION,
        QUANTITY,
        EVENT,
        ROOM,
        SYSTEM,
    ];
    let fields = m.fields();
    let used: Vec<usize> = fields.iter().filter_map(|(_, i)| *i).collect();
    fields
        .iter()
        .zip(names)
        .filter_map(|((field, chosen), names)| {
            let c = (*chosen)?;
            let others: Vec<String> = headers
                .iter()
                .enumerate()
                .filter(|(i, h)| !used.contains(i) && names.contains(&normalize(h).as_str()))
                .map(|(i, h)| format!("« {h} » (colonne {})", column_letters(i)))
                .collect();
            (!others.is_empty()).then(|| {
                format!(
                    "{field} : « {} » (colonne {}) retenue ; {} possible aussi",
                    headers[c],
                    column_letters(c),
                    others.join(", ")
                )
            })
        })
        .collect()
}

/// Cable lines after the header, with the lines left out and why.
fn lines(
    records: impl Iterator<Item = (usize, Vec<String>)>,
    mapping: &ColumnMapping,
) -> Result<(Vec<SheetRow>, Vec<RowIssue>), PullSheetError> {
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
    Ok((rows, issues))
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
