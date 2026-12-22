//! Rigging and optics setups (migration 31): one JSON document, written and read in one
//! transaction. The application layer parses and validates it.

use crate::{ProjectStore, StoreError};
use rusqlite::{OptionalExtension, params};

impl ProjectStore {
    /// Replace the rigging document. `None` removes it.
    pub fn save_rigging(&mut self, json: Option<&str>) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM rigging_project", [])?;
        if let Some(j) = json {
            tx.execute(
                "INSERT INTO rigging_project (id, json) VALUES (1, ?1)",
                params![j],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn load_rigging(&self) -> Result<Option<String>, StoreError> {
        Ok(self
            .conn
            .query_row("SELECT json FROM rigging_project WHERE id = 1", [], |r| {
                r.get(0)
            })
            .optional()?)
    }
}
