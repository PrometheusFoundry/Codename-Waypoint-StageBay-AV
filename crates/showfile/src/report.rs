//! Consolidated reports (ADR-0010 phase 7): the data model and the CSV
//! writer. Pure: no I/O, no clock (the caller passes `generated_at`).
//!
//! A report is a list of plain text tables. The store builds them from the
//! authoritative rows; `cablepath-export` renders the same model as XLSX and
//! PDF. Nothing is computed here, so a report never states more than the
//! records say: an empty cell is an empty cell, never a guess.

/// Language of headers and fixed sentences. English is the default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    Fr,
    #[default]
    En,
}

impl Lang {
    pub fn pick(self, fr: &'static str, en: &'static str) -> &'static str {
        match self {
            Lang::Fr => fr,
            Lang::En => en,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Table {
    pub title: String,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub title: String,
    /// What the report covers, e.g. the show name and "Master" or a
    /// department name.
    pub scope: String,
    /// ISO date-time, supplied by the caller.
    pub generated_at: String,
    pub tables: Vec<Table>,
}

impl Table {
    pub fn new(title: &str, headers: &[&str]) -> Self {
        Table {
            title: title.to_string(),
            headers: headers.iter().map(|h| h.to_string()).collect(),
            rows: Vec::new(),
        }
    }

    pub fn push(&mut self, row: Vec<String>) {
        debug_assert_eq!(row.len(), self.headers.len());
        self.rows.push(row);
    }
}

/// A text cell never starts a formula in a spreadsheet: a leading `'` is
/// added when it would.
pub fn guard(s: &str) -> String {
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

fn record(out: &mut String, cells: &[String]) {
    let line = cells
        .iter()
        .map(|c| quote(&guard(c)))
        .collect::<Vec<_>>()
        .join(",");
    out.push_str(&line);
    out.push_str("\r\n");
}

/// UTF-8 with BOM, CRLF, RFC 4180 quoting. Header block (title, scope,
/// date), then each table as its title row, header row, data rows and a
/// blank line.
pub fn to_csv(r: &Report) -> Vec<u8> {
    let mut out = String::from("\u{feff}");
    record(&mut out, std::slice::from_ref(&r.title));
    record(&mut out, &[r.scope.clone(), r.generated_at.clone()]);
    for t in &r.tables {
        out.push_str("\r\n");
        record(&mut out, std::slice::from_ref(&t.title));
        record(&mut out, &t.headers);
        for row in &t.rows {
            record(&mut out, row);
        }
    }
    out.into_bytes()
}

/// A human label and a flat `key=value` summary of a record payload.
///
/// The label is the first of `name`, `label`, `title` that is a non-empty
/// string, else empty. The summary lists top-level scalar fields in key
/// order (nested values are skipped, never flattened or guessed), cut at
/// `max` characters with `...`.
pub fn payload_summary(payload: &str, max: usize) -> (String, String) {
    let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(payload)
    else {
        return (String::new(), String::new());
    };
    let label = ["name", "label", "title"]
        .iter()
        .find_map(|k| match map.get(*k) {
            Some(serde_json::Value::String(s)) if !s.trim().is_empty() => Some(s.clone()),
            _ => None,
        })
        .unwrap_or_default();
    let mut parts = Vec::new();
    for (k, v) in &map {
        let text = match v {
            serde_json::Value::String(s) => s.clone(),
            serde_json::Value::Number(n) => n.to_string(),
            serde_json::Value::Bool(b) => b.to_string(),
            _ => continue,
        };
        parts.push(format!("{k}={text}"));
    }
    let mut s = parts.join("; ");
    if s.chars().count() > max {
        s = s.chars().take(max.saturating_sub(3)).collect::<String>() + "...";
    }
    (label, s)
}
