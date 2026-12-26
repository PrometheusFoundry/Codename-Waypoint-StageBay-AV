//! Size checks on a dropped workbook before a reader builds it (ADR-0016). A reader keeps a
//! worksheet as a dense rectangle from its first to its last written cell, so a file of a
//! few hundred bytes with two far apart cells can ask for gigabytes. The cells are walked
//! first, one at a time.
//!
//! Covers `.xlsx`, `.xlsm`, `.xlsb` and `.ods` (ZIP containers). The old `.xls` format is
//! bounded by itself (65 536 rows of 256 columns a sheet) and is not walked.

use calamine::{DataRef, Reader as _, Xlsb, Xlsx};
use quick_xml::events::{BytesStart, Event};
use std::io::{BufRead, Cursor};

/// Largest rectangle of one worksheet: the rows and columns a pull sheet may have, with room.
const MAX_AREA: u64 = 6_000_000;
/// Largest total size of a workbook once unpacked.
const MAX_UNPACKED: u64 = 256 * 1024 * 1024;

fn too_large() -> String {
    "classeur refusé : une feuille couvre une zone de cellules trop grande".into()
}

/// The rectangle of the written cells of one worksheet.
#[derive(Default)]
struct Bounds {
    ends: Option<((u64, u64), (u64, u64))>,
    cells: u64,
}

impl Bounds {
    /// Add the block of cells `rows` x `columns`, both inclusive.
    fn add(&mut self, rows: (u64, u64), columns: (u64, u64)) -> Result<(), String> {
        let (r, c) = self.ends.get_or_insert((rows, columns));
        *r = (r.0.min(rows.0), r.1.max(rows.1));
        *c = (c.0.min(columns.0), c.1.max(columns.1));
        let area = (r.1 - r.0 + 1).saturating_mul(c.1 - c.0 + 1);
        self.cells = self.cells.saturating_add(1);
        if area > MAX_AREA || self.cells > MAX_AREA {
            return Err(too_large());
        }
        Ok(())
    }

    fn cell(&mut self, (row, column): (u32, u32)) -> Result<(), String> {
        let (row, column) = (u64::from(row), u64::from(column));
        self.add((row, row), (column, column))
    }
}

/// Refuse a workbook no reader should build. A file this cannot open is left to the reader,
/// which says why.
pub(crate) fn check_workbook(bytes: &[u8]) -> Result<(), String> {
    if !bytes.starts_with(b"PK\x03\x04") {
        return Ok(());
    }
    let Ok(mut zip) = zip::ZipArchive::new(Cursor::new(bytes)) else {
        return Ok(());
    };
    let mut unpacked: u64 = 0;
    let mut names = Vec::new();
    for i in 0..zip.len() {
        let Ok(entry) = zip.by_index_raw(i) else {
            return Ok(());
        };
        unpacked = unpacked.saturating_add(entry.size());
        let Ok(name) = entry.name() else {
            return Ok(());
        };
        names.push(name.to_string());
    }
    let has = |n: &str| names.iter().any(|x| x.eq_ignore_ascii_case(n));
    let ods = has("content.xml") && has("mimetype");
    if !(ods || has("xl/workbook.xml") || has("xl/workbook.bin")) {
        return Ok(());
    }
    if unpacked > MAX_UNPACKED {
        return Err("classeur refusé : plus de 256 Mo une fois décompressé".into());
    }
    if ods {
        return match zip.by_name("content.xml") {
            Ok(entry) => ods_bounds(std::io::BufReader::new(entry)),
            Err(_) => Ok(()),
        };
    }
    if has("xl/workbook.bin") {
        let Ok(mut book) = calamine::open_workbook_from_rs::<Xlsb<_>, _>(Cursor::new(bytes)) else {
            return Ok(());
        };
        for name in book.sheet_names() {
            let Ok(mut cells) = book.worksheet_cells_reader(&name) else {
                continue;
            };
            let mut bounds = Bounds::default();
            while let Ok(Some(c)) = cells.next_cell() {
                if *c.get_value() != DataRef::Empty {
                    bounds.cell(c.get_position())?;
                }
            }
        }
    } else {
        let Ok(mut book) = calamine::open_workbook_from_rs::<Xlsx<_>, _>(Cursor::new(bytes)) else {
            return Ok(());
        };
        for name in book.sheet_names() {
            let Ok(mut cells) = book.worksheet_cells_reader(&name) else {
                continue;
            };
            let mut bounds = Bounds::default();
            while let Ok(Some(c)) = cells.next_cell() {
                if *c.get_value() != DataRef::Empty {
                    bounds.cell(c.get_position())?;
                }
            }
        }
    }
    Ok(())
}

/// How many times an element of an OpenDocument table stands for.
fn repeats(e: &BytesStart, attribute: &str) -> u64 {
    e.try_get_attribute(attribute)
        .ok()
        .flatten()
        .and_then(|a| {
            a.normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .ok()?
                .parse()
                .ok()
        })
        .unwrap_or(1)
        .clamp(1, 1 << 24)
}

fn ods_bounds(xml: impl BufRead) -> Result<(), String> {
    let mut reader = quick_xml::Reader::from_reader(xml);
    let mut buf = Vec::new();
    let mut bounds = Bounds::default();
    // The next row, and how many the open one stands for; the next column.
    let (mut row, mut rows, mut column) = (0u64, 0u64, 0u64);
    // Cells the reader would hold: one row's width for every written row element.
    let (mut held, mut width) = (0u64, 0u64);
    loop {
        let (e, empty) = match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => (e.into_owned(), false),
            Ok(Event::Empty(e)) => (e.into_owned(), true),
            Ok(Event::End(e)) => {
                if e.name().as_ref() == "table:table-row" {
                    row = row.saturating_add(rows);
                    held = held.saturating_add(width);
                    if held > MAX_AREA {
                        return Err(too_large());
                    }
                }
                buf.clear();
                continue;
            }
            Ok(Event::Eof) | Err(_) => return Ok(()),
            Ok(_) => {
                buf.clear();
                continue;
            }
        };
        match e.name().as_ref() {
            "table:table" => {
                bounds = Bounds::default();
                row = 0;
            }
            "table:table-row" => {
                rows = repeats(&e, "table:number-rows-repeated");
                (column, width) = (0, 0);
                if empty {
                    row = row.saturating_add(rows);
                }
            }
            "table:table-cell" | "table:covered-table-cell" => {
                let n = repeats(&e, "table:number-columns-repeated");
                let written = !empty
                    || ["office:value-type", "table:formula"]
                        .iter()
                        .any(|a| e.try_get_attribute(a).is_ok_and(|v| v.is_some()));
                if written {
                    bounds.add((row, row + rows.max(1) - 1), (column, column + n - 1))?;
                    width = column + n;
                }
                column = column.saturating_add(n);
            }
            _ => {}
        }
        buf.clear();
    }
}
