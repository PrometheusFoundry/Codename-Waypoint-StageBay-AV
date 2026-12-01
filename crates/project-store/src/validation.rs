//! Reviewer acceptance of validation warnings (migration 13). One current
//! acceptance per issue id; every acceptance and withdrawal is appended to
//! a history the database refuses to update or delete. Each call is one
//! transaction: the acceptance and its history row are saved together.

use crate::{ProjectStore, StoreError};
use rusqlite::{OptionalExtension, params};

/// A current acceptance. `accepted_at` is UTC, set by the store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DispositionRecord {
    pub issue_id: String,
    pub code: String,
    /// The warning as it read when accepted.
    pub message: String,
    pub reviewer: String,
    pub reason: String,
    pub accepted_at: String,
}

/// One history entry. `action`: "accepted" or "withdrawn".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DispositionHistoryRecord {
    pub issue_id: String,
    pub code: String,
    pub message: String,
    pub action: String,
    pub reviewer: String,
    pub reason: String,
    pub recorded_at: String,
}

const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%SZ', 'now')";

impl ProjectStore {
    /// Current acceptances, by issue id.
    pub fn load_dispositions(&self) -> Result<Vec<DispositionRecord>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT issue_id, code, message, reviewer, reason, accepted_at
             FROM validation_dispositions ORDER BY issue_id",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(DispositionRecord {
                issue_id: row.get(0)?,
                code: row.get(1)?,
                message: row.get(2)?,
                reviewer: row.get(3)?,
                reason: row.get(4)?,
                accepted_at: row.get(5)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Accept a warning (replaces an earlier acceptance of the same issue)
    /// and append it to the history, in one transaction. The caller checks
    /// that reviewer and reason are not blank; the table refuses them too.
    pub fn accept_issue(
        &mut self,
        issue_id: &str,
        code: &str,
        message: &str,
        reviewer: &str,
        reason: &str,
    ) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        tx.execute(
            &format!(
                "INSERT OR REPLACE INTO validation_dispositions
                    (issue_id, code, message, reviewer, reason, accepted_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, {NOW})"
            ),
            params![issue_id, code, message, reviewer, reason],
        )?;
        tx.execute(
            &format!(
                "INSERT INTO validation_disposition_history
                    (issue_id, code, message, action, reviewer, reason, recorded_at)
                 VALUES (?1, ?2, ?3, 'accepted', ?4, ?5, {NOW})"
            ),
            params![issue_id, code, message, reviewer, reason],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Withdraw an acceptance: the warning is open again. The history keeps
    /// who withdrew it and the reason that was withdrawn. `Ok(false)` when
    /// there was no acceptance (nothing written).
    pub fn withdraw_issue(&mut self, issue_id: &str, reviewer: &str) -> Result<bool, StoreError> {
        let tx = self.conn.transaction()?;
        let found: Option<(String, String, String)> = tx
            .query_row(
                "SELECT code, message, reason FROM validation_dispositions WHERE issue_id = ?1",
                [issue_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let Some((code, message, reason)) = found else {
            return Ok(false);
        };
        tx.execute(
            "DELETE FROM validation_dispositions WHERE issue_id = ?1",
            [issue_id],
        )?;
        tx.execute(
            &format!(
                "INSERT INTO validation_disposition_history
                    (issue_id, code, message, action, reviewer, reason, recorded_at)
                 VALUES (?1, ?2, ?3, 'withdrawn', ?4, ?5, {NOW})"
            ),
            params![issue_id, code, message, reviewer, reason],
        )?;
        tx.commit()?;
        Ok(true)
    }

    /// Every acceptance and withdrawal, oldest first.
    pub fn disposition_history(&self) -> Result<Vec<DispositionHistoryRecord>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT issue_id, code, message, action, reviewer, reason, recorded_at
             FROM validation_disposition_history ORDER BY seq",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(DispositionHistoryRecord {
                issue_id: row.get(0)?,
                code: row.get(1)?,
                message: row.get(2)?,
                action: row.get(3)?,
                reviewer: row.get(4)?,
                reason: row.get(5)?,
                recorded_at: row.get(6)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}
