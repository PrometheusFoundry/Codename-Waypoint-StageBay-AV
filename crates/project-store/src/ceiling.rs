//! Ceiling height (migration 45, ADR-0017): the plan is 2D, so the vertical
//! run of a cable is a project rule the operator sets, with an approver and
//! a date like slack. Never assumed: no row means no height. Every change,
//! a removal included, is appended to a history.

use crate::{ProjectStore, StoreError};
use rusqlite::{OptionalExtension, params};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CeilingRecord {
    pub height_um: i64,
    pub approved_by: Option<String>,
    pub approved_date: Option<String>,
    pub revision: u32,
}

impl ProjectStore {
    pub fn ceiling(&self) -> Result<Option<CeilingRecord>, StoreError> {
        Ok(self
            .conn
            .query_row(
                "SELECT height_um, approved_by, approved_date, revision
                 FROM ceiling_height WHERE id = 1",
                [],
                |r| {
                    Ok(CeilingRecord {
                        height_um: r.get(0)?,
                        approved_by: r.get(1)?,
                        approved_date: r.get(2)?,
                        revision: r.get(3)?,
                    })
                },
            )
            .optional()?)
    }

    /// Set (`Some`) or remove (`None`) the ceiling height. The revision is
    /// one above the highest ever recorded, removals included. Returns the
    /// stored record.
    pub fn set_ceiling(
        &mut self,
        height_um: Option<i64>,
        approved_by: Option<&str>,
        approved_date: Option<&str>,
    ) -> Result<Option<CeilingRecord>, StoreError> {
        if let Some(h) = height_um
            && h <= 0
        {
            return Err(StoreError::Corrupt("hauteur de plafond : > 0".into()));
        }
        let tx = self.conn.transaction()?;
        let revision: i64 = tx.query_row(
            "SELECT COALESCE(MAX(revision), 0) + 1 FROM ceiling_height_history",
            [],
            |r| r.get(0),
        )?;
        tx.execute(
            "INSERT INTO ceiling_height_history (revision, height_um, approved_by, approved_date)
             VALUES (?1, ?2, ?3, ?4)",
            params![revision, height_um, approved_by, approved_date],
        )?;
        tx.execute("DELETE FROM ceiling_height", [])?;
        if let Some(h) = height_um {
            tx.execute(
                "INSERT INTO ceiling_height (id, height_um, approved_by, approved_date, revision)
                 VALUES (1, ?1, ?2, ?3, ?4)",
                params![h, approved_by, approved_date, revision],
            )?;
        }
        tx.commit()?;
        self.ceiling()
    }
}
