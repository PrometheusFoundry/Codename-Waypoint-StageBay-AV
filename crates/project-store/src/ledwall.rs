//! LED wall project (migration 16): one JSON document, written and read in one transaction.
//! The store keeps the text as given; the application layer parses and validates it, so the store
//! has no dependency on the planner crate.

use crate::{ProjectStore, StoreError};
use rusqlite::{OptionalExtension, params};

impl ProjectStore {
    /// Replace the LED wall project. `None` removes it.
    pub fn save_led_project(&mut self, json: Option<&str>) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM led_project", [])?;
        if let Some(j) = json {
            tx.execute(
                "INSERT INTO led_project (id, json) VALUES (1, ?1)",
                params![j],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn load_led_project(&self) -> Result<Option<String>, StoreError> {
        Ok(self
            .conn
            .query_row("SELECT json FROM led_project WHERE id = 1", [], |r| {
                r.get(0)
            })
            .optional()?)
    }
}
