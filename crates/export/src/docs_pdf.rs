//! Documentation set as one PDF (AV OFFICE parity A21, A38, A39; slice X of ADR-0014): any
//! number of titled tables (racks, IP list, gear list, their findings). The caller builds the
//! cells, so this crate stays free of the rack, IP and gear list models. Letter, portrait,
//! built-in fonts, no clock: the same input gives the same bytes.

use crate::pdf::{assemble, escape, fit};

const W: i32 = 612;
const H: i32 = 792;
const M: i32 = 36;
const ROW: i32 = 14;

/// One titled table. `header` and every row have the same number of cells; a longer row is
/// cut and a shorter one padded with empty cells.
pub struct DocTable {
    pub title: String,
    pub header: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

/// What the page header prints. `date` is passed in (no clock here).
pub struct DocsMeta {
    pub title: String,
    pub date: String,
    pub revision: String,
    pub french: bool,
}

fn text(c: &mut String, bold: bool, size: i32, x: i32, y: i32, s: &str) {
    c.push_str(&format!(
        "BT /F{} {size} Tf {x} {y} Td ({}) Tj ET\n",
        if bold { 2 } else { 1 },
        escape(s)
    ));
}

/// Column widths: equal share of the printable width.
fn widths(cols: usize) -> Vec<i32> {
    let cols = cols.max(1) as i32;
    vec![(W - 2 * M) / cols; cols as usize]
}

fn put_row(c: &mut String, bold: bool, y: i32, cells: &[String], w: &[i32]) {
    let mut x = M;
    for (i, width) in w.iter().enumerate() {
        let s = cells.get(i).map_or("", String::as_str);
        text(c, bold, 8, x + 2, y + 4, &fit(s, bold, 8, width - 4));
        x += width;
    }
}

/// The set as a PDF. No tables still gives one page with the header.
pub fn documentation_pdf(tables: &[DocTable], m: &DocsMeta) -> Vec<u8> {
    let mut pages: Vec<String> = vec![String::new()];
    let mut y = H - M - 40;
    let bottom = M + 20;
    for t in tables {
        let w = widths(t.header.len());
        // A title and its header row stay together at the bottom of a page.
        if y - 2 * ROW - 6 < bottom {
            pages.push(String::new());
            y = H - M - 40;
        }
        let page = pages.last_mut().unwrap();
        y -= ROW + 6;
        text(
            page,
            true,
            11,
            M,
            y + 4,
            &fit(&t.title, true, 11, W - 2 * M),
        );
        y -= ROW;
        put_row(page, true, y, &t.header, &w);
        page.push_str(&format!("0.5 w {M} {y} m {} {y} l S\n", W - M));
        for r in &t.rows {
            if y - ROW < bottom {
                pages.push(String::new());
                y = H - M - 40;
                let page = pages.last_mut().unwrap();
                put_row(page, true, y, &t.header, &w);
                page.push_str(&format!("0.5 w {M} {y} m {} {y} l S\n", W - M));
            }
            y -= ROW;
            let page = pages.last_mut().unwrap();
            put_row(page, false, y, r, &w);
            page.push_str(&format!("0.25 w {M} {y} m {} {y} l S\n", W - M));
        }
        y -= 8;
    }
    let of = pages.len();
    let pages: Vec<String> = pages
        .into_iter()
        .enumerate()
        .map(|(i, body)| {
            let mut c = String::new();
            text(
                &mut c,
                true,
                14,
                M,
                H - M - 12,
                &fit(&m.title, true, 14, 380),
            );
            let right = format!(
                "{} - {} {} - page {}/{}",
                m.date,
                if m.french { "r\u{e9}v." } else { "rev." },
                m.revision,
                i + 1,
                of
            );
            text(
                &mut c,
                false,
                8,
                W - M - 200,
                H - M - 10,
                &fit(&right, false, 8, 200),
            );
            c + &body
        })
        .collect();
    assemble(&pages, W, H, &m.title)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta() -> DocsMeta {
        DocsMeta {
            title: "Show A".into(),
            date: "2026-12-23".into(),
            revision: "A".into(),
            french: true,
        }
    }

    fn table(n: usize) -> DocTable {
        DocTable {
            title: "Baie 1".into(),
            header: vec!["U".into(), "Appareil".into()],
            rows: (0..n)
                .map(|i| vec![format!("U{i}"), format!("Dispositif {i}")])
                .collect(),
        }
    }

    #[test]
    fn it_is_a_pdf_and_deterministic() {
        let a = documentation_pdf(&[table(3)], &meta());
        assert!(a.starts_with(b"%PDF-1.4"));
        assert_eq!(a, documentation_pdf(&[table(3)], &meta()));
    }

    #[test]
    fn an_empty_set_still_gives_a_page() {
        let a = documentation_pdf(&[], &meta());
        let s = String::from_utf8_lossy(&a);
        assert!(s.contains("/Count 1"), "{s}");
    }

    #[test]
    fn long_tables_paginate_and_repeat_the_header() {
        let a = documentation_pdf(&[table(120)], &meta());
        let s = String::from_utf8_lossy(&a);
        assert!(
            s.contains("/Count 3") || s.contains("/Count 4"),
            "{}",
            &s[..400.min(s.len())]
        );
    }

    #[test]
    fn parentheses_in_cells_are_escaped() {
        let mut t = table(1);
        t.rows[0][1] = "Switch (c\u{153}ur) \\ test".into();
        let a = documentation_pdf(&[t], &meta());
        let s = String::from_utf8_lossy(&a);
        assert!(s.contains("Switch \\(c"), "{s}");
    }
}
