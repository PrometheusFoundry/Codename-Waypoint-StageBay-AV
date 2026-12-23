//! Stock catalogue from the product export (migration 31). Staged exactly like equipment:
//! the batch, its rows and the per-row decisions live in `import_batches` and
//! `import_staged_rows` (kind `inventory-csv`; `type_id` holds the stock item id). Deciding and
//! discarding reuse the equipment functions; staging and applying write the stock tables.
//! The store keeps each item as JSON text and does not interpret it. Nothing is deleted.

use crate::equipment::{ApplySummary, EquipmentError, ImportBatch, StagedRow, StagedStatus};
use crate::{ProjectStore, StoreError};
use rusqlite::{OptionalExtension, TransactionBehavior, params};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StockRecord {
    pub id: String,
    pub product_id: String,
    pub name: String,
    pub revision: i64,
    pub applied_at: String,
    pub data_json: String,
}

fn current_revision(conn: &rusqlite::Connection, id: &str) -> Result<Option<i64>, rusqlite::Error> {
    conn.query_row(
        "SELECT MAX(revision) FROM stock_item_revisions WHERE item_id = ?1",
        [id],
        |r| r.get::<_, Option<i64>>(0),
    )
}

fn record_from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<StockRecord> {
    Ok(StockRecord {
        id: r.get(0)?,
        product_id: r.get(1)?,
        name: r.get(2)?,
        revision: r.get(3)?,
        applied_at: r.get(4)?,
        data_json: r.get(5)?,
    })
}

impl ProjectStore {
    /// Stage one catalogue import (`batch.kind` must be `inventory-csv`). Writes no stock item.
    pub fn stage_stock_import(
        &mut self,
        batch: &ImportBatch,
        rows: &[StagedRow],
    ) -> Result<(), EquipmentError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let exists: Option<String> = tx
            .query_row(
                "SELECT id FROM import_batches WHERE id = ?1",
                [&batch.id],
                |r| r.get(0),
            )
            .optional()?;
        if exists.is_some() {
            return Err(EquipmentError::BatchExists(batch.id.clone()));
        }
        tx.execute(
            "INSERT INTO import_batches (id, kind, source_name, source_sha256, status, created_at)
             VALUES (?1, 'inventory-csv', ?2, ?3, 'staged', ?4)",
            params![
                batch.id,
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
                ("changed", f) if f.is_none() || f != r.base_revision => {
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

    /// Write every accepted row in one transaction; refuses on an undecided row or if a stock
    /// item moved since staging. Nothing is deleted.
    pub fn apply_staged_stock_import(
        &mut self,
        batch_id: &str,
        applied_at: &str,
    ) -> Result<ApplySummary, EquipmentError> {
        let (batch, status, rows) = self.staged_equipment_import(batch_id)?;
        if status != StagedStatus::Staged || batch.kind != "inventory-csv" {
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
                        "INSERT INTO stock_items (id, product_id, name) VALUES (?1, ?2, ?3)",
                        params![r.type_id, r.fixture_type_id, r.name],
                    )?;
                    sum.added += 1;
                    1
                }
                "changed" => {
                    if found.is_none() || found != r.base_revision {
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
                "INSERT INTO stock_item_revisions
                 (item_id, revision, source_sha256, batch_id, applied_at, data_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    r.type_id,
                    revision,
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

    /// Current revision of every stock item, by name then id.
    pub fn list_stock(&self) -> Result<Vec<StockRecord>, StoreError> {
        let mut st = self.conn.prepare(
            "SELECT s.id, s.product_id, s.name, v.revision, v.applied_at, v.data_json
             FROM stock_items s JOIN stock_item_revisions v ON v.item_id = s.id
             WHERE v.revision = (SELECT MAX(revision) FROM stock_item_revisions WHERE item_id = s.id)
             ORDER BY s.name, s.id",
        )?;
        Ok(st
            .query_map([], record_from_row)?
            .collect::<Result<_, _>>()?)
    }

    /// Every revision of one stock item, oldest first.
    pub fn stock_history(&self, item_id: &str) -> Result<Vec<StockRecord>, StoreError> {
        let mut st = self.conn.prepare(
            "SELECT s.id, s.product_id, s.name, v.revision, v.applied_at, v.data_json
             FROM stock_items s JOIN stock_item_revisions v ON v.item_id = s.id
             WHERE s.id = ?1 ORDER BY v.revision",
        )?;
        Ok(st
            .query_map([item_id], record_from_row)?
            .collect::<Result<_, _>>()?)
    }
}

impl ProjectStore {
    /// The newest staged catalogue batch still waiting for a decision.
    pub fn pending_stock_batch(&self) -> Result<Option<String>, StoreError> {
        Ok(self
            .conn
            .query_row(
                "SELECT id FROM import_batches WHERE status = 'staged' AND kind = 'inventory-csv'
                 ORDER BY created_at DESC, id DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()?)
    }
}
