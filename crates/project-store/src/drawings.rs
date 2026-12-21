//! Shared drawings (migration 22, ADR-0010 phase 5).
//!
//! A **master plan** is a record of kind `drawing_plan` that points at one
//! registered original (`source_files`). Each department adds its own
//! **layers** (kind `layer`, owned by the department) and **items** on them
//! (kind `layer_item`, owned by the layer's department, positions in integer
//! micrometres of the drawing's space). Everything is an ordinary record, so
//! ownership, revisions, history, packages and conflicts already apply.
//!
//! When the plan is pointed at a new original, no layer is touched: each
//! layer is only reported as needing a recheck until its owner confirms it.

use crate::showfile::{SfWrite, json_esc, put};
use crate::{ProjectStore, StoreError};
use cablepath_showfile::drawing::{Pt, distance_um, is_clash};
use cablepath_showfile::{WriteError, check_actor, check_id};
use rusqlite::{OptionalExtension, Transaction, params};

pub const KIND_PLAN: &str = "drawing_plan";
pub const KIND_LAYER: &str = "layer";
pub const KIND_ITEM: &str = "layer_item";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverlayItem {
    pub item_id: String,
    pub layer_id: String,
    pub dept: Option<String>,
    pub x_um: i64,
    pub y_um: i64,
    pub label: String,
    /// A shared annotation: meant to be read by every department.
    pub shared: bool,
    /// The item's layer was last checked against an older original.
    pub layer_needs_recheck: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clash {
    pub a: String,
    pub b: String,
    pub distance_um: i64,
}

fn plan_source(tx: &rusqlite::Connection, plan_id: &str) -> Result<String, StoreError> {
    let row: Option<(Option<String>, bool, String)> = tx
        .query_row(
            "SELECT json_extract(payload, '$.source_id'), deleted, kind FROM sf_record WHERE id = ?1",
            [plan_id],
            |r| Ok((r.get(0)?, r.get::<_, i64>(1)? != 0, r.get(2)?)),
        )
        .optional()?;
    match row {
        Some((Some(s), false, k)) if k == KIND_PLAN => Ok(s),
        Some((_, true, _)) => Err(WriteError::AlreadyDeleted(plan_id.to_string()).into()),
        _ => Err(WriteError::NotFound(format!("master plan {plan_id}")).into()),
    }
}

fn source_exists(tx: &Transaction, source_id: &str) -> Result<(), StoreError> {
    let ok: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM source_files WHERE id = ?1)",
        [source_id],
        |r| r.get(0),
    )?;
    if ok {
        Ok(())
    } else {
        Err(StoreError::UnknownSource(source_id.to_string()))
    }
}

fn log_check(
    tx: &Transaction,
    layer_id: &str,
    source_id: &str,
    actor: &str,
) -> Result<(), StoreError> {
    tx.execute(
        "INSERT INTO sf_layer_check (layer_id, source_id, actor) VALUES (?1, ?2, ?3)",
        params![layer_id, source_id, actor],
    )?;
    Ok(())
}

fn plan_payload(name: &str, source_id: &str) -> String {
    format!(
        "{{\"name\":\"{}\",\"source_id\":\"{}\"}}",
        json_esc(name),
        json_esc(source_id)
    )
}

impl ProjectStore {
    /// Register the master floor plan: a Master-owned record that names one
    /// registered original. Returns its revision (1).
    pub fn register_master_plan(
        &mut self,
        plan_id: &str,
        name: &str,
        source_id: &str,
        actor: &str,
    ) -> Result<i64, StoreError> {
        if name.trim().is_empty() {
            return Err(WriteError::BlankName.into());
        }
        let tx = self.conn.transaction()?;
        source_exists(&tx, source_id)?;
        let payload = plan_payload(name, source_id);
        let rev = put(
            &tx,
            &SfWrite {
                id: plan_id,
                kind: KIND_PLAN,
                owner_dept: None,
                source_ref: Some(&format!("source:{source_id}")),
                payload: &payload,
                base_revision: None,
                actor,
                note: "master plan registered",
            },
            false,
        )?;
        tx.commit()?;
        Ok(rev)
    }

    /// Point the master plan at a newer original. Layers stay exactly as they
    /// are; each is reported by `layers_needing_recheck` until confirmed.
    pub fn set_plan_source(
        &mut self,
        plan_id: &str,
        source_id: &str,
        base_revision: i64,
        actor: &str,
        note: &str,
    ) -> Result<i64, StoreError> {
        let tx = self.conn.transaction()?;
        plan_source(&tx, plan_id)?;
        source_exists(&tx, source_id)?;
        let name: String = tx.query_row(
            "SELECT json_extract(payload, '$.name') FROM sf_record WHERE id = ?1",
            [plan_id],
            |r| r.get(0),
        )?;
        let payload = plan_payload(&name, source_id);
        let rev = put(
            &tx,
            &SfWrite {
                id: plan_id,
                kind: KIND_PLAN,
                owner_dept: None,
                source_ref: Some(&format!("source:{source_id}")),
                payload: &payload,
                base_revision: Some(base_revision),
                actor,
                note,
            },
            false,
        )?;
        tx.commit()?;
        Ok(rev)
    }

    /// Create a department's layer on the plan. It starts as checked against
    /// the plan's current original.
    pub fn add_layer(
        &mut self,
        layer_id: &str,
        plan_id: &str,
        dept_id: &str,
        name: &str,
        actor: &str,
    ) -> Result<i64, StoreError> {
        if name.trim().is_empty() {
            return Err(WriteError::BlankName.into());
        }
        let tx = self.conn.transaction()?;
        let source = plan_source(&tx, plan_id)?;
        let payload = format!(
            "{{\"plan\":\"{}\",\"name\":\"{}\"}}",
            json_esc(plan_id),
            json_esc(name)
        );
        let rev = put(
            &tx,
            &SfWrite {
                id: layer_id,
                kind: KIND_LAYER,
                owner_dept: Some(dept_id),
                source_ref: None,
                payload: &payload,
                base_revision: None,
                actor,
                note: "",
            },
            false,
        )?;
        log_check(&tx, layer_id, &source, actor)?;
        tx.commit()?;
        Ok(rev)
    }

    /// The layer's owner confirms it against the plan's current original.
    pub fn check_layer(&mut self, layer_id: &str, actor: &str) -> Result<(), StoreError> {
        check_actor(actor)?;
        let tx = self.conn.transaction()?;
        let plan: Option<String> = tx
            .query_row(
                "SELECT json_extract(payload, '$.plan') FROM sf_record
                 WHERE id = ?1 AND kind = 'layer' AND deleted = 0",
                [layer_id],
                |r| r.get(0),
            )
            .optional()?;
        let plan = plan.ok_or_else(|| WriteError::NotFound(format!("layer {layer_id}")))?;
        let source = plan_source(&tx, &plan)?;
        log_check(&tx, layer_id, &source, actor)?;
        tx.commit()?;
        Ok(())
    }

    /// Live layers of the plan whose last check was against another original.
    pub fn layers_needing_recheck(&self, plan_id: &str) -> Result<Vec<String>, StoreError> {
        let source = plan_source(&self.conn, plan_id)?;
        Ok(self
            .conn
            .prepare(
                "SELECT l.id FROM sf_record l
                 WHERE l.kind = 'layer' AND l.deleted = 0 AND json_extract(l.payload, '$.plan') = ?1
                   AND IFNULL((SELECT c.source_id FROM sf_layer_check c WHERE c.layer_id = l.id
                               ORDER BY c.id DESC LIMIT 1), '') <> ?2
                 ORDER BY l.rowid",
            )?
            .query_map(params![plan_id, source], |r| r.get(0))?
            .collect::<Result<_, _>>()?)
    }

    /// Put an item on a layer. The item belongs to the layer's department, so
    /// one department cannot write into another's layer through this call.
    #[allow(clippy::too_many_arguments)]
    pub fn add_layer_item(
        &mut self,
        item_id: &str,
        layer_id: &str,
        x_um: i64,
        y_um: i64,
        label: &str,
        shared: bool,
        actor: &str,
    ) -> Result<i64, StoreError> {
        let tx = self.conn.transaction()?;
        let owner: Option<Option<String>> = tx
            .query_row(
                "SELECT owner_dept FROM sf_record WHERE id = ?1 AND kind = 'layer' AND deleted = 0",
                [layer_id],
                |r| r.get(0),
            )
            .optional()?;
        let owner = owner.ok_or_else(|| WriteError::NotFound(format!("layer {layer_id}")))?;
        check_id(layer_id)?;
        let payload = format!(
            "{{\"layer\":\"{}\",\"x_um\":{x_um},\"y_um\":{y_um},\"label\":\"{}\",\"shared\":{shared}}}",
            json_esc(layer_id),
            json_esc(label)
        );
        let rev = put(
            &tx,
            &SfWrite {
                id: item_id,
                kind: KIND_ITEM,
                owner_dept: owner.as_deref(),
                source_ref: None,
                payload: &payload,
                base_revision: None,
                actor,
                note: "",
            },
            false,
        )?;
        tx.commit()?;
        Ok(rev)
    }

    /// Every live item of the plan's live layers, optionally limited to some
    /// layers (department-specific visibility). The Master passes `None` and
    /// sees all departments at once.
    pub fn overlay(
        &self,
        plan_id: &str,
        only_layers: Option<&[&str]>,
    ) -> Result<Vec<OverlayItem>, StoreError> {
        let source = plan_source(&self.conn, plan_id)?;
        let rows: Vec<OverlayItem> = self
            .conn
            .prepare(
                "SELECT i.id, l.id, i.owner_dept,
                        json_extract(i.payload, '$.x_um'), json_extract(i.payload, '$.y_um'),
                        IFNULL(json_extract(i.payload, '$.label'), ''),
                        IFNULL(json_extract(i.payload, '$.shared'), 0),
                        IFNULL((SELECT c.source_id FROM sf_layer_check c WHERE c.layer_id = l.id
                                ORDER BY c.id DESC LIMIT 1), '') <> ?2
                 FROM sf_record i
                 JOIN sf_record l ON l.id = json_extract(i.payload, '$.layer')
                 WHERE i.kind = 'layer_item' AND i.deleted = 0
                   AND l.kind = 'layer' AND l.deleted = 0
                   AND json_extract(l.payload, '$.plan') = ?1
                 ORDER BY i.rowid",
            )?
            .query_map(params![plan_id, source], |r| {
                Ok(OverlayItem {
                    item_id: r.get(0)?,
                    layer_id: r.get(1)?,
                    dept: r.get(2)?,
                    x_um: r.get(3)?,
                    y_um: r.get(4)?,
                    label: r.get(5)?,
                    shared: r.get::<_, i64>(6)? != 0,
                    layer_needs_recheck: r.get(7)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(match only_layers {
            None => rows,
            Some(keep) => rows
                .into_iter()
                .filter(|i| keep.contains(&i.layer_id.as_str()))
                .collect(),
        })
    }

    /// Pairs of items of *different* departments within `tol_um` of each
    /// other (inclusive). A flag for a person, never an automatic fix.
    pub fn layer_clashes(&self, plan_id: &str, tol_um: i64) -> Result<Vec<Clash>, StoreError> {
        let items = self.overlay(plan_id, None)?;
        let mut out = Vec::new();
        for (i, a) in items.iter().enumerate() {
            for b in &items[i + 1..] {
                if a.dept == b.dept {
                    continue;
                }
                let (pa, pb) = (
                    Pt {
                        x_um: a.x_um,
                        y_um: a.y_um,
                    },
                    Pt {
                        x_um: b.x_um,
                        y_um: b.y_um,
                    },
                );
                if is_clash(pa, pb, tol_um) {
                    out.push(Clash {
                        a: a.item_id.clone(),
                        b: b.item_id.clone(),
                        distance_um: distance_um(pa, pb),
                    });
                }
            }
        }
        Ok(out)
    }
}
