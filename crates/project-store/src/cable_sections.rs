//! Cable path sections (migration 54): a department's own list of parts, for
//! example Sound > Main stage, Sound > Delay towers. A traced route names its
//! section by text (`traced_routes.section`). A section is a label: no
//! length, total or export value depends on which one a cable is in.

use crate::{ProjectStore, StoreError};
use rusqlite::params;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CableSectionRecord {
    /// `cable_departments.key`.
    pub department: String,
    pub name: String,
    pub position: i64,
}

/// A section name: 1 to 40 characters once trimmed, spaces collapsed.
pub fn clean_section_name(name: &str) -> Result<String, StoreError> {
    let n = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if n.is_empty() || n.chars().count() > 40 {
        return Err(StoreError::Corrupt(
            "nom de section : 1 à 40 caractères".into(),
        ));
    }
    Ok(n)
}

impl ProjectStore {
    /// Every section, by department order then creation order.
    pub fn cable_sections(&self) -> Result<Vec<CableSectionRecord>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT department, name, position FROM cable_sections
             ORDER BY department, position",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(CableSectionRecord {
                department: r.get(0)?,
                name: r.get(1)?,
                position: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Add a section to a department. An unknown department is refused; a
    /// name already in that department (any case) returns the existing one,
    /// so typing "main stage" twice never makes two.
    pub fn add_cable_section(
        &mut self,
        department: &str,
        name: &str,
    ) -> Result<CableSectionRecord, StoreError> {
        let name = clean_section_name(name)?;
        if !self
            .cable_departments()?
            .iter()
            .any(|d| d.key == department)
        {
            return Err(StoreError::Corrupt(format!(
                "département inconnu : {department}"
            )));
        }
        if let Some(s) = self
            .cable_sections()?
            .into_iter()
            .find(|s| s.department == department && s.name.to_lowercase() == name.to_lowercase())
        {
            return Ok(s);
        }
        let tx = self.conn.transaction()?;
        let position: i64 = tx.query_row(
            "SELECT COALESCE(MAX(position) + 1, 0) FROM cable_sections WHERE department = ?1",
            [department],
            |r| r.get(0),
        )?;
        tx.execute(
            "INSERT INTO cable_sections (department, name, position) VALUES (?1, ?2, ?3)",
            params![department, name, position],
        )?;
        tx.commit()?;
        Ok(CableSectionRecord {
            department: department.to_string(),
            name,
            position,
        })
    }
}
