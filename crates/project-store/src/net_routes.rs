//! Network routes (migration 47): one JSON document. The application layer
//! parses and validates it (`cablepath_signalnet::RouteBook`).

use crate::{ProjectStore, StoreError};
use rusqlite::{OptionalExtension, params};

impl ProjectStore {
    /// Replace the routes document. `None` removes it.
    pub fn save_net_routes(&mut self, json: Option<&str>) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM net_routes", [])?;
        if let Some(j) = json {
            tx.execute(
                "INSERT INTO net_routes (id, json) VALUES (1, ?1)",
                params![j],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn load_net_routes(&self) -> Result<Option<String>, StoreError> {
        Ok(self
            .conn
            .query_row("SELECT json FROM net_routes WHERE id = 1", [], |r| r.get(0))
            .optional()?)
    }
}
