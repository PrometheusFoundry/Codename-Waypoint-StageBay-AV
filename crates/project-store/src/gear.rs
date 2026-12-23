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

/// Racks (migration 29) and IP plan (migration 30): same shape as the equipment document.
/// Both refer to equipment by item id and never copy equipment data.
impl ProjectStore {
    pub fn save_racks(&mut self, json: Option<&str>) -> Result<(), StoreError> {
        self.save_doc("rack_project", json)
    }
    pub fn load_racks(&self) -> Result<Option<String>, StoreError> {
        self.load_doc("rack_project")
    }
    pub fn save_ip_plan(&mut self, json: Option<&str>) -> Result<(), StoreError> {
        self.save_doc("ip_plan_project", json)
    }
    pub fn load_ip_plan(&self) -> Result<Option<String>, StoreError> {
        self.load_doc("ip_plan_project")
    }

    pub fn save_gear_list(&mut self, json: Option<&str>) -> Result<(), StoreError> {
        self.save_doc("gear_list_project", json)
    }
    pub fn load_gear_list(&self) -> Result<Option<String>, StoreError> {
        self.load_doc("gear_list_project")
    }

    // `table` is one of the literals above, never user text.
    fn save_doc(&mut self, table: &str, json: Option<&str>) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        tx.execute(&format!("DELETE FROM {table}"), [])?;
        if let Some(j) = json {
            tx.execute(
                &format!("INSERT INTO {table} (id, json) VALUES (1, ?1)"),
                params![j],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    fn load_doc(&self, table: &str) -> Result<Option<String>, StoreError> {
        Ok(self
            .conn
            .query_row(&format!("SELECT json FROM {table} WHERE id = 1"), [], |r| {
                r.get(0)
            })
            .optional()?)
    }
}
