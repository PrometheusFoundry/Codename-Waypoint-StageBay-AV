//! Change management (migration 23, ADR-0010 phase 6).
//!
//! `raise_pending_changes` looks at every record revision written since it
//! last ran, asks `impact_of` who may be affected, and for each revision that
//! affects at least one other department stores a **change** with one
//! **notification** per affected department. A department closes its
//! notification once, with an outcome and a note; nothing is deleted and
//! nothing is closed for it. Open notifications are the unresolved
//! dependencies.
//!
//! Rules are evaluated when the sweep runs, so a rule added later does not
//! rewrite what was already swept. The first sweep on a project that had a
//! history before this migration starts after that history (the cursor is set
//! by the migration), so old revisions do not flood new departments.

use crate::{ProjectStore, StoreError};
use cablepath_showfile::{WriteError, check_actor};
use rusqlite::{OptionalExtension, params};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The department has taken the change into account.
    Acknowledged,
    /// The department looked and is not affected.
    NoImpact,
}

impl Outcome {
    fn code(self) -> &'static str {
        match self {
            Outcome::Acknowledged => "acknowledged",
            Outcome::NoImpact => "no_impact",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotificationRecord {
    pub id: i64,
    pub dept_id: String,
    /// Why: `rule:<id>` and `ref:<record>` entries, comma separated.
    pub via: String,
    /// `open`, `acknowledged` or `no_impact`.
    pub status: String,
    pub ack_by: Option<String>,
    pub ack_note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeRecord {
    pub id: i64,
    pub record_id: String,
    pub revision: i64,
    pub kind: String,
    pub owner_dept: Option<String>,
    pub whole_record: bool,
    pub changed_fields: Vec<String>,
    pub changed_by: String,
    pub created_at: String,
    pub notifications: Vec<NotificationRecord>,
}

/// For the Master dashboard: open notifications per department.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CoordinationSummary {
    pub open_total: i64,
    pub by_department: Vec<(String, i64)>,
}

fn fields_json(f: &[String]) -> String {
    // Field names are validated lowercase `a-z0-9_` in rules, but a payload
    // can hold any key, so escape.
    format!(
        "[{}]",
        f.iter()
            .map(|x| format!("\"{}\"", crate::showfile::json_esc(x)))
            .collect::<Vec<_>>()
            .join(",")
    )
}

impl ProjectStore {
    /// Raise changes for every revision written since the last sweep. All or
    /// nothing. Returns the ids of the changes it stored.
    pub fn raise_pending_changes(&mut self, actor: &str) -> Result<Vec<i64>, StoreError> {
        check_actor(actor)?;
        let cursor: i64 = self.conn.query_row(
            "SELECT last_rowid FROM sf_change_cursor WHERE id = 1",
            [],
            |r| r.get(0),
        )?;
        let pending: Vec<(i64, String, i64, String)> = self
            .conn
            .prepare(
                "SELECT rowid, record_id, revision, actor FROM sf_record_revision
                 WHERE rowid > ?1 AND kind NOT LIKE 'show.%' ORDER BY rowid",
            )?
            .query_map([cursor], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })?
            .collect::<Result<_, _>>()?;
        let max: i64 = self.conn.query_row(
            "SELECT COALESCE(MAX(rowid), 0) FROM sf_record_revision",
            [],
            |r| r.get(0),
        )?;
        // Compute first (reads), then write in one transaction.
        let mut work = Vec::new();
        for (_, id, rev, by) in &pending {
            let imp = self.impact_of(id, *rev)?;
            if imp.departments.is_empty() {
                continue;
            }
            let rec = self.record_history(id)?;
            let kind = rec
                .iter()
                .find(|r| r.revision == *rev)
                .map(|r| r.kind.clone())
                .unwrap_or_default();
            let owner = rec
                .iter()
                .find(|r| r.revision == *rev)
                .and_then(|r| r.owner_dept.clone());
            work.push((imp, kind, owner, by.clone()));
        }
        let tx = self.conn.transaction()?;
        let mut made = Vec::new();
        for (imp, kind, owner, by) in work {
            tx.execute(
                "INSERT INTO sf_change (record_id, revision, kind, owner_dept, whole_record, changed_fields, changed_by, raised_by)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![imp.record_id, imp.revision, kind, owner, imp.whole_record, fields_json(&imp.changed_fields), by, actor],
            )?;
            let cid = tx.last_insert_rowid();
            for dept in &imp.departments {
                let mut why: Vec<String> = imp
                    .rules
                    .iter()
                    .filter(|r| &r.to_dept == dept)
                    .map(|r| format!("rule:{}", r.rule_id))
                    .chain(
                        imp.referencing
                            .iter()
                            .filter(|r| r.from_dept.as_ref() == Some(dept))
                            .map(|r| format!("ref:{}", r.from_record)),
                    )
                    .collect();
                why.sort();
                why.dedup();
                tx.execute(
                    "INSERT INTO sf_notification (change_id, dept_id, via) VALUES (?1, ?2, ?3)",
                    params![cid, dept, why.join(",")],
                )?;
            }
            made.push(cid);
        }
        tx.execute(
            "UPDATE sf_change_cursor SET last_rowid = ?1 WHERE id = 1",
            [max],
        )?;
        tx.commit()?;
        Ok(made)
    }

    /// The change log, oldest first. `dept` limits it to changes that notify
    /// that department; `open_only` to changes it has not yet closed.
    pub fn list_changes(
        &self,
        dept: Option<&str>,
        open_only: bool,
    ) -> Result<Vec<ChangeRecord>, StoreError> {
        type Head = (
            i64,
            String,
            i64,
            String,
            Option<String>,
            bool,
            String,
            String,
            String,
        );
        let heads: Vec<Head> = self
            .conn
            .prepare(
                "SELECT c.id, c.record_id, c.revision, c.kind, c.owner_dept, c.whole_record, c.changed_fields,
                        c.changed_by, c.created_at
                 FROM sf_change c
                 WHERE (?1 IS NULL OR EXISTS (SELECT 1 FROM sf_notification n
                          WHERE n.change_id = c.id AND n.dept_id = ?1 AND (?2 = 0 OR n.status = 'open')))
                   AND (?1 IS NOT NULL OR ?2 = 0 OR EXISTS (SELECT 1 FROM sf_notification n
                          WHERE n.change_id = c.id AND n.status = 'open'))
                 ORDER BY c.id",
            )?
            .query_map(params![dept, open_only], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get::<_, i64>(5)? != 0, r.get(6)?, r.get(7)?, r.get(8)?))
            })?
            .collect::<Result<_, _>>()?;
        heads
            .into_iter()
            .map(
                |(
                    id,
                    record_id,
                    revision,
                    kind,
                    owner_dept,
                    whole_record,
                    fields,
                    changed_by,
                    created_at,
                )| {
                    let changed_fields: Vec<String> = self
                        .conn
                        .prepare("SELECT value FROM json_each(?1) ORDER BY key")?
                        .query_map([&fields], |r| r.get(0))?
                        .collect::<Result<_, _>>()?;
                    let notifications = self
                        .conn
                        .prepare(
                            "SELECT id, dept_id, via, status, ack_by, ack_note FROM sf_notification
                         WHERE change_id = ?1 ORDER BY id",
                        )?
                        .query_map([id], |r| {
                            Ok(NotificationRecord {
                                id: r.get(0)?,
                                dept_id: r.get(1)?,
                                via: r.get(2)?,
                                status: r.get(3)?,
                                ack_by: r.get(4)?,
                                ack_note: r.get(5)?,
                            })
                        })?
                        .collect::<Result<_, _>>()?;
                    Ok(ChangeRecord {
                        id,
                        record_id,
                        revision,
                        kind,
                        owner_dept,
                        whole_record,
                        changed_fields,
                        changed_by,
                        created_at,
                        notifications,
                    })
                },
            )
            .collect()
    }

    /// A department closes one of its notifications. Closed once; the actor
    /// and note are kept.
    pub fn acknowledge(
        &mut self,
        notification_id: i64,
        outcome: Outcome,
        actor: &str,
        note: &str,
    ) -> Result<(), StoreError> {
        check_actor(actor)?;
        let open: Option<bool> = self
            .conn
            .query_row(
                "SELECT status = 'open' FROM sf_notification WHERE id = ?1",
                [notification_id],
                |r| r.get(0),
            )
            .optional()?;
        match open {
            None => {
                return Err(WriteError::NotFound(format!("notification {notification_id}")).into());
            }
            Some(false) => {
                return Err(WriteError::BadId(format!(
                    "notification {notification_id} is already closed"
                ))
                .into());
            }
            Some(true) => {}
        }
        self.conn.execute(
            "UPDATE sf_notification SET status = ?2, ack_by = ?3, ack_note = ?4,
                    ack_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?1",
            params![notification_id, outcome.code(), actor, note],
        )?;
        Ok(())
    }

    /// Unresolved dependencies: open notifications per department.
    pub fn coordination_summary(&self) -> Result<CoordinationSummary, StoreError> {
        let by_department: Vec<(String, i64)> = self
            .conn
            .prepare("SELECT dept_id, COUNT(*) FROM sf_notification WHERE status = 'open' GROUP BY dept_id ORDER BY dept_id")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(CoordinationSummary {
            open_total: by_department.iter().map(|d| d.1).sum(),
            by_department,
        })
    }
}
