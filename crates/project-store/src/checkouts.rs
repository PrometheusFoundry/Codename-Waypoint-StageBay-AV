//! "Checked out by" notes (ideas phase 4, slice S5; migration 50).
//!
//! Advisory only. With no server, two operators can still edit the same record
//! in two copies of the project; a checkout tells the others who has it, so
//! they can ask first. It blocks nothing: conflicts are still decided by
//! `base_revision` when change packages are imported. The table is an
//! append-only log; the current holder is the latest row of a record when that
//! row is a checkout. Nobody's note is erased, and taking over from someone is
//! its own logged action.

use crate::{ProjectStore, StoreError};
use cablepath_showfile::{WriteError, check_actor};
use rusqlite::{OptionalExtension, params};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checkout {
    pub record_id: String,
    pub person: String,
    pub at: String,
    pub note: String,
}

impl ProjectStore {
    /// Who holds `record_id` right now, if anyone.
    pub fn checkout_of(&self, record_id: &str) -> Result<Option<Checkout>, StoreError> {
        Ok(self
            .conn
            .query_row(
                "SELECT record_id, person, at, note FROM sf_checkout_log
                 WHERE record_id = ?1 AND action IN ('out', 'taken', 'in')
                 ORDER BY id DESC LIMIT 1",
                params![record_id],
                |r| {
                    Ok((
                        Checkout {
                            record_id: r.get(0)?,
                            person: r.get(1)?,
                            at: r.get(2)?,
                            note: r.get(3)?,
                        },
                        0,
                    ))
                },
            )
            .optional()?
            .and_then(|(c, _)| self.is_held(&c).then_some(c)))
    }

    fn is_held(&self, c: &Checkout) -> bool {
        self.conn
            .query_row(
                "SELECT action FROM sf_checkout_log WHERE record_id = ?1 ORDER BY id DESC LIMIT 1",
                params![c.record_id],
                |r| r.get::<_, String>(0),
            )
            .map(|a| a != "in")
            .unwrap_or(false)
    }

    /// Everything currently checked out, oldest first.
    pub fn list_checkouts(&self) -> Result<Vec<Checkout>, StoreError> {
        let ids: Vec<String> = self
            .conn
            .prepare("SELECT DISTINCT record_id FROM sf_checkout_log ORDER BY record_id")?
            .query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        let mut out = Vec::new();
        for id in ids {
            if let Some(c) = self.checkout_of(&id)? {
                out.push(c);
            }
        }
        out.sort_by(|a, b| a.at.cmp(&b.at).then(a.record_id.cmp(&b.record_id)));
        Ok(out)
    }

    fn log_checkout(
        &mut self,
        record_id: &str,
        person: &str,
        action: &str,
        note: &str,
    ) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT INTO sf_checkout_log (record_id, person, action, note) VALUES (?1, ?2, ?3, ?4)",
            params![record_id, person, action, note],
        )?;
        Ok(())
    }

    fn need_record(&self, id: &str) -> Result<(), StoreError> {
        if self.get_record(id)?.is_none() {
            return Err(WriteError::NotFound(id.to_string()).into());
        }
        Ok(())
    }

    /// Mark a record as being edited by `person`. If someone else holds it the
    /// call is refused and the holder is in the error text; holding it yourself
    /// again just refreshes nothing and succeeds.
    pub fn check_out(
        &mut self,
        record_id: &str,
        person: &str,
        note: &str,
    ) -> Result<(), StoreError> {
        check_actor(person)?;
        self.need_record(record_id)?;
        match self.checkout_of(record_id)? {
            Some(c) if c.person == person => Ok(()),
            Some(c) => Err(WriteError::NotFound(format!(
                "{record_id} is checked out by {} since {}",
                c.person, c.at
            ))
            .into()),
            None => self.log_checkout(record_id, person, "out", note),
        }
    }

    /// Give a record back. Only the holder can; anyone else must `take_over`.
    pub fn check_in(&mut self, record_id: &str, person: &str) -> Result<(), StoreError> {
        check_actor(person)?;
        match self.checkout_of(record_id)? {
            Some(c) if c.person == person => self.log_checkout(record_id, person, "in", ""),
            Some(c) => Err(WriteError::NotFound(format!(
                "{record_id} is checked out by {}, not by {person}",
                c.person
            ))
            .into()),
            None => Ok(()),
        }
    }

    /// Take a record from whoever holds it (for example a colleague who left).
    /// Logged with the reason; the previous holder stays in the log.
    pub fn take_over(
        &mut self,
        record_id: &str,
        person: &str,
        reason: &str,
    ) -> Result<(), StoreError> {
        check_actor(person)?;
        self.need_record(record_id)?;
        if reason.trim().is_empty() {
            return Err(
                WriteError::NotFound("a reason is needed to take over a record".into()).into(),
            );
        }
        self.log_checkout(record_id, person, "taken", reason.trim())
    }
}
