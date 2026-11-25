//! The drawing workspace of a project (migration 5): which registered
//! drawing and inventory it uses, the traced routes as the operator's picks,
//! each route's cable type and notes, and the slack policies. Saved whole in
//! one transaction; slack policy revisions are also appended to an
//! append-only history.

use crate::{ProjectStore, StoreError};
use cablepath_domain::{Approval, Length, SlackPolicy};
use rusqlite::{Transaction, params};

/// One traced route: the snap ids picked, in order. Geometry and lengths
/// are never stored; they are re-derived from the drawing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TracedRecord {
    pub route_id: String,
    pub picks: Vec<String>,
    pub cable_type: Option<String>,
    pub notes: String,
}

/// A shared run (migration 7): a stretch of route saved once, used by
/// cables through a `s:<run_id>` pick. Picks only, never geometry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SharedRunRecord {
    pub run_id: String,
    pub name: String,
    pub picks: Vec<String>,
}

/// A slack policy and the family it is for (`None` = default).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlackRecord {
    pub family: Option<String>,
    pub policy: SlackPolicy,
}

/// A cable line from the imported pull sheet (text as on the sheet; the
/// length cell is evidence only).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlannedRecord {
    pub cable_id: String,
    pub from: String,
    pub to: String,
    pub cable_type: String,
    pub length_raw: String,
    pub notes: String,
    pub sheet_row: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceRecord {
    pub drawing_source_id: Option<String>,
    pub inventory_source_id: Option<String>,
    pub pullsheet_source_id: Option<String>,
    /// Next `C-nnn` number; never goes down.
    pub next_route_number: u32,
    pub routes: Vec<TracedRecord>,
    pub planned: Vec<PlannedRecord>,
    pub slack: Vec<SlackRecord>,
    pub runs: Vec<SharedRunRecord>,
    /// Next `PC-nn` number; never goes down.
    pub next_run_number: u32,
}

impl Default for WorkspaceRecord {
    fn default() -> Self {
        WorkspaceRecord {
            drawing_source_id: None,
            inventory_source_id: None,
            pullsheet_source_id: None,
            next_route_number: 1,
            routes: Vec::new(),
            planned: Vec::new(),
            slack: Vec::new(),
            runs: Vec::new(),
            next_run_number: 1,
        }
    }
}

/// Family key in the table: the default policy is stored as "".
fn family_key(f: &Option<String>) -> &str {
    f.as_deref().unwrap_or("")
}

fn approval_parts(a: &Approval) -> (Option<&str>, Option<&str>) {
    match a {
        Approval::Approved { by, date } => (Some(by), Some(date)),
        Approval::Pending => (None, None),
    }
}

fn record_history(tx: &Transaction<'_>, r: &SlackRecord, removed: bool) -> Result<(), StoreError> {
    let p = &r.policy;
    let (by, date) = approval_parts(&p.approval);
    tx.execute(
        "INSERT OR IGNORE INTO slack_policy_history
            (family, id, name, percent_bp, min_um, max_um, approved_by, approved_date, revision, removed)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            family_key(&r.family),
            p.id,
            p.name,
            p.percent_bp,
            p.min.um(),
            p.max.um(),
            by,
            date,
            p.revision,
            removed
        ],
    )?;
    Ok(())
}

impl ProjectStore {
    /// Replace the whole workspace in one transaction (all or nothing).
    pub fn save_workspace(&mut self, w: &WorkspaceRecord) -> Result<(), StoreError> {
        let before = self.load_slack()?;
        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE workspace SET drawing_source_id = ?1, inventory_source_id = ?2,
                 pullsheet_source_id = ?3, next_route_number = ?4, next_run_number = ?5
             WHERE id = 1",
            params![
                w.drawing_source_id,
                w.inventory_source_id,
                w.pullsheet_source_id,
                w.next_route_number.max(1),
                w.next_run_number.max(1)
            ],
        )?;
        tx.execute("DELETE FROM shared_runs", [])?;
        for (pos, r) in w.runs.iter().enumerate() {
            tx.execute(
                "INSERT INTO shared_runs (position, run_id, name) VALUES (?1, ?2, ?3)",
                params![pos as i64, r.run_id, r.name],
            )?;
            for (i, pick) in r.picks.iter().enumerate() {
                tx.execute(
                    "INSERT INTO shared_run_picks (run_position, position, snap_id)
                     VALUES (?1, ?2, ?3)",
                    params![pos as i64, i as i64, pick],
                )?;
            }
        }
        tx.execute("DELETE FROM planned_cables", [])?;
        for (pos, p) in w.planned.iter().enumerate() {
            tx.execute(
                "INSERT INTO planned_cables
                    (position, cable_id, from_tag, to_tag, cable_type, length_raw, notes, sheet_row)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    pos as i64,
                    p.cable_id,
                    p.from,
                    p.to,
                    p.cable_type,
                    p.length_raw,
                    p.notes,
                    p.sheet_row
                ],
            )?;
        }
        tx.execute("DELETE FROM traced_routes", [])?;
        for (pos, r) in w.routes.iter().enumerate() {
            tx.execute(
                "INSERT INTO traced_routes (position, route_id, cable_type, notes)
                 VALUES (?1, ?2, ?3, ?4)",
                params![pos as i64, r.route_id, r.cable_type, r.notes],
            )?;
            for (i, pick) in r.picks.iter().enumerate() {
                tx.execute(
                    "INSERT INTO traced_picks (route_position, position, snap_id)
                     VALUES (?1, ?2, ?3)",
                    params![pos as i64, i as i64, pick],
                )?;
            }
        }
        tx.execute("DELETE FROM slack_policies", [])?;
        for r in &w.slack {
            let p = &r.policy;
            let (by, date) = approval_parts(&p.approval);
            tx.execute(
                "INSERT INTO slack_policies
                    (family, id, name, percent_bp, min_um, max_um, approved_by, approved_date, revision)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    family_key(&r.family),
                    p.id,
                    p.name,
                    p.percent_bp,
                    p.min.um(),
                    p.max.um(),
                    by,
                    date,
                    p.revision
                ],
            )?;
            record_history(&tx, r, false)?;
        }
        for old in before
            .iter()
            .filter(|o| !w.slack.iter().any(|n| n.family == o.family))
        {
            record_history(&tx, old, true)?;
        }
        tx.commit()?;
        Ok(())
    }

    fn load_slack(&self) -> Result<Vec<SlackRecord>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT family, id, name, percent_bp, min_um, max_um, approved_by, approved_date, revision
             FROM slack_policies ORDER BY family",
        )?;
        let rows = stmt.query_map([], |row| {
            let family: String = row.get(0)?;
            let by: Option<String> = row.get(6)?;
            let date: Option<String> = row.get(7)?;
            Ok(SlackRecord {
                family: (!family.is_empty()).then_some(family),
                policy: SlackPolicy {
                    id: row.get(1)?,
                    name: row.get(2)?,
                    percent_bp: row.get(3)?,
                    min: Length::from_um(row.get(4)?),
                    max: Length::from_um(row.get(5)?),
                    approval: match (by, date) {
                        (Some(by), Some(date)) => Approval::Approved { by, date },
                        _ => Approval::Pending,
                    },
                    revision: row.get(8)?,
                },
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The saved workspace (empty for a new project).
    pub fn load_workspace(&self) -> Result<WorkspaceRecord, StoreError> {
        let (
            drawing_source_id,
            inventory_source_id,
            pullsheet_source_id,
            next_route_number,
            next_run_number,
        ) = self.conn.query_row(
            "SELECT drawing_source_id, inventory_source_id, pullsheet_source_id,
                    next_route_number, next_run_number FROM workspace WHERE id = 1",
            [],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            },
        )?;
        let mut runs = {
            let mut stmt = self
                .conn
                .prepare("SELECT position, run_id, name FROM shared_runs ORDER BY position")?;
            let rows = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    SharedRunRecord {
                        run_id: row.get(1)?,
                        name: row.get(2)?,
                        picks: Vec::new(),
                    },
                ))
            })?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        {
            let mut stmt = self.conn.prepare(
                "SELECT snap_id FROM shared_run_picks WHERE run_position = ?1 ORDER BY position",
            )?;
            for (pos, r) in &mut runs {
                r.picks = stmt
                    .query_map([*pos], |row| row.get(0))?
                    .collect::<Result<_, _>>()?;
            }
        }
        let planned = {
            let mut stmt = self.conn.prepare(
                "SELECT cable_id, from_tag, to_tag, cable_type, length_raw, notes, sheet_row
                 FROM planned_cables ORDER BY position",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(PlannedRecord {
                    cable_id: row.get(0)?,
                    from: row.get(1)?,
                    to: row.get(2)?,
                    cable_type: row.get(3)?,
                    length_raw: row.get(4)?,
                    notes: row.get(5)?,
                    sheet_row: row.get(6)?,
                })
            })?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        let mut routes = {
            let mut stmt = self.conn.prepare(
                "SELECT position, route_id, cable_type, notes FROM traced_routes ORDER BY position",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    TracedRecord {
                        route_id: row.get(1)?,
                        picks: Vec::new(),
                        cable_type: row.get(2)?,
                        notes: row.get(3)?,
                    },
                ))
            })?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        let mut picks = self.conn.prepare(
            "SELECT snap_id FROM traced_picks WHERE route_position = ?1 ORDER BY position",
        )?;
        for (pos, r) in &mut routes {
            r.picks = picks
                .query_map([*pos], |row| row.get(0))?
                .collect::<Result<_, _>>()?;
        }
        Ok(WorkspaceRecord {
            drawing_source_id,
            inventory_source_id,
            pullsheet_source_id,
            next_route_number,
            routes: routes.into_iter().map(|(_, r)| r).collect(),
            planned,
            slack: self.load_slack()?,
            runs: runs.into_iter().map(|(_, r)| r).collect(),
            next_run_number,
        })
    }

    /// Highest slack revision ever recorded per family (removed ones too),
    /// so a re-added policy never reuses a revision number.
    pub fn slack_revision_marks(&self) -> Result<Vec<(Option<String>, u32)>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT family, MAX(revision) FROM slack_policy_history GROUP BY family ORDER BY family",
        )?;
        let rows = stmt.query_map([], |row| {
            let family: String = row.get(0)?;
            Ok(((!family.is_empty()).then_some(family), row.get(1)?))
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Number of slack policy history rows (audit; for tests and display).
    pub fn slack_history_len(&self) -> Result<i64, StoreError> {
        Ok(self
            .conn
            .query_row("SELECT COUNT(*) FROM slack_policy_history", [], |r| {
                r.get(0)
            })?)
    }
}
