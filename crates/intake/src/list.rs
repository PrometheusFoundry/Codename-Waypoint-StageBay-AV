//! The equipment lines of a pull sheet: a table with a quantity and a product column, or a
//! text whose lines read "2 x Product".

use crate::identify::{Kind, department_of, identify};
use cablepath_pullsheet::{PullSheetError, RAW_HEAD_LINES, normalize, read_raw};

/// How to read a list. All `None`: first visible worksheet, header and columns found by name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListOptions {
    pub sheet: Option<String>,
    /// 1-based line of the header.
    pub header_line: Option<usize>,
    /// 0-based columns chosen by the operator.
    pub quantity: Option<usize>,
    pub name: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EquipmentLine {
    /// 1-based line in the file.
    pub row: usize,
    /// Page of a PDF.
    pub page: Option<u32>,
    pub quantity: Option<u32>,
    pub quantity_raw: String,
    pub name: String,
    pub part: String,
    pub manufacturer: String,
    /// Section heading above the line, or its category column.
    pub section: String,
    pub notes: String,
    /// The line's cells as read.
    pub raw: Vec<String>,
}

/// A line of the table that gave no equipment, and why (French, shown as is).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skipped {
    pub row: usize,
    pub text: String,
    pub reason: &'static str,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EquipmentList {
    pub revision: String,
    pub encoding: &'static str,
    pub sheet: Option<String>,
    pub sheets: Vec<String>,
    /// `None` when the lines were read without a table.
    pub header_line: Option<usize>,
    pub headers: Vec<String>,
    /// 0-based columns used.
    pub quantity_column: Option<usize>,
    pub name_column: Option<usize>,
    pub lines: Vec<EquipmentLine>,
    pub skipped: Vec<Skipped>,
    /// The first lines as read, to choose the header by hand.
    pub head: Vec<(usize, Vec<String>)>,
}

/// Header names (after `normalize`), in priority order.
const QUANTITY: &[&str] = &[
    "quantite",
    "qte",
    "qty",
    "quantity",
    "qte requise",
    "qte commandee",
    "qte reservee",
    "quantite requise",
    "quantite commandee",
    "qty ordered",
    "qty required",
    "ordered",
    "required",
    "pull qty",
    "nombre",
    "nb",
    "nbr",
    "count",
    "unites",
    "units",
];
const NAME: &[&str] = &[
    "description",
    "designation",
    "produit",
    "product",
    "nom du produit",
    "product name",
    "equipement",
    "equipment",
    "description de l equipement",
    "item description",
    "materiel",
    "article",
    "item",
    "nom",
    "name",
    "item name",
    "libelle",
];
const PART: &[&str] = &[
    "part",
    "part #",
    "part number",
    "no piece",
    "sku",
    "code",
    "modele",
    "model",
];
const MANUFACTURER: &[&str] = &[
    "manufacturer",
    "fabricant",
    "manufacturier",
    "marque",
    "brand",
    "mfr",
];
const SECTION: &[&str] = &[
    "categorie",
    "category",
    "section",
    "departement",
    "department",
    "groupe",
    "group",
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

fn column(headers: &[String], names: &[&str]) -> Option<usize> {
    names
        .iter()
        .find_map(|n| headers.iter().position(|h| normalize(h) == *n))
}

/// Every quantity column, best first: a listed name, then any "Qty …" heading.
fn quantity_columns(headers: &[String]) -> Vec<usize> {
    let mut out: Vec<usize> = column(headers, QUANTITY).into_iter().collect();
    for (i, h) in headers.iter().enumerate() {
        let h = normalize(h);
        let quantity = ["qte", "qty", "quantite", "quantity"]
            .iter()
            .any(|w| h == *w || h.starts_with(&format!("{w} ")));
        if quantity && !out.contains(&i) {
            out.push(i);
        }
    }
    out
}

fn is_header(cells: &[String]) -> bool {
    matches!((quantity_columns(cells).first().copied(), column(cells, NAME)), (Some(a), Some(b)) if a != b)
}

/// A whole count: `2`, `2x`, `x 2`, `2.00`, `2,0`, `2 un`. Anything else is not read.
fn count(raw: &str) -> Option<u32> {
    let t = raw.trim().to_lowercase().replace('×', "x");
    let t = t.strip_prefix('x').unwrap_or(&t).trim();
    let digits: String = t.chars().take_while(char::is_ascii_digit).collect();
    let mut rest = &t[digits.len()..];
    if let Some(dec) = rest.strip_prefix(['.', ',']) {
        let zeros = dec.len() - dec.trim_start_matches('0').len();
        // `2.000` may be two thousand.
        if !(1..=2).contains(&zeros) {
            return None;
        }
        rest = &dec[zeros..];
    }
    matches!(
        rest.trim(),
        "" | "x" | "un" | "un." | "unite" | "unité" | "unités" | "ea" | "pc" | "pcs"
    )
    .then(|| digits.parse().ok())
    .flatten()
}

/// `2 x Product`, `2x Product`, `2 Product`: the count, whether an `x` was written, the rest.
fn leading_count(text: &str) -> Option<(u32, String, bool, &str)> {
    let t = text.trim_start_matches(['-', '•', '*', ' ', '\t']);
    let n = t.chars().take_while(char::is_ascii_digit).count();
    if n == 0 || n > 4 {
        return None;
    }
    let (digits, rest) = t.split_at(n);
    let r = rest.trim_start();
    let (marked, name) = match r.strip_prefix(['x', 'X', '×']) {
        Some(after) if after.starts_with(' ') => (true, after.trim_start()),
        _ if rest.starts_with(' ') => (false, r),
        _ => return None,
    };
    let count = digits.parse().ok().filter(|c| *c > 0)?;
    name.chars()
        .any(char::is_alphabetic)
        .then(|| (count, digits.to_string(), marked, name))
}

fn is_footer(text: &str) -> bool {
    let t = normalize(text);
    let mut w = t.split(' ');
    matches!(
        (w.next(), w.next()),
        (Some("page" | "total" | "totaux"), _) | (Some("sous"), Some("total"))
    )
}

/// The reason given for lines that are read, but as something else than equipment.
const HEADING: &str = "lu comme titre de section";
const FOOTER: &str = "ligne de total ou de page";

/// A block of a packing checklist: a quantity heading (`QTÉ`, `OUT`, then the block's title)
/// repeated down and across the sheet, as in a cable prep form with several columns of items.
struct Block {
    row: usize,
    /// Column of the quantity heading; the product name is two columns right.
    col: usize,
    title: String,
}

fn cell_at(r: &[String], i: usize) -> &str {
    r.get(i).map_or("", |c| c.trim())
}

/// Every block heading of the table. A heading is a quantity word with `OUT` (or nothing) next
/// to it and a text, not a number, two columns right.
fn block_headers(records: &[(usize, Vec<String>)]) -> Vec<Block> {
    let mut out = Vec::new();
    for (row, r) in records {
        for (c, cell) in r.iter().enumerate() {
            let is_qty = matches!(
                normalize(cell).as_str(),
                "qte" | "qty" | "quantite" | "quantity"
            );
            let next = normalize(cell_at(r, c + 1));
            let title = cell_at(r, c + 2);
            let named = title.chars().any(char::is_alphabetic) && count(title).is_none();
            // A block may print `QTÉ | OUT` with no title: its items have no section.
            let untitled = title.is_empty() && matches!(next.as_str(), "out" | "sortie");
            if is_qty && matches!(next.as_str(), "out" | "sortie" | "") && (named || untitled) {
                out.push(Block {
                    row: *row,
                    col: c,
                    title: title.to_string(),
                });
            }
        }
    }
    out
}

/// Lines of a table made of blocks: in each block's quantity column, a counted line is read
/// with the block's latest title as its section. Lines are numbered by sheet row (two blocks
/// can share one row: the cells kept in `raw` say which).
fn read_blocks(t: &cablepath_pullsheet::RawTable, blocks: &[Block], out: &mut EquipmentList) {
    let mut cols: Vec<usize> = blocks.iter().map(|b| b.col).collect();
    cols.sort_unstable();
    cols.dedup();
    out.header_line = blocks.iter().map(|b| b.row).min();
    for col in cols {
        let mut section = String::new();
        for (row, r) in &t.records {
            let at = |i| cell_at(r, i);
            if let Some(b) = blocks.iter().find(|b| b.col == col && b.row == *row) {
                section = b.title.clone();
                out.skipped.push(Skipped {
                    row: *row,
                    text: b.title.clone(),
                    reason: "titre de bloc",
                });
                continue;
            }
            let (q, name) = (at(col), at(col + 2));
            if name.is_empty() {
                continue;
            }
            let reason = match count(q) {
                Some(0) => "quantité 0",
                Some(n) => {
                    out.lines.push(EquipmentLine {
                        row: *row,
                        page: None,
                        quantity: Some(n),
                        quantity_raw: q.to_string(),
                        name: name.to_string(),
                        section: section.clone(),
                        raw: r.clone(),
                        ..Default::default()
                    });
                    continue;
                }
                None if q.is_empty() => "quantité absente",
                None => "quantité illisible",
            };
            out.skipped.push(Skipped {
                row: *row,
                text: name.to_string(),
                reason,
            });
        }
    }
}

/// Read the equipment lines of a CSV, workbook or text PDF. Every line below the header is
/// either in `lines` or in `skipped`. Without a chosen worksheet the first one that holds a
/// list is read, and the others are named in `skipped` (line 0).
pub fn read_list(bytes: &[u8], options: &ListOptions) -> Result<EquipmentList, PullSheetError> {
    let mut list = read_sheet(bytes, options)?;
    if list.sheets.len() < 2 {
        return Ok(list);
    }
    let mut others = Vec::new();
    for name in list.sheets.clone() {
        if list.sheet.as_deref() == Some(name.as_str()) {
            continue;
        }
        let Ok(other) = read_sheet(
            bytes,
            &ListOptions {
                sheet: Some(name),
                ..Default::default()
            },
        ) else {
            continue;
        };
        if other.lines.is_empty() {
            continue;
        }
        if options.sheet.is_none() && list.lines.is_empty() {
            list = other;
        } else {
            others.push(other);
        }
    }
    for o in others {
        list.skipped.push(Skipped {
            row: 0,
            text: format!("{} ({})", o.sheet.unwrap_or_default(), o.lines.len()),
            reason: "autre feuille avec une liste, non lue",
        });
    }
    Ok(list)
}

fn read_sheet(bytes: &[u8], options: &ListOptions) -> Result<EquipmentList, PullSheetError> {
    let t = read_raw(
        bytes,
        options.sheet.as_deref(),
        options.header_line,
        &is_header,
    )?;
    let mut out = EquipmentList {
        revision: t.revision.clone(),
        encoding: t.encoding,
        sheet: t.sheet.clone(),
        sheets: t.sheets.clone(),
        header_line: t.header_line,
        head: t.records.iter().take(RAW_HEAD_LINES).cloned().collect(),
        ..Default::default()
    };
    let headers = t
        .header_line
        .and_then(|h| t.records.iter().find(|(l, _)| *l == h))
        .map(|(_, r)| r.clone())
        .unwrap_or_default();
    let quantities = quantity_columns(&headers);
    let qty = options.quantity.or(quantities.first().copied());
    let name = options.name.or_else(|| column(&headers, NAME));
    let (part, mfr) = (column(&headers, PART), column(&headers, MANUFACTURER));
    let (sec, notes) = (column(&headers, SECTION), column(&headers, NOTES));
    let skip = |out: &mut EquipmentList, row, r: &[String], reason| {
        let text = r
            .iter()
            .filter(|c| !c.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join(" | ");
        out.skipped.push(Skipped { row, text, reason });
    };
    let mut section = String::new();
    if t.header_line.is_none() {
        let blocks = block_headers(&t.records);
        if blocks.len() >= 2 {
            read_blocks(&t, &blocks, &mut out);
            return Ok(out);
        }
    }
    let (Some(qty), Some(name), Some(header_line)) = (qty, name, t.header_line) else {
        for (row, r) in &t.records {
            let text = r
                .iter()
                .filter(|c| !c.is_empty())
                .cloned()
                .collect::<Vec<_>>()
                .join(" ");
            match leading_count(&text) {
                Some((n, raw, marked, name))
                    if marked || identify(name, department_of(&section)).kind != Kind::Unknown =>
                {
                    out.lines.push(EquipmentLine {
                        row: *row,
                        page: t.page(*row),
                        quantity: Some(n),
                        quantity_raw: raw,
                        name: name.to_string(),
                        section: section.clone(),
                        raw: r.clone(),
                        ..Default::default()
                    })
                }
                _ => {
                    if department_of(&text).is_some() {
                        section = text.clone();
                    }
                    skip(&mut out, *row, r, "ligne sans quantité et produit")
                }
            }
        }
        // One counted line in a letter is not a list.
        if out.lines.len() < 2 {
            for l in std::mem::take(&mut out.lines) {
                skip(
                    &mut out,
                    l.row,
                    &l.raw,
                    "une seule ligne comptée : pas une liste",
                );
            }
        }
        return Ok(out);
    };
    out.headers = headers.clone();
    out.quantity_column = Some(qty);
    out.name_column = Some(name);
    if options.quantity.is_none() && quantities.len() > 1 {
        let used = headers[qty].clone();
        skip(
            &mut out,
            header_line,
            &[used],
            "deux colonnes de quantité, celle-ci est lue",
        );
    }
    for (row, r) in t.records.iter().filter(|(l, _)| *l > header_line) {
        let cell = |i: Option<usize>| i.and_then(|i| r.get(i)).cloned().unwrap_or_default();
        let (mut q, mut n) = (cell(Some(qty)), cell(Some(name)));
        let filled = r.iter().filter(|c| !c.is_empty()).count();
        // A short name printed left of its centred header lands beside the quantity.
        if n.is_empty()
            && let Some((_, digits, _, rest)) = leading_count(&q)
        {
            (q, n) = (digits, rest.to_string());
        }
        let first = r
            .iter()
            .find(|c| !c.is_empty())
            .cloned()
            .unwrap_or_default();
        // Rental catalogues print a section as "#### AUDIO ####", at times with a quantity.
        if n.contains("###") {
            section = n.trim_matches(|c: char| !c.is_alphanumeric()).to_string();
            skip(&mut out, *row, r, HEADING);
            continue;
        }
        if n.is_empty() || q.is_empty() {
            let capitals = first.chars().any(char::is_alphabetic)
                && !first.chars().any(|c| c.is_ascii_digit())
                && first == first.to_uppercase();
            if is_footer(&first) {
                skip(&mut out, *row, r, FOOTER);
            } else if filled == 1 && (department_of(&first).is_some() || capitals) {
                section = first;
                skip(&mut out, *row, r, HEADING);
            } else {
                // A heading in small letters, or a line that wraps: what follows is no longer
                // surely in the last section.
                if filled == 1 && first.starts_with(char::is_uppercase) {
                    section.clear();
                }
                let reason = if n.is_empty() {
                    "ligne sans produit"
                } else {
                    "quantité absente"
                };
                skip(&mut out, *row, r, reason);
            }
            continue;
        }
        let quantity = match count(&q) {
            Some(0) => {
                skip(&mut out, *row, r, "quantité 0");
                continue;
            }
            Some(c) => c,
            None => {
                skip(&mut out, *row, r, "quantité illisible");
                continue;
            }
        };
        let own = cell(sec);
        out.lines.push(EquipmentLine {
            row: *row,
            page: t.page(*row),
            quantity: Some(quantity),
            quantity_raw: q,
            name: n,
            part: cell(part),
            manufacturer: cell(mfr),
            section: if own.is_empty() { section.clone() } else { own },
            notes: cell(notes),
            raw: r.clone(),
        });
    }
    Ok(out)
}
