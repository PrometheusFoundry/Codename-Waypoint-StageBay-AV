//! Cable labels: sheet geometry, `{field}` fill and a CSV of fields.
//!
//! Pure and deterministic: no UI, no I/O, no network. Sheet sizes are in
//! inches (imperial-first). Label idea and sheet-slot logic follow the MIT
//! licensed ledwalltool `Labels.swift` (Copyright (c) 2026 Sam Anderson); this
//! is an independent Rust implementation, no code copied.
//!
//! Sheet presets use the published Avery layouts as remembered by the author:
//! UNVERIFIED against a printed sheet. Print one test page before real use.

use std::collections::BTreeMap;

/// A flat sheet of labels. All sizes in inches.
#[derive(Debug, Clone, PartialEq)]
pub struct LabelSheet {
    pub id: &'static str,
    pub name: &'static str,
    pub page_w: f64,
    pub page_h: f64,
    pub cols: u32,
    pub rows: u32,
    pub label_w: f64,
    pub label_h: f64,
    /// Left margin to the first label.
    pub left: f64,
    /// Top margin to the first label.
    pub top: f64,
    /// Distance from one label's left edge to the next column's.
    pub h_pitch: f64,
    /// Distance from one label's top edge to the next row's.
    pub v_pitch: f64,
}

/// Placement of one label on a page. Origin is the page's top-left corner.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

pub const PRESETS: [LabelSheet; 3] = [
    LabelSheet {
        id: "avery-5160",
        name: "Avery 5160 (1 x 2-5/8 in, 30 up)",
        page_w: 8.5,
        page_h: 11.0,
        cols: 3,
        rows: 10,
        label_w: 2.625,
        label_h: 1.0,
        left: 0.1875,
        top: 0.5,
        h_pitch: 2.75,
        v_pitch: 1.0,
    },
    LabelSheet {
        id: "avery-5163",
        name: "Avery 5163 (2 x 4 in, 10 up)",
        page_w: 8.5,
        page_h: 11.0,
        cols: 2,
        rows: 5,
        label_w: 4.0,
        label_h: 2.0,
        left: 0.15625,
        top: 0.5,
        h_pitch: 4.1875,
        v_pitch: 2.0,
    },
    LabelSheet {
        id: "avery-5167",
        name: "Avery 5167 (1/2 x 1-3/4 in, 80 up)",
        page_w: 8.5,
        page_h: 11.0,
        cols: 4,
        rows: 20,
        label_w: 1.75,
        label_h: 0.5,
        left: 0.28125,
        top: 0.5,
        h_pitch: 2.0625,
        v_pitch: 0.5,
    },
];

pub fn preset(id: &str) -> Option<&'static LabelSheet> {
    PRESETS.iter().find(|s| s.id == id)
}

impl LabelSheet {
    pub fn per_page(&self) -> u32 {
        self.cols * self.rows
    }

    /// Frame of slot `i` (0-based, row-major) on a page.
    pub fn frame(&self, i: u32) -> Frame {
        let (c, r) = (i % self.cols, (i / self.cols) % self.rows);
        Frame {
            x: self.left + f64::from(c) * self.h_pitch,
            y: self.top + f64::from(r) * self.v_pitch,
            w: self.label_w,
            h: self.label_h,
        }
    }
}

/// One label's field values, e.g. `from`, `to`, `length`, `type`, `tag`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LabelRecord {
    pub values: BTreeMap<String, String>,
    /// How many copies to print (0 prints none).
    pub copies: u32,
}

/// Replace `{name}` with the record's value. An unknown field stays visible as
/// `{name}` so a typo in a template is seen, never silently blank.
pub fn fill(template: &str, rec: &LabelRecord) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('}') {
            Some(close) => {
                let key = &after[..close];
                match rec.values.get(key) {
                    Some(v) => out.push_str(v),
                    None => {
                        out.push('{');
                        out.push_str(key);
                        out.push('}');
                    }
                }
                rest = &after[close + 1..];
            }
            None => {
                out.push_str(&rest[open..]);
                return out;
            }
        }
    }
    out.push_str(rest);
    out
}

/// One printed label: which record, which page and slot, where.
#[derive(Debug, Clone, PartialEq)]
pub struct Placement {
    pub record: usize,
    pub page: u32,
    pub slot: u32,
    pub frame: Frame,
}

/// Lay records out on sheets. `start_slot` skips used labels on the first page
/// (a part-used sheet). A slot past the page wraps to the next page.
pub fn layout(records: &[LabelRecord], sheet: &LabelSheet, start_slot: u32) -> Vec<Placement> {
    let per = sheet.per_page().max(1);
    let mut n = start_slot;
    let mut out = Vec::new();
    for (record, rec) in records.iter().enumerate() {
        for _ in 0..rec.copies {
            out.push(Placement {
                record,
                page: n / per,
                slot: n % per,
                frame: sheet.frame(n % per),
            });
            n += 1;
        }
    }
    out
}

/// How `labels` labels fill the sheet from `start_slot`: the page count and
/// which slots of the first page are used. Drives the preview in the UI.
pub fn first_page_usage(sheet: &LabelSheet, labels: u32, start_slot: u32) -> (u32, Vec<bool>) {
    let per = sheet.per_page().max(1);
    let start = start_slot % per;
    let pages = if labels == 0 {
        1
    } else {
        (start + labels).div_ceil(per)
    };
    let used = (0..per).map(|i| i >= start && i - start < labels).collect();
    (pages, used)
}

fn guard(s: &str) -> String {
    // Same formula-injection guard as cablepath-export's CSV.
    // Leading blanks/NUL/newlines are skipped: spreadsheets still read the
    // formula behind them.
    if matches!(
        s.trim_start_matches([' ', '\0', '\n']).chars().next(),
        Some('=' | '+' | '-' | '@' | '\t' | '\r')
    ) || s.starts_with(['\0', '\n'])
    {
        format!("'{s}")
    } else {
        s.to_string()
    }
}

fn quote(s: &str) -> String {
    if s.contains([',', '"', '\r', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// CSV of the label fields, one row per copy, for other label software.
/// UTF-8 with BOM, CRLF endings, text cells guarded against formula injection.
pub fn to_csv(records: &[LabelRecord], fields: &[&str]) -> String {
    let mut out = String::from("\u{feff}");
    out.push_str(
        &fields
            .iter()
            .map(|f| quote(&guard(f)))
            .collect::<Vec<_>>()
            .join(","),
    );
    out.push_str("\r\n");
    for rec in records {
        for _ in 0..rec.copies {
            let row: Vec<String> = fields
                .iter()
                .map(|f| quote(&guard(rec.values.get(*f).map_or("", String::as_str))))
                .collect();
            out.push_str(&row.join(","));
            out.push_str("\r\n");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(pairs: &[(&str, &str)], copies: u32) -> LabelRecord {
        LabelRecord {
            values: pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            copies,
        }
    }

    #[test]
    fn fill_replaces_known_and_keeps_unknown_visible() {
        let r = rec(&[("from", "FOH"), ("len", "150 ft")], 1);
        assert_eq!(fill("{from} -> {to} ({len})", &r), "FOH -> {to} (150 ft)");
        assert_eq!(fill("open {brace", &r), "open {brace");
    }

    #[test]
    fn presets_fit_on_the_page() {
        for s in &PRESETS {
            let last = s.frame(s.per_page() - 1);
            assert!(last.x + last.w <= s.page_w + 1e-9, "{} too wide", s.id);
            assert!(last.y + last.h <= s.page_h + 1e-9, "{} too tall", s.id);
        }
        assert_eq!(preset("avery-5160").unwrap().per_page(), 30);
    }

    #[test]
    fn layout_wraps_pages_and_honours_start_slot() {
        let s = preset("avery-5163").unwrap(); // 10 per page
        let recs = [rec(&[], 3), rec(&[], 2)];
        let p = layout(&recs, s, 8);
        assert_eq!(p.len(), 5);
        assert_eq!((p[0].page, p[0].slot), (0, 8));
        assert_eq!((p[1].page, p[1].slot), (0, 9));
        assert_eq!((p[2].page, p[2].slot), (1, 0));
        assert_eq!(p[3].record, 1);
        assert_eq!(p[2].frame, s.frame(0));
    }

    #[test]
    fn first_page_usage_counts_pages_and_used_slots() {
        let s = preset("avery-5163").unwrap(); // 10 per page
        let (pages, used) = first_page_usage(s, 5, 8);
        assert_eq!(pages, 2);
        assert_eq!(used.iter().filter(|u| **u).count(), 2); // slots 8 and 9
        assert!(used[8] && used[9] && !used[0]);
        assert_eq!(first_page_usage(s, 0, 3).0, 1);
        assert_eq!(first_page_usage(s, 10, 0).0, 1);
        assert_eq!(first_page_usage(s, 11, 0).0, 2);
    }

    #[test]
    fn csv_has_one_row_per_copy_and_guards_formulas() {
        let recs = [
            rec(&[("tag", "=SUM(A1)"), ("note", "a,b")], 2),
            rec(&[("tag", "C2")], 0),
        ];
        let csv = to_csv(&recs, &["tag", "note"]);
        assert_eq!(
            csv,
            "\u{feff}tag,note\r\n'=SUM(A1),\"a,b\"\r\n'=SUM(A1),\"a,b\"\r\n"
        );
    }
}
