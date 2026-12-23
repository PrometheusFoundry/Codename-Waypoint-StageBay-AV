//! Equipment library and staged imports (migration 27, ADR-0013).
//!
//! An import is never written straight into the library. It is staged as one
//! batch with one row per fixture type (add, changed or unchanged), the user
//! accepts or skips each row, and applying is one transaction. Revisions are
//! append-only (SQL triggers refuse update and delete), and a change to an
//! existing type adds a new revision on top of the one the stage was computed
//! against; if the library moved in between, the whole apply is refused.
//! The store keeps the payload as JSON text and does not interpret it.

use crate::{ProjectStore, StoreError};
use rusqlite::{OptionalExtension, TransactionBehavior, params};

#[derive(Debug)]
pub enum EquipmentError {
    Store(StoreError),
    UnknownBatch(String),
    BatchExists(String),
    /// The batch is not in `staged` status.
    NotStaged(String),
    UnknownRow(i64),
    BadOp(String),
    /// `unchanged` rows have nothing to accept.
    NothingToAccept(i64),
    /// This many add or changed rows have no decision yet.
    Undecided(usize),
    /// An add for an id that already exists.
    AlreadyInLibrary(String),
    /// The library moved since the stage was computed (type, expected revision, found revision).
    Stale {
        type_id: String,
        expected: Option<i64>,
        found: Option<i64>,
    },
}

impl std::fmt::Display for EquipmentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Store(e) => write!(f, "{e}"),
            Self::UnknownBatch(b) => write!(f, "no import batch {b}"),
            Self::BatchExists(b) => write!(f, "import batch {b} already exists"),
            Self::NotStaged(b) => write!(f, "import batch {b} is not waiting for a decision"),
            Self::UnknownRow(p) => write!(f, "no staged row {p}"),
            Self::BadOp(o) => write!(f, "unknown staged operation '{o}'"),
            Self::NothingToAccept(p) => {
                write!(f, "staged row {p} is unchanged; there is nothing to accept")
            }
            Self::Undecided(n) => write!(f, "{n} staged row(s) still need a decision"),
            Self::AlreadyInLibrary(id) => write!(f, "{id} is already in the library"),
            Self::Stale {
                type_id,
                expected,
                found,
            } => write!(
                f,
                "{type_id} changed since this import was staged (expected revision {expected:?}, found {found:?}); stage it again"
            ),
        }
    }
}
impl std::error::Error for EquipmentError {}
impl From<rusqlite::Error> for EquipmentError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Store(StoreError::Sqlite(e))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportBatch {
    pub id: String,
    pub kind: String,
    pub source_name: String,
    pub source_sha256: String,
    pub created_at: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StagedStatus {
    Staged,
    Applied,
    Discarded,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StagedRow {
    pub position: i64,
    /// `add`, `changed` or `unchanged`.
    pub op: String,
    pub type_id: String,
    pub manufacturer: String,
    pub name: String,
    pub fixture_type_id: String,
    pub source_sha256: String,
    /// Revision the diff was computed against (`changed` only).
    pub base_revision: Option<i64>,
    pub payload_json: String,
    pub diff_json: String,
    /// `pending`, `accept` or `skip`.
    pub decision: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EquipmentRecord {
    pub id: String,
    pub manufacturer: String,
    pub name: String,
    pub fixture_type_id: String,
    pub revision: i64,
    pub source_kind: String,
    pub source_sha256: String,
    pub applied_at: String,
    pub data_json: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ApplySummary {
    pub added: usize,
    pub revised: usize,
    pub skipped: usize,
}

fn current_revision(tx: &rusqlite::Connection, id: &str) -> Result<Option<i64>, rusqlite::Error> {
    tx.query_row(
        "SELECT MAX(revision) FROM equipment_type_revisions WHERE type_id = ?1",
        [id],
        |r| r.get::<_, Option<i64>>(0),
    )
}

fn status_of(conn: &rusqlite::Connection, id: &str) -> Result<StagedStatus, EquipmentError> {
    let s: Option<String> = conn
        .query_row(
            "SELECT status FROM import_batches WHERE id = ?1",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    match s.as_deref() {
        Some("staged") => Ok(StagedStatus::Staged),
        Some("applied") => Ok(StagedStatus::Applied),
        Some("discarded") => Ok(StagedStatus::Discarded),
        _ => Err(EquipmentError::UnknownBatch(id.to_string())),
    }
}

impl ProjectStore {
    /// Stage one import. Nothing in the library changes. Rows keep their order; `unchanged`
    /// rows are recorded as skipped, the others wait for a decision.
    pub fn stage_equipment_import(
        &mut self,
        batch: &ImportBatch,
        rows: &[StagedRow],
    ) -> Result<(), EquipmentError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if status_of(&tx, &batch.id).is_ok() {
            return Err(EquipmentError::BatchExists(batch.id.clone()));
        }
        tx.execute(
            "INSERT INTO import_batches (id, kind, source_name, source_sha256, status, created_at)
             VALUES (?1, ?2, ?3, ?4, 'staged', ?5)",
            params![
                batch.id,
                batch.kind,
                batch.source_name,
                batch.source_sha256,
                batch.created_at
            ],
        )?;
        for (i, r) in rows.iter().enumerate() {
            if !matches!(r.op.as_str(), "add" | "changed" | "unchanged") {
                return Err(EquipmentError::BadOp(r.op.clone()));
            }
            let found = current_revision(&tx, &r.type_id)?;
            match (r.op.as_str(), found) {
                ("add", Some(_)) => {
                    return Err(EquipmentError::AlreadyInLibrary(r.type_id.clone()));
                }
                ("changed", f) if f != r.base_revision || f.is_none() => {
                    return Err(EquipmentError::Stale {
                        type_id: r.type_id.clone(),
                        expected: r.base_revision,
                        found: f,
                    });
                }
                _ => {}
            }
            let decision = if r.op == "unchanged" {
                "skip"
            } else {
                "pending"
            };
            tx.execute(
                "INSERT INTO import_staged_rows
                 (batch_id, position, op, type_id, manufacturer, name, fixture_type_id, source_sha256,
                  base_revision, payload_json, diff_json, decision)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    batch.id, i as i64, r.op, r.type_id, r.manufacturer, r.name, r.fixture_type_id,
                    r.source_sha256, r.base_revision, r.payload_json, r.diff_json, decision
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn staged_equipment_import(
        &self,
        batch_id: &str,
    ) -> Result<(ImportBatch, StagedStatus, Vec<StagedRow>), EquipmentError> {
        let status = status_of(&self.conn, batch_id)?;
        let batch = self.conn.query_row(
            "SELECT id, kind, source_name, source_sha256, created_at FROM import_batches WHERE id = ?1",
            [batch_id],
            |r| {
                Ok(ImportBatch {
                    id: r.get(0)?,
                    kind: r.get(1)?,
                    source_name: r.get(2)?,
                    source_sha256: r.get(3)?,
                    created_at: r.get(4)?,
                })
            },
        )?;
        let rows = self
            .conn
            .prepare(
                "SELECT position, op, type_id, manufacturer, name, fixture_type_id, source_sha256,
                        base_revision, payload_json, diff_json, decision
                 FROM import_staged_rows WHERE batch_id = ?1 ORDER BY position",
            )?
            .query_map([batch_id], |r| {
                Ok(StagedRow {
                    position: r.get(0)?,
                    op: r.get(1)?,
                    type_id: r.get(2)?,
                    manufacturer: r.get(3)?,
                    name: r.get(4)?,
                    fixture_type_id: r.get(5)?,
                    source_sha256: r.get(6)?,
                    base_revision: r.get(7)?,
                    payload_json: r.get(8)?,
                    diff_json: r.get(9)?,
                    decision: r.get(10)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok((batch, status, rows))
    }

    /// Accept or skip one staged row of a batch that is still waiting.
    pub fn decide_staged_equipment_row(
        &mut self,
        batch_id: &str,
        position: i64,
        accept: bool,
    ) -> Result<(), EquipmentError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if status_of(&tx, batch_id)? != StagedStatus::Staged {
            return Err(EquipmentError::NotStaged(batch_id.to_string()));
        }
        let op: Option<String> = tx
            .query_row(
                "SELECT op FROM import_staged_rows WHERE batch_id = ?1 AND position = ?2",
                params![batch_id, position],
                |r| r.get(0),
            )
            .optional()?;
        let op = op.ok_or(EquipmentError::UnknownRow(position))?;
        if accept && op == "unchanged" {
            return Err(EquipmentError::NothingToAccept(position));
        }
        tx.execute(
            "UPDATE import_staged_rows SET decision = ?3 WHERE batch_id = ?1 AND position = ?2",
            params![batch_id, position, if accept { "accept" } else { "skip" }],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Write every accepted row in one transaction. Refuses (writing nothing) if a row is
    /// undecided or the library moved since staging. Nothing is ever deleted.
    pub fn apply_staged_equipment_import(
        &mut self,
        batch_id: &str,
        applied_at: &str,
    ) -> Result<ApplySummary, EquipmentError> {
        let (batch, status, rows) = self.staged_equipment_import(batch_id)?;
        if status != StagedStatus::Staged {
            return Err(EquipmentError::NotStaged(batch_id.to_string()));
        }
        let undecided = rows.iter().filter(|r| r.decision == "pending").count();
        if undecided > 0 {
            return Err(EquipmentError::Undecided(undecided));
        }
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut sum = ApplySummary::default();
        for r in &rows {
            if r.decision != "accept" {
                sum.skipped += 1;
                continue;
            }
            let found = current_revision(&tx, &r.type_id)?;
            let revision = match r.op.as_str() {
                "add" => {
                    if found.is_some() {
                        return Err(EquipmentError::AlreadyInLibrary(r.type_id.clone()));
                    }
                    tx.execute(
                        "INSERT INTO equipment_types (id, manufacturer, name, fixture_type_id)
                         VALUES (?1, ?2, ?3, ?4)",
                        params![r.type_id, r.manufacturer, r.name, r.fixture_type_id],
                    )?;
                    sum.added += 1;
                    1
                }
                "changed" => {
                    if found != r.base_revision || found.is_none() {
                        return Err(EquipmentError::Stale {
                            type_id: r.type_id.clone(),
                            expected: r.base_revision,
                            found,
                        });
                    }
                    sum.revised += 1;
                    found.unwrap_or(0) + 1
                }
                other => return Err(EquipmentError::BadOp(other.to_string())),
            };
            tx.execute(
                "INSERT INTO equipment_type_revisions
                 (type_id, revision, source_kind, source_sha256, batch_id, applied_at, data_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    r.type_id,
                    revision,
                    batch.kind,
                    r.source_sha256,
                    batch.id,
                    applied_at,
                    r.payload_json
                ],
            )?;
        }
        tx.execute(
            "UPDATE import_batches SET status = 'applied', closed_at = ?2 WHERE id = ?1",
            params![batch_id, applied_at],
        )?;
        tx.commit()?;
        Ok(sum)
    }

    /// Close a batch without writing anything to the library.
    pub fn discard_staged_equipment_import(
        &mut self,
        batch_id: &str,
        closed_at: &str,
    ) -> Result<(), EquipmentError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if status_of(&tx, batch_id)? != StagedStatus::Staged {
            return Err(EquipmentError::NotStaged(batch_id.to_string()));
        }
        tx.execute(
            "UPDATE import_batches SET status = 'discarded', closed_at = ?2 WHERE id = ?1",
            params![batch_id, closed_at],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// The newest staged batch still waiting for a decision (so a review can resume).
    pub fn pending_equipment_batch(&self) -> Result<Option<String>, StoreError> {
        Ok(self
            .conn
            .query_row(
                "SELECT id FROM import_batches WHERE status = 'staged' AND kind = 'gdtf' ORDER BY created_at DESC, id DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Current revision of every equipment type, by manufacturer then name.
    pub fn list_equipment(&self) -> Result<Vec<EquipmentRecord>, StoreError> {
        let mut st = self.conn.prepare(
            "SELECT t.id, t.manufacturer, t.name, t.fixture_type_id, v.revision, v.source_kind,
                    v.source_sha256, v.applied_at, v.data_json
             FROM equipment_types t
             JOIN equipment_type_revisions v ON v.type_id = t.id
             WHERE v.revision = (SELECT MAX(revision) FROM equipment_type_revisions WHERE type_id = t.id)
             ORDER BY t.manufacturer, t.name, t.id",
        )?;
        Ok(st
            .query_map([], record_from_row)?
            .collect::<Result<_, _>>()?)
    }

    /// Every revision of one type, oldest first.
    pub fn equipment_history(&self, type_id: &str) -> Result<Vec<EquipmentRecord>, StoreError> {
        let mut st = self.conn.prepare(
            "SELECT t.id, t.manufacturer, t.name, t.fixture_type_id, v.revision, v.source_kind,
                    v.source_sha256, v.applied_at, v.data_json
             FROM equipment_types t
             JOIN equipment_type_revisions v ON v.type_id = t.id
             WHERE t.id = ?1 ORDER BY v.revision",
        )?;
        Ok(st
            .query_map([type_id], record_from_row)?
            .collect::<Result<_, _>>()?)
    }
}

fn record_from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<EquipmentRecord> {
    Ok(EquipmentRecord {
        id: r.get(0)?,
        manufacturer: r.get(1)?,
        name: r.get(2)?,
        fixture_type_id: r.get(3)?,
        revision: r.get(4)?,
        source_kind: r.get(5)?,
        source_sha256: r.get(6)?,
        applied_at: r.get(7)?,
        data_json: r.get(8)?,
    })
}
