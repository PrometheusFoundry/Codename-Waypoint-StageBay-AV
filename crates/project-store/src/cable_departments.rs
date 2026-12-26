//! Cable path departments (migration 26, ADR-0012): Electrical, Audio, Video
//! and Lighting out of the box, each with a colour and a visibility switch.
//! A traced route names its department by key (`traced_routes.department`,
//! saved with the rest of the workspace). Colour and visibility are display
//! only: no length, total or export value depends on them.

use crate::{ProjectStore, StoreError};
use rusqlite::params;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CableDepartmentRecord {
    pub key: String,
    pub position: i64,
    pub name_fr: String,
    pub name_en: String,
    /// `#rrggbb`, lowercase.
    pub color: String,
    pub visible: bool,
}

/// `#rrggbb` (any case), returned lowercase.
pub fn check_color(c: &str) -> Result<String, StoreError> {
    let c = c.trim().to_ascii_lowercase();
    let ok = c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|d| d.is_ascii_hexdigit());
    if ok {
        Ok(c)
    } else {
        Err(StoreError::Corrupt(format!(
            "couleur invalide : {c} (attendu #rrggbb)"
        )))
    }
}

/// A department key from a display name: lowercase `a-z0-9_`, starts with a
/// letter, at most 32 characters. Accents are folded.
pub fn key_from_name(name: &str) -> String {
    let mut k = String::new();
    for c in name.trim().chars() {
        let c = match c {
            'à' | 'â' | 'ä' | 'À' | 'Â' | 'Ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
            'î' | 'ï' | 'Î' | 'Ï' => 'i',
            'ô' | 'ö' | 'Ô' | 'Ö' => 'o',
            'ù' | 'û' | 'ü' | 'Ù' | 'Û' | 'Ü' => 'u',
            'ç' | 'Ç' => 'c',
            c => c.to_ascii_lowercase(),
        };
        if c.is_ascii_alphanumeric() {
            k.push(c);
        } else if !k.ends_with('_') && !k.is_empty() {
            k.push('_');
        }
    }
    let k = k.trim_end_matches('_').to_string();
    let k = if k.starts_with(|c: char| c.is_ascii_lowercase()) {
        k
    } else {
        format!("d_{k}")
    };
    k.chars()
        .take(32)
        .collect::<String>()
        .trim_end_matches('_')
        .to_string()
}

impl ProjectStore {
    pub fn cable_departments(&self) -> Result<Vec<CableDepartmentRecord>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT key, position, name_fr, name_en, color, visible
             FROM cable_departments ORDER BY position",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(CableDepartmentRecord {
                key: r.get(0)?,
                position: r.get(1)?,
                name_fr: r.get(2)?,
                name_en: r.get(3)?,
                color: r.get(4)?,
                visible: r.get::<_, i64>(5)? != 0,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Change the colour and/or visibility of a department.
    pub fn set_cable_department_style(
        &mut self,
        key: &str,
        color: Option<&str>,
        visible: Option<bool>,
    ) -> Result<(), StoreError> {
        let color = color.map(check_color).transpose()?;
        let tx = self.conn.transaction()?;
        let n = tx.execute(
            "UPDATE cable_departments
             SET color = COALESCE(?2, color), visible = COALESCE(?3, visible)
             WHERE key = ?1",
            params![key, color, visible.map(i64::from)],
        )?;
        if n == 0 {
            return Err(StoreError::Corrupt(format!("département inconnu : {key}")));
        }
        tx.commit()?;
        Ok(())
    }

    /// The department a typed name stands for: the existing one with the same
    /// key (its colour is kept), else a new one in `color`. This is what
    /// "Other" in the new-cable pop-up uses, so typing "audio" never makes a
    /// duplicate.
    pub fn ensure_cable_department(
        &mut self,
        name: &str,
        color: &str,
    ) -> Result<CableDepartmentRecord, StoreError> {
        let key = key_from_name(name);
        if let Some(d) = self.cable_departments()?.into_iter().find(|d| d.key == key) {
            return Ok(d);
        }
        self.add_cable_department(name, color)
    }

    /// Add a department at the end of the list. The key comes from the name;
    /// a name whose key is taken is refused.
    pub fn add_cable_department(
        &mut self,
        name: &str,
        color: &str,
    ) -> Result<CableDepartmentRecord, StoreError> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 40 {
            return Err(StoreError::Corrupt(
                "nom de département : 1 à 40 caractères".into(),
            ));
        }
        let color = check_color(color)?;
        let key = key_from_name(name);
        let tx = self.conn.transaction()?;
        let taken: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM cable_departments WHERE key = ?1)",
            [&key],
            |r| r.get(0),
        )?;
        if taken {
            return Err(StoreError::Corrupt(format!(
                "un département « {key} » existe déjà"
            )));
        }
        let position: i64 = tx.query_row(
            "SELECT COALESCE(MAX(position) + 1, 0) FROM cable_departments",
            [],
            |r| r.get(0),
        )?;
        tx.execute(
            "INSERT INTO cable_departments (key, position, name_fr, name_en, color, visible)
             VALUES (?1, ?2, ?3, ?3, ?4, 1)",
            params![key, position, name, color],
        )?;
        tx.commit()?;
        Ok(CableDepartmentRecord {
            key,
            position,
            name_fr: name.to_string(),
            name_en: name.to_string(),
            color,
            visible: true,
        })
    }
}
