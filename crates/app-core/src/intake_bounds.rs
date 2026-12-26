//! Size checks on a dropped workbook before a reader builds it (ADR-0016). A reader keeps a
//! worksheet as a dense rectangle from its first to its last written cell, so a file of a
//! few hundred bytes with two far apart cells can ask for gigabytes. The cells are walked
//! first, one at a time.
//!
//! Covers `.xlsx`, `.xlsm`, `.xlsb`, `.ods` (ZIP containers) and `.xls`. The bound is on all
//! the worksheets together: the `.ods` and `.xls` readers build every sheet when they open.

use calamine::{DataRef, Reader as _, Xlsb, Xlsx};
use quick_xml::events::{BytesStart, Event};
use std::io::{BufRead, Cursor, Read as _};

/// Largest rectangles of all the worksheets together: the rows and columns a pull sheet may
/// have, with room.
const MAX_AREA: u64 = 6_000_000;
/// Most sheets of an `.xls` workbook.
const MAX_SHEETS: usize = 256;
/// Largest total size of a workbook once unpacked.
const MAX_UNPACKED: u64 = 256 * 1024 * 1024;

fn unpacked_too_large() -> String {
    "classeur refusé : plus de 256 Mo une fois décompressé".into()
}

fn too_large() -> String {
    "classeur refusé : une feuille couvre une zone de cellules trop grande".into()
}

/// The rectangle of the written cells of one worksheet, and what the earlier ones took.
#[derive(Default)]
struct Bounds {
    ends: Option<((u64, u64), (u64, u64))>,
    cells: u64,
    /// Rectangles of the worksheets already walked: a reader may hold them all at once.
    before: u64,
}

impl Bounds {
    fn area(&self) -> u64 {
        self.ends
            .map_or(0, |(r, c)| (r.1 - r.0 + 1).saturating_mul(c.1 - c.0 + 1))
    }

    fn next_sheet(&mut self) {
        self.before = self.before.saturating_add(self.area());
        self.ends = None;
    }

    /// Add the block of cells `rows` x `columns`, both inclusive.
    fn add(&mut self, rows: (u64, u64), columns: (u64, u64)) -> Result<(), String> {
        let (r, c) = self.ends.get_or_insert((rows, columns));
        *r = (r.0.min(rows.0), r.1.max(rows.1));
        *c = (c.0.min(columns.0), c.1.max(columns.1));
        self.cells = self.cells.saturating_add(1);
        if self.before.saturating_add(self.area()) > MAX_AREA || self.cells > MAX_AREA {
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
/// which says why. A file is walked as every format it could be read as, whatever it says
/// it is.
pub(crate) fn check_workbook(bytes: &[u8]) -> Result<(), String> {
    if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
        return xls_bounds(bytes);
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
    let index = |n: &str| {
        names
            .iter()
            .position(|x| x.replace('\\', "/").eq_ignore_ascii_case(n))
    };
    let (ods, xlsx, xlsb) = (
        index("content.xml"),
        index("xl/workbook.xml"),
        index("xl/workbook.bin"),
    );
    if ods.is_none() && xlsx.is_none() && xlsb.is_none() {
        return Ok(());
    }
    // The declared sizes are a bound: the zip reader (9.10, also the workbook reader's) fails
    // an entry that unpacks past the size it declares.
    if unpacked > MAX_UNPACKED {
        return Err(unpacked_too_large());
    }
    if let Some(i) = ods
        && let Ok(entry) = zip.by_index(i)
    {
        ods_bounds(std::io::BufReader::new(entry))?;
    }
    macro_rules! walk {
        ($format:ident) => {
            if let Ok(mut book) =
                calamine::open_workbook_from_rs::<$format<_>, _>(Cursor::new(bytes))
            {
                let mut bounds = Bounds::default();
                for name in book.sheet_names() {
                    let Ok(mut cells) = book.worksheet_cells_reader(&name) else {
                        continue;
                    };
                    bounds.next_sheet();
                    while let Ok(Some(c)) = cells.next_cell() {
                        if *c.get_value() != DataRef::Empty {
                            bounds.cell(c.get_position())?;
                        }
                    }
                }
            }
        };
    }
    if xlsx.is_some() {
        walk!(Xlsx);
    }
    if xlsb.is_some() {
        walk!(Xlsb);
    }
    Ok(())
}

/// The sheets of an Excel 97 workbook are all built when it is opened. Each is walked from
/// the place the workbook names, as the reader goes there, even when two name the same one.
fn xls_bounds(bytes: &[u8]) -> Result<(), String> {
    let Ok(mut file) = cfb::CompoundFile::open(Cursor::new(bytes)) else {
        return Ok(());
    };
    let Some(path) = ["/Workbook", "/Book"]
        .into_iter()
        .find(|p| file.is_stream(p))
    else {
        return Ok(());
    };
    let mut book = Vec::new();
    if file
        .open_stream(path)
        .and_then(|mut s| s.read_to_end(&mut book))
        .is_err()
    {
        return Ok(());
    }
    let sheets: Vec<usize> = records(&book)
        .filter(|(kind, body)| *kind == 0x0085 && body.len() >= 4)
        .map(|(_, b)| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
        .take(MAX_SHEETS + 1)
        .collect();
    if sheets.len() > MAX_SHEETS {
        return Err("classeur refusé : trop de feuilles".into());
    }
    let mut bounds = Bounds::default();
    for start in sheets {
        bounds.next_sheet();
        let word = |b: &[u8], at: usize| u32::from(u16::from_le_bytes([b[at], b[at + 1]]));
        for (kind, body) in records(book.get(start..).unwrap_or_default()) {
            match kind {
                // Formula, number, label, boolean, RK, rich text and shared text cells.
                0x0002..=0x0006 | 0x00D6 | 0x00FD | 0x0203..=0x0207 | 0x027E | 0x0406
                    if body.len() >= 4 =>
                {
                    bounds.cell((word(body, 0), word(body, 2)))?;
                }
                // Several numbers on one row: first column in front, last at the end.
                0x00BD if body.len() >= 6 => {
                    let row = u64::from(word(body, 0));
                    let (a, b) = (word(body, 2), word(body, body.len() - 2));
                    bounds.add((row, row), (u64::from(a.min(b)), u64::from(a.max(b))))?;
                }
                // The end of the sheet.
                0x000A => break,
                _ => {}
            }
        }
    }
    Ok(())
}

/// The `(type, body)` records of a BIFF stream, up to the first one cut short.
fn records(mut stream: &[u8]) -> impl Iterator<Item = (u16, &[u8])> {
    std::iter::from_fn(move || {
        let head = stream.get(..4)?;
        let kind = u16::from_le_bytes([head[0], head[1]]);
        let len = usize::from(u16::from_le_bytes([head[2], head[3]]));
        let body = stream.get(4..4 + len)?;
        stream = &stream[4 + len..];
        Some((kind, body))
    })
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
                bounds.next_sheet();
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
