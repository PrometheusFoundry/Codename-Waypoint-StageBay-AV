//! Cable label template (migration 53, ADR-0022): three text lines with
//! `{field}` placeholders. The first line is printed bold. The store only
//! checks shape; the caller checks field names (it knows the field list).

use crate::{ProjectStore, StoreError};

pub const DEFAULT_LABEL_LINES: [&str; 3] = ["{cable}", "{from} > {to}", "{length}  {type}"];

const MAX_LINE_CHARS: usize = 80;

/// Three lines, each 1 to 80 characters without control characters.
pub fn check_label_lines(lines: &[String]) -> Result<[String; 3], StoreError> {
    let bad = |m: &str| StoreError::Corrupt(format!("modèle d'étiquette : {m}"));
    if lines.len() != 3 {
        return Err(bad("trois lignes attendues"));
    }
    let mut out: [String; 3] = Default::default();
    for (i, l) in lines.iter().enumerate() {
        let l = l.trim();
        if l.is_empty() || l.chars().count() > MAX_LINE_CHARS {
            return Err(bad("chaque ligne : 1 à 80 caractères"));
        }
        if l.chars().any(char::is_control) {
            return Err(bad("caractères de contrôle refusés"));
        }
        out[i] = l.to_string();
    }
    Ok(out)
}

impl ProjectStore {
    pub fn label_lines(&self) -> Result<[String; 3], StoreError> {
        Ok(self.conn.query_row(
            "SELECT line1, line2, line3 FROM cable_label_template WHERE id = 1",
            [],
            |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?]),
        )?)
    }

    pub fn set_label_lines(&mut self, lines: &[String]) -> Result<[String; 3], StoreError> {
        let l = check_label_lines(lines)?;
        self.conn.execute(
            "UPDATE cable_label_template SET line1 = ?1, line2 = ?2, line3 = ?3 WHERE id = 1",
            rusqlite::params![l[0], l[1], l[2]],
        )?;
        Ok(l)
    }
}
