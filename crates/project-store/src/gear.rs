//! Equipment and patches (migration 28): one JSON document, written and read in one
//! transaction. The application layer parses and validates it.

use crate::{ProjectStore, StoreError};
use rusqlite::{OptionalExtension, params};

impl ProjectStore {
    /// Replace the equipment document. `None` removes it.
    pub fn save_gear(&mut self, json: Option<&str>) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM gear_project", [])?;
        if let Some(j) = json {
            tx.execute(
                "INSERT INTO gear_project (id, json) VALUES (1, ?1)",
                params![j],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn load_gear(&self) -> Result<Option<String>, StoreError> {
        Ok(self
            .conn
            .query_row("SELECT json FROM gear_project WHERE id = 1", [], |r| {
                r.get(0)
            })
            .optional()?)
    }
}
