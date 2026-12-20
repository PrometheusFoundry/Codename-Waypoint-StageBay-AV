//! Run of show (migration 15): cues in order with an estimated length in ms.
//! One call saves or loads the whole list in one transaction.

use crate::{ProjectStore, StoreError};
use rusqlite::params;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShowRecord {
    /// (cue name, estimated length in ms), in running order.
    pub cues: Vec<(String, i64)>,
}

impl ProjectStore {
    /// Replace the whole run of show, all or nothing. A blank name or a
    /// negative length is refused by the table.
    pub fn save_show(&mut self, r: &ShowRecord) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM show_cues", [])?;
        for (i, (name, ms)) in r.cues.iter().enumerate() {
            tx.execute(
                "INSERT INTO show_cues (position, name, duration_ms) VALUES (?1, ?2, ?3)",
                params![i as i64, name, ms],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn load_show(&self) -> Result<ShowRecord, StoreError> {
        let cues = self
            .conn
            .prepare("SELECT name, duration_ms FROM show_cues ORDER BY position")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(ShowRecord { cues })
    }
}
