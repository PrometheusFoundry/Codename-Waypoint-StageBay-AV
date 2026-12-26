//! Project intake (migration 44): the record of applied drops, and the one transaction that
//! writes what an apply changes (ADR-0016). The application layer parses and validates.

use crate::{ProjectStore, StoreError};
use rusqlite::{OptionalExtension, params};

/// The documents one intake apply replaces. `None` leaves that document as it is.
#[derive(Clone, Copy, Debug, Default)]
pub struct IntakeDocs<'a> {
    pub gear: Option<&'a str>,
    pub racks: Option<&'a str>,
    pub ip_plan: Option<&'a str>,
    pub led_project: Option<&'a str>,
    pub rigging: Option<&'a str>,
    pub audio_strips: Option<&'a str>,
    pub intake: Option<&'a str>,
}

impl ProjectStore {
    /// Replace every given document in one transaction: all of them or none.
    pub fn save_intake(&mut self, docs: IntakeDocs) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        // Table names are literals, never user text.
        for (table, json) in [
            ("gear_project", docs.gear),
            ("rack_project", docs.racks),
            ("ip_plan_project", docs.ip_plan),
            ("led_project", docs.led_project),
            ("rigging_project", docs.rigging),
            ("audio_strips", docs.audio_strips),
            ("intake_project", docs.intake),
        ] {
            let Some(j) = json else { continue };
            tx.execute(&format!("DELETE FROM {table}"), [])?;
            tx.execute(
                &format!("INSERT INTO {table} (id, json) VALUES (1, ?1)"),
                params![j],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn load_intake(&self) -> Result<Option<String>, StoreError> {
        Ok(self
            .conn
            .query_row("SELECT json FROM intake_project WHERE id = 1", [], |r| {
                r.get(0)
            })
            .optional()?)
    }
}
