//! Department packages in the store (migration 20, ADR-0010 phase 3):
//! export, preview, apply, conflicts and the import log.
//!
//! Import is one transaction. Items that line up are applied (revision
//! numbers preserved); items that do not are stored as open conflicts with
//! both versions and nothing is overwritten. A package that breaks ownership
//! is refused whole. Importing the same package twice changes nothing.

use crate::showfile::{
    SfDepartment, SfWrite, current, dept_archived, insert_department, put, tombstone,
};
use crate::{ProjectStore, StoreError};
use cablepath_showfile::WriteError;
use cablepath_showfile::package::{
    Action, Local, Package, PackageKind, PkgDept, PkgItem, PkgRev, classify, item_from_json,
    item_to_json,
};
use rusqlite::{OptionalExtension, Transaction, params};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewItem {
    pub id: String,
    pub action: Action,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SyncReport {
    pub created: Vec<String>,
    pub fast_forwarded: Vec<String>,
    pub noop: usize,
    /// Ids of the conflicts stored by this import (new ones only).
    pub conflicts: Vec<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resolution {
    /// Keep this side's version; the other side's stays in the conflict.
    KeepLocal,
    /// Write the other side's last version as a new revision here.
    TakeTheirs,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConflictRecord {
    pub id: i64,
    pub record_id: String,
    pub dept_id: String,
    pub reason: String,
    pub local_revision: Option<i64>,
    pub theirs: PkgItem,
    pub package_sha: String,
    /// `open`, `kept_local` or `took_theirs`.
    pub status: String,
    pub resolved_by: Option<String>,
    pub created_at: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncLogRecord {
    pub kind: String,
    pub dept_id: String,
    pub package_sha: String,
    pub created: i64,
    pub fast_forwarded: i64,
    pub noop: i64,
    pub conflicts: i64,
    pub actor: String,
    pub at: String,
}

fn local_state(tx: &Transaction, item: &PkgItem) -> Result<Option<Local>, StoreError> {
    let Some(revision) = tx
        .query_row(
            "SELECT revision FROM sf_record WHERE id = ?1",
            [&item.id],
            |r| r.get::<_, i64>(0),
        )
        .optional()?
    else {
        return Ok(None);
    };
    let baseline = tx
        .query_row(
            "SELECT revision FROM sf_package_base WHERE record_id = ?1",
            [&item.id],
            |r| r.get(0),
        )
        .optional()?;
    let last = item.revs.last().expect("validated: not empty");
    let last_matches: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM sf_record_revision
           WHERE record_id = ?1 AND revision = ?2 AND kind = ?3 AND payload = ?4 AND deleted = ?5
             AND IFNULL(owner_dept, '') = IFNULL(?6, '') AND IFNULL(source_ref, '') = IFNULL(?7, ''))",
        params![item.id, last.revision, last.kind, last.payload, last.deleted, last.owner_dept, last.source_ref],
        |r| r.get(0),
    )?;
    Ok(Some(Local {
        revision,
        baseline,
        last_matches,
    }))
}

/// Drop the leading revisions the receiver already holds with identical
/// content, so a department that re-exports after more edits does not look
/// like it diverged from itself. Returns the item to act on, or `None` when
/// everything in it is already applied.
fn effective(tx: &Transaction, item: &PkgItem) -> Result<Option<PkgItem>, StoreError> {
    let Some(local) = tx
        .query_row(
            "SELECT revision FROM sf_record WHERE id = ?1",
            [&item.id],
            |r| r.get::<_, i64>(0),
        )
        .optional()?
    else {
        return Ok(Some(item.clone()));
    };
    let mut k = 0;
    for r in &item.revs {
        if r.revision > local {
            break;
        }
        let same: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM sf_record_revision
               WHERE record_id = ?1 AND revision = ?2 AND kind = ?3 AND payload = ?4 AND deleted = ?5
                 AND IFNULL(owner_dept, '') = IFNULL(?6, '') AND IFNULL(source_ref, '') = IFNULL(?7, ''))",
            params![item.id, r.revision, r.kind, r.payload, r.deleted, r.owner_dept, r.source_ref],
            |row| row.get(0),
        )?;
        if !same {
            break;
        }
        k += 1;
    }
    // Only a prefix that ends exactly at the receiver's current revision
    // proves the receiver is where the sender passed through.
    if k == 0 || item.revs[k - 1].revision != local {
        return Ok(Some(item.clone()));
    }
    if k == item.revs.len() {
        return Ok(None);
    }
    Ok(Some(PkgItem {
        id: item.id.clone(),
        base: Some(local),
        revs: item.revs[k..].to_vec(),
    }))
}

/// One planned step: the item to act on (trimmed) and what to do with it.
struct Step {
    item: PkgItem,
    action: Action,
}

fn plan(tx: &Transaction, pkg: &Package) -> Result<Vec<(String, Option<Step>)>, StoreError> {
    pkg.items
        .iter()
        .map(|it| {
            let step = match effective(tx, it)? {
                None => None,
                Some(eff) => {
                    let action = classify(&eff, local_state(tx, &eff)?.as_ref());
                    Some(Step { item: eff, action })
                }
            };
            Ok((it.id.clone(), step))
        })
        .collect()
}

fn rule(e: impl Into<cablepath_showfile::package::PackageError>) -> StoreError {
    use cablepath_showfile::package::PackageError;
    match e.into() {
        PackageError::Rule(w) => StoreError::ShowFile(w),
        other => StoreError::Corrupt(format!("paquet refusé : {other}")),
    }
}

fn set_base(tx: &Transaction, id: &str, rev: i64) -> Result<(), StoreError> {
    tx.execute(
        "INSERT INTO sf_package_base (record_id, revision) VALUES (?1, ?2)
         ON CONFLICT(record_id) DO UPDATE SET revision = excluded.revision",
        params![id, rev],
    )?;
    Ok(())
}

/// Insert the sender's revisions after `after` (all of them when creating)
/// keeping their numbers, then bring the record row to the last one.
fn replay(
    tx: &Transaction,
    item: &PkgItem,
    creating: bool,
    after: i64,
    sha: &str,
) -> Result<(), StoreError> {
    let l = item.revs.last().expect("validated: not empty");
    if creating {
        tx.execute(
            "INSERT INTO sf_record (id, kind, owner_dept, source_ref, revision, payload, deleted)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                item.id,
                l.kind,
                l.owner_dept,
                l.source_ref,
                l.revision,
                l.payload,
                l.deleted
            ],
        )?;
    }
    let tag = &sha[..sha.len().min(8)];
    let mut prev = item.base;
    for r in item.revs.iter().filter(|r| creating || r.revision > after) {
        tx.execute(
            "INSERT INTO sf_record_revision
               (record_id, revision, kind, owner_dept, source_ref, payload, deleted, actor, note, base_revision)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                item.id, r.revision, r.kind, r.owner_dept, r.source_ref, r.payload, r.deleted, r.actor,
                format!("[paquet {tag}] {}", r.note), prev
            ],
        )?;
        prev = Some(r.revision);
    }
    if !creating {
        tx.execute(
            "UPDATE sf_record SET kind = ?2, owner_dept = ?3, source_ref = ?4, revision = ?5,
                    payload = ?6, deleted = ?7,
                    updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             WHERE id = ?1",
            params![
                item.id,
                l.kind,
                l.owner_dept,
                l.source_ref,
                l.revision,
                l.payload,
                l.deleted
            ],
        )?;
    }
    set_base(tx, &item.id, l.revision)
}

fn rev_from(r: crate::showfile::SfRevision) -> PkgRev {
    PkgRev {
        revision: r.revision,
        kind: r.kind,
        owner_dept: r.owner_dept,
        source_ref: r.source_ref,
        payload: r.payload,
        deleted: r.deleted,
        actor: r.actor,
        note: r.note,
    }
}

impl ProjectStore {
    /// Build a package for one department. `Snapshot` carries each owned
    /// record's latest revision (Master to department). `Changes` carries the
    /// revisions made since the last synchronisation (department to Master).
    pub fn export_package(
        &self,
        dept_id: &str,
        kind: PackageKind,
        created_by: &str,
    ) -> Result<Package, StoreError> {
        let d = self
            .get_department(dept_id)?
            .ok_or_else(|| WriteError::UnknownDepartment(dept_id.to_string()))?;
        let ids: Vec<(String, i64)> = self
            .conn
            .prepare("SELECT id, revision FROM sf_record WHERE owner_dept = ?1 ORDER BY rowid")?
            .query_map([dept_id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        let mut items = Vec::new();
        for (id, cur) in ids {
            let hist = self.record_history(&id)?;
            let base: Option<i64> = self
                .conn
                .query_row(
                    "SELECT revision FROM sf_package_base WHERE record_id = ?1",
                    [&id],
                    |r| r.get(0),
                )
                .optional()?;
            let (base, revs): (Option<i64>, Vec<PkgRev>) = match kind {
                PackageKind::Snapshot => {
                    let last = hist
                        .into_iter()
                        .find(|r| r.revision == cur)
                        .ok_or_else(|| {
                            StoreError::Corrupt(format!("history of {id} lacks revision {cur}"))
                        })?;
                    (None, vec![rev_from(last)])
                }
                PackageKind::Changes => {
                    let from = base.unwrap_or(0);
                    if from >= cur {
                        continue;
                    }
                    let revs: Vec<PkgRev> = hist
                        .into_iter()
                        .filter(|r| r.revision > from)
                        .map(rev_from)
                        .collect();
                    (base, revs)
                }
            };
            if revs
                .iter()
                .any(|r| r.owner_dept.as_deref() != Some(dept_id))
            {
                return Err(StoreError::Corrupt(format!(
                    "record {id} changed owner since the last synchronisation; export it from the Master"
                )));
            }
            items.push(PkgItem { id, base, revs });
        }
        Ok(Package {
            format: cablepath_showfile::package::FORMAT,
            kind,
            dept: PkgDept {
                id: d.id,
                key: d.key,
                name_fr: d.name_fr,
                name_en: d.name_en,
                lead: d.lead,
                modules: d.modules,
            },
            created_by: created_by.to_string(),
            items,
        })
    }

    /// What importing would do, item by item. Writes nothing.
    pub fn preview_package(&mut self, pkg: &Package) -> Result<Vec<PreviewItem>, StoreError> {
        pkg.validate().map_err(rule)?;
        let tx = self.conn.transaction()?;
        let out = plan(&tx, pkg)?
            .into_iter()
            .map(|(id, step)| PreviewItem {
                id,
                action: step.map_or(Action::Noop, |s| s.action),
            })
            .collect();
        tx.rollback()?;
        Ok(out)
    }

    /// Apply a package. All or nothing: any refusal leaves the project as it
    /// was. Conflicts are stored, not applied.
    pub fn apply_package(
        &mut self,
        pkg: &Package,
        sha: &str,
        actor: &str,
    ) -> Result<SyncReport, StoreError> {
        pkg.validate().map_err(rule)?;
        cablepath_showfile::check_actor(actor)?;
        let tx = self.conn.transaction()?;
        let archived = match dept_archived(&tx, &pkg.dept.id)? {
            Some(a) => a,
            None if pkg.kind == PackageKind::Snapshot => {
                insert_department(
                    &tx,
                    &SfDepartment {
                        id: pkg.dept.id.clone(),
                        key: pkg.dept.key.clone(),
                        name_fr: pkg.dept.name_fr.clone(),
                        name_en: pkg.dept.name_en.clone(),
                        lead: pkg.dept.lead.clone(),
                        modules: pkg.dept.modules.clone(),
                        ..Default::default()
                    },
                    actor,
                    "from package",
                )?;
                false
            }
            None => return Err(WriteError::UnknownDepartment(pkg.dept.id.clone()).into()),
        };
        let steps = plan(&tx, pkg)?;
        let mut rep = SyncReport::default();
        for (orig, (_, step)) in pkg.items.iter().zip(steps) {
            let Some(Step { item, action }) = step else {
                // Everything in it is already here: remember the agreement.
                if let Some(c) = current(&tx, &orig.id)? {
                    set_base(&tx, &orig.id, c.revision)?;
                }
                rep.noop += 1;
                continue;
            };
            match action {
                Action::Create => {
                    if archived {
                        return Err(WriteError::DepartmentArchived(pkg.dept.id.clone()).into());
                    }
                    replay(&tx, &item, true, 0, sha)?;
                    rep.created.push(item.id.clone());
                }
                Action::FastForward => {
                    let after = current(&tx, &item.id)?.map_or(0, |c| c.revision);
                    replay(&tx, &item, false, after, sha)?;
                    rep.fast_forwarded.push(item.id.clone());
                }
                Action::Noop => {
                    if let Some(c) = current(&tx, &item.id)? {
                        set_base(&tx, &item.id, c.revision)?;
                    }
                    rep.noop += 1;
                }
                Action::Conflict(reason) => {
                    // The same package never makes the same conflict twice,
                    // even after it was resolved.
                    let dup: bool = tx.query_row(
                        "SELECT EXISTS(SELECT 1 FROM sf_conflict WHERE record_id = ?1 AND package_sha = ?2)",
                        params![orig.id, sha],
                        |r| r.get(0),
                    )?;
                    if dup {
                        continue;
                    }
                    let local = current(&tx, &orig.id)?.map(|c| c.revision);
                    tx.execute(
                        "INSERT INTO sf_conflict (record_id, dept_id, reason, local_revision, theirs, package_sha)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                        params![orig.id, pkg.dept.id, reason.code(), local, item_to_json(orig), sha],
                    )?;
                    rep.conflicts.push(tx.last_insert_rowid());
                }
            }
        }
        let kind = match pkg.kind {
            PackageKind::Snapshot => "snapshot",
            PackageKind::Changes => "changes",
        };
        tx.execute(
            "INSERT INTO sf_sync_log (kind, dept_id, package_sha, created, fast_forwarded, noop, conflicts, actor)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                kind, pkg.dept.id, sha, rep.created.len() as i64, rep.fast_forwarded.len() as i64,
                rep.noop as i64, rep.conflicts.len() as i64, actor
            ],
        )?;
        tx.commit()?;
        Ok(rep)
    }

    pub fn list_conflicts(&self, open_only: bool) -> Result<Vec<ConflictRecord>, StoreError> {
        let rows = self
            .conn
            .prepare(
                "SELECT id, record_id, dept_id, reason, local_revision, theirs, package_sha, status,
                        resolved_by, created_at
                 FROM sf_conflict WHERE (?1 = 0 OR status = 'open') ORDER BY id",
            )?
            .query_map([open_only], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<i64>>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, String>(7)?,
                    r.get::<_, Option<String>>(8)?,
                    r.get::<_, String>(9)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows.into_iter()
            .map(
                |(
                    id,
                    record_id,
                    dept_id,
                    reason,
                    local_revision,
                    theirs,
                    package_sha,
                    status,
                    resolved_by,
                    created_at,
                )| {
                    Ok(ConflictRecord {
                        id,
                        record_id,
                        dept_id,
                        reason,
                        local_revision,
                        theirs: item_from_json(&theirs).map_err(rule)?,
                        package_sha,
                        status,
                        resolved_by,
                        created_at,
                    })
                },
            )
            .collect()
    }

    /// Resolve one open conflict. `TakeTheirs` writes the other side's last
    /// version as a new revision on top of the current one, so history keeps
    /// both. Either way the conflict is kept, marked resolved.
    pub fn resolve_conflict(
        &mut self,
        id: i64,
        how: Resolution,
        actor: &str,
    ) -> Result<(), StoreError> {
        cablepath_showfile::check_actor(actor)?;
        let tx = self.conn.transaction()?;
        let row: Option<(String, String)> = tx
            .query_row(
                "SELECT record_id, theirs FROM sf_conflict WHERE id = ?1 AND status = 'open'",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((record_id, theirs)) = row else {
            return Err(WriteError::NotFound(format!("open conflict {id}")).into());
        };
        let status = match how {
            Resolution::KeepLocal => "kept_local",
            Resolution::TakeTheirs => {
                let item = item_from_json(&theirs).map_err(rule)?;
                let last = item.revs.last().expect("validated when stored").clone();
                let cur = current(&tx, &record_id)?;
                let note = format!("conflit #{id} résolu : version du département");
                let new_rev = if last.deleted {
                    let c = cur.ok_or_else(|| WriteError::NotFound(record_id.clone()))?;
                    tombstone(&tx, &record_id, c.revision, actor, &note)?
                } else {
                    put(
                        &tx,
                        &SfWrite {
                            id: &record_id,
                            kind: &last.kind,
                            owner_dept: last.owner_dept.as_deref(),
                            source_ref: last.source_ref.as_deref(),
                            payload: &last.payload,
                            base_revision: cur.map(|c| c.revision),
                            actor,
                            note: &note,
                        },
                        false,
                    )?
                };
                set_base(&tx, &record_id, new_rev)?;
                "took_theirs"
            }
        };
        tx.execute(
            "UPDATE sf_conflict SET status = ?2, resolved_by = ?3,
                    resolved_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             WHERE id = ?1",
            params![id, status, actor],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn sync_log(&self) -> Result<Vec<SyncLogRecord>, StoreError> {
        Ok(self
            .conn
            .prepare(
                "SELECT kind, dept_id, package_sha, created, fast_forwarded, noop, conflicts, actor, at
                 FROM sf_sync_log ORDER BY id",
            )?
            .query_map([], |r| {
                Ok(SyncLogRecord {
                    kind: r.get(0)?,
                    dept_id: r.get(1)?,
                    package_sha: r.get(2)?,
                    created: r.get(3)?,
                    fast_forwarded: r.get(4)?,
                    noop: r.get(5)?,
                    conflicts: r.get(6)?,
                    actor: r.get(7)?,
                    at: r.get(8)?,
                })
            })?
            .collect::<Result<_, _>>()?)
    }
}
