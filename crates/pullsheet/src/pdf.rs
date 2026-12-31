//! Text PDF pull sheets (ADR-0006, experimental). A PDF has no cells, only
//! characters placed on pages: the table is rebuilt from their positions.
//!
//! - Lines: characters on the same baseline (within half the font size),
//!   pages in order, top to bottom. Lines are numbered from 1 through the
//!   whole document; issues name the page.
//! - Columns start at the header words: a gap wider than 0.4 × the font
//!   size between two header characters starts a new column, so "Item #"
//!   or "Type de câble" stay one column. Every character then goes to the
//!   column whose start is at or left of it, which keeps a right-aligned
//!   number apart from the next column's text.
//! - The header is the line the operator names, else the first of the
//!   first lines whose names map the required columns (as for CSV).
//! - Not guessed: a header repeated on a later page is skipped and noted;
//!   a page whose lines give no cable id is noted (a table cut across
//!   pages in width cannot be rebuilt); a scan (no text) or a password is
//!   refused. `pdf-extract` can panic on a malformed file: a panic becomes
//!   a refusal, never a crash.

use crate::{HEAD_LINES, PullSheetError, RAW_HEAD_LINES, RowIssue, auto_mapping};

/// Largest PDF read, in pages.
pub const MAX_PAGES: usize = 150;

/// One character placed on a page (PDF units, y up).
#[derive(Clone, Debug, PartialEq)]
pub struct PdfChar {
    pub page: u32,
    pub x: f64,
    pub y: f64,
    /// Advance width, in PDF units.
    pub width: f64,
    /// Font size on the page.
    pub size: f64,
    pub text: String,
}

/// A text line: its page and characters left to right.
#[derive(Clone, Debug)]
pub struct PdfLine {
    pub page: u32,
    pub chars: Vec<PdfChar>,
}

struct Collect {
    page: u32,
    chars: Vec<PdfChar>,
}

impl pdf_extract::OutputDev for Collect {
    fn begin_page(
        &mut self,
        page: u32,
        _: &pdf_extract::MediaBox,
        _: Option<(f64, f64, f64, f64)>,
    ) -> Result<(), pdf_extract::OutputError> {
        self.page = page;
        Ok(())
    }
    fn end_page(&mut self) -> Result<(), pdf_extract::OutputError> {
        Ok(())
    }
    fn output_character(
        &mut self,
        trm: &pdf_extract::Transform,
        width: f64,
        _spacing: f64,
        font_size: f64,
        text: &str,
    ) -> Result<(), pdf_extract::OutputError> {
        let scale = (trm.m11 * trm.m11 + trm.m12 * trm.m12).sqrt();
        let size = scale * font_size;
        if text.trim().is_empty() || !size.is_finite() || size <= 0.0 {
            return Ok(());
        }
        self.chars.push(PdfChar {
            page: self.page,
            x: trm.m31,
            y: trm.m32,
            width: width * size,
            size,
            text: text.to_string(),
        });
        Ok(())
    }
    fn begin_word(&mut self) -> Result<(), pdf_extract::OutputError> {
        Ok(())
    }
    fn end_word(&mut self) -> Result<(), pdf_extract::OutputError> {
        Ok(())
    }
    fn end_line(&mut self) -> Result<(), pdf_extract::OutputError> {
        Ok(())
    }
}

/// Every visible character of a text PDF. Refuses a password, too many
/// pages, a file `pdf-extract` cannot read (a panic included) and a PDF
/// without text (a scan).
pub fn pdf_chars(bytes: &[u8]) -> Result<Vec<PdfChar>, PullSheetError> {
    let bad = |m: String| PullSheetError::Pdf(m);
    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut doc = pdf_extract::Document::load_mem(bytes)
            .map_err(|e| bad(format!("PDF illisible ({e})")))?;
        if doc.is_encrypted() && doc.decrypt("").is_err() {
            return Err(bad(
                "PDF protégé par mot de passe : demandez une version sans mot de passe".into(),
            ));
        }
        let pages = doc.get_pages().len();
        if pages > MAX_PAGES {
            return Err(bad(format!("trop de pages ({pages}, limite {MAX_PAGES})")));
        }
        let mut c = Collect {
            page: 0,
            chars: Vec::new(),
        };
        pdf_extract::output_doc(&doc, &mut c).map_err(|e| bad(format!("PDF illisible ({e})")))?;
        Ok(c.chars)
    }));
    let chars = match run {
        Ok(r) => r?,
        Err(_) => return Err(bad("PDF illisible (structure non prise en charge)".into())),
    };
    if chars.is_empty() {
        return Err(bad(
            "PDF sans texte (scan ?) : saisissez les lignes ou demandez le fichier Excel".into(),
        ));
    }
    Ok(chars)
}

/// Characters grouped into lines: pages in order, top to bottom, each line
/// left to right. Same baseline = within half the font size.
pub fn pdf_lines(chars: &[PdfChar]) -> Vec<PdfLine> {
    let mut sorted: Vec<&PdfChar> = chars.iter().collect();
    sorted.sort_by(|a, b| {
        a.page
            .cmp(&b.page)
            .then(b.y.total_cmp(&a.y))
            .then(a.x.total_cmp(&b.x))
    });
    let mut lines: Vec<(f64, PdfLine)> = Vec::new();
    for c in sorted {
        match lines.last_mut() {
            Some((y, l)) if l.page == c.page && (*y - c.y).abs() <= c.size * 0.5 => {
                l.chars.push(c.clone())
            }
            _ => lines.push((
                c.y,
                PdfLine {
                    page: c.page,
                    chars: vec![c.clone()],
                },
            )),
        }
    }
    lines
        .into_iter()
        .map(|(_, mut l)| {
            l.chars.sort_by(|a, b| a.x.total_cmp(&b.x));
            l
        })
        .collect()
}

/// Column starts from a header line: a gap wider than 0.4 × the font size
/// starts a column.
fn column_starts(header: &PdfLine) -> Vec<f64> {
    let mut starts = Vec::new();
    let mut end = f64::NEG_INFINITY;
    for c in &header.chars {
        if starts.is_empty() || c.x - end > c.size * 0.4 {
            starts.push(c.x);
        }
        end = c.x + c.width;
    }
    starts
}

/// A line's cells for the given column starts (a character left of the
/// first column goes to the first).
fn cells(line: &PdfLine, starts: &[f64]) -> Vec<String> {
    let mut out = vec![String::new(); starts.len()];
    let mut ends = vec![f64::NEG_INFINITY; starts.len()];
    for c in &line.chars {
        let tol = c.size * 0.1;
        let col = starts.iter().rposition(|s| c.x + tol >= *s).unwrap_or(0);
        if !out[col].is_empty() && c.x - ends[col] > c.size * 0.15 {
            out[col].push(' ');
        }
        out[col].push_str(&c.text);
        ends[col] = c.x + c.width;
    }
    out.into_iter()
        .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect()
}

/// The table: records (line number, cells) for the chosen header line,
/// that line, and notes (repeated headers, pages without cable ids are
/// noted later by the caller). `header_line`: 1-based line to use; `auto`:
/// search the first lines for one that maps (else the first line).
pub(crate) struct PdfTable {
    pub records: Vec<(usize, Vec<String>)>,
    pub header_line: usize,
    pub notes: Vec<RowIssue>,
    /// Page of each line (index = line - 1).
    pub pages: Vec<u32>,
}

pub(crate) fn pdf_table(
    lines: &[PdfLine],
    header_line: Option<usize>,
    auto: bool,
) -> Result<PdfTable, PullSheetError> {
    if lines.is_empty() {
        return Err(PullSheetError::Empty);
    }
    let at = match header_line {
        Some(n) if n >= 1 && n <= lines.len() => n - 1,
        Some(n) => {
            return Err(PullSheetError::BadMapping(format!(
                "ligne d'en-tête {n} introuvable (ligne vide ou hors de la feuille)"
            )));
        }
        None if auto => lines
            .iter()
            .take(HEAD_LINES)
            .position(|l| auto_mapping(&cells(l, &column_starts(l))).is_ok())
            .unwrap_or(0),
        None => 0,
    };
    let starts = column_starts(&lines[at]);
    let header = cells(&lines[at], &starts);
    let mut records = Vec::with_capacity(lines.len());
    let mut notes = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let row = cells(l, &starts);
        if i > at && row == header {
            notes.push(RowIssue {
                row: i + 1,
                message: format!("page {} : en-tête répété, ignoré", l.page),
            });
            continue;
        }
        records.push((i + 1, row));
    }
    Ok(PdfTable {
        records,
        header_line: at + 1,
        notes,
        pages: lines.iter().map(|l| l.page).collect(),
    })
}

/// The header's columns as (start, end) spans, split on gaps wider than 0.8 × the font size:
/// a header printed with wide word spacing stays one column.
fn header_spans(header: &PdfLine) -> Vec<(f64, f64)> {
    chunks(header, 0.8)
        .iter()
        .map(|c| (c[0].x, c.last().map_or(c[0].x, |l| l.x + l.width)))
        .collect()
}

/// A line's characters split where the gap is wider than `em` × the font size.
fn chunks(line: &PdfLine, em: f64) -> Vec<&[PdfChar]> {
    let mut out = Vec::new();
    let mut from = 0;
    for i in 1..line.chars.len() {
        let (a, b) = (&line.chars[i - 1], &line.chars[i]);
        if b.x - (a.x + a.width) > b.size * em {
            out.push(&line.chars[from..i]);
            from = i;
        }
    }
    if from < line.chars.len() {
        out.push(&line.chars[from..]);
    }
    out
}

fn chunk_text(chars: &[PdfChar]) -> String {
    let mut out = String::new();
    let mut end = f64::INFINITY;
    for c in chars {
        if c.x - end > c.size * 0.15 {
            out.push(' ');
        }
        out.push_str(&c.text);
        end = c.x + c.width;
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A line's cells against header spans. Text goes to the column whose header is at or left
/// of its start; a centred or right-aligned value starts left of its header, so when that
/// column already has text on the line, or its header ends before the value starts, a value
/// whose middle is under the next header goes there.
fn span_cells(line: &PdfLine, spans: &[(f64, f64)]) -> Vec<String> {
    let mut out = vec![String::new(); spans.len()];
    for ch in chunks(line, 0.8) {
        let (start, size) = (ch[0].x, ch[0].size);
        let end = ch.last().map_or(start, |l| l.x + l.width);
        let left = spans
            .iter()
            .rposition(|s| start + size * 0.1 >= s.0)
            .unwrap_or(0);
        let middle = (start + end) / 2.0;
        let next = spans.get(left + 1).filter(|n| middle + size >= n.0);
        let col = match next {
            Some(n) if !out[left].is_empty() || (start > spans[left].1 && end <= n.1 + size) => {
                left + 1
            }
            _ => left,
        };
        if !out[col].is_empty() {
            out[col].push(' ');
        }
        out[col].push_str(&chunk_text(ch));
    }
    out
}

/// [`pdf_table`] for any header test; `header_line` is 0 when no line is a header, and each
/// line is then one cell.
pub(crate) fn raw_table(
    lines: &[PdfLine],
    header_line: Option<usize>,
    is_header: &dyn Fn(&[String]) -> bool,
) -> Result<PdfTable, PullSheetError> {
    let at = match header_line {
        Some(n) if n >= 1 && n <= lines.len() => Some(n - 1),
        Some(n) => {
            return Err(PullSheetError::BadMapping(format!(
                "ligne d'en-tête {n} introuvable (ligne vide ou hors de la feuille)"
            )));
        }
        None => lines
            .iter()
            .take(RAW_HEAD_LINES)
            .position(|l| is_header(&span_cells(l, &header_spans(l)))),
    };
    let pages = lines.iter().map(|l| l.page).collect();
    let Some(at) = at else {
        return Ok(PdfTable {
            records: lines
                .iter()
                .enumerate()
                .map(|(i, l)| (i + 1, vec![chunk_text(&l.chars)]))
                .collect(),
            header_line: 0,
            notes: Vec::new(),
            pages,
        });
    };
    let spans = header_spans(&lines[at]);
    let header = span_cells(&lines[at], &spans);
    let mut records = Vec::with_capacity(lines.len());
    let mut notes = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let row = span_cells(l, &spans);
        if i > at && row == header {
            notes.push(RowIssue {
                row: i + 1,
                message: format!("page {} : en-tête répété, ignoré", l.page),
            });
            continue;
        }
        records.push((i + 1, row));
    }
    Ok(PdfTable {
        records,
        header_line: at + 1,
        notes,
        pages,
    })
}
