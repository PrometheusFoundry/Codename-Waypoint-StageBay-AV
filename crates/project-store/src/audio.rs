//! Audio strips (migration 38): one JSON document, written and read in one transaction.
//! The application layer parses and validates it (`cablepath_audio::scene::Scene`).

use crate::{ProjectStore, StoreError};
use rusqlite::{OptionalExtension, params};

impl ProjectStore {
    /// Replace the audio strips document. `None` removes it.
    pub fn save_audio_strips(&mut self, json: Option<&str>) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM audio_strips", [])?;
        if let Some(j) = json {
            tx.execute(
                "INSERT INTO audio_strips (id, json) VALUES (1, ?1)",
                params![j],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn load_audio_strips(&self) -> Result<Option<String>, StoreError> {
        Ok(self
            .conn
            .query_row("SELECT json FROM audio_strips WHERE id = 1", [], |r| {
                r.get(0)
            })
            .optional()?)
    }
}
