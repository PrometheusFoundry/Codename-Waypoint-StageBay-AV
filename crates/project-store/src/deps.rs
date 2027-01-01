//! Dependencies (migration 21, ADR-0010 phase 4): references between records,
//! user-defined dependency rules, shared resources, and the impact of a
//! revision. Nothing is deleted: references are removed (kept), rules are
//! switched off (with history).

use crate::showfile::SfRecord;
use crate::{ProjectStore, StoreError};
use cablepath_showfile::deps::{
    Change, Rule, changed_fields, check_role, check_rule, rule_matches, rule_templates,
};
use cablepath_showfile::{WriteError, check_actor, check_id};
use rusqlite::{OptionalExtension, params};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefRecord {
    pub id: i64,
    pub from_record: String,
    pub to_record: String,
    pub role: String,
    pub created_by: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleRecord {
    pub rule: Rule,
    pub revision: i64,
}

/// A reference whose target is gone (deleted) or whose source is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnresolvedRef {
    pub ref_id: i64,
    pub from_record: String,
    pub to_record: String,
    /// `target_deleted` or `source_deleted`.
    pub why: String,
}

/// A record that records of other departments depend on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedResource {
    pub record_id: String,
    pub owner_dept: Option<String>,
    /// (record id, its owning department, role) of each dependent record.
    pub used_by: Vec<(String, Option<String>, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleHit {
    pub rule_id: String,
    pub to_dept: String,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefHit {
    pub from_record: String,
    pub from_dept: Option<String>,
    pub role: String,
}

/// What one revision of a record may affect. The owner is never listed as
/// affected by its own change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Impact {
    pub record_id: String,
    pub revision: i64,
    pub whole_record: bool,
    pub changed_fields: Vec<String>,
    pub rules: Vec<RuleHit>,
    pub referencing: Vec<RefHit>,
    /// Departments that may be affected, sorted, without the owner.
    pub departments: Vec<String>,
}

fn live_record(
    conn: &rusqlite::Connection,
    id: &str,
) -> Result<Option<(Option<String>, bool)>, StoreError> {
    Ok(conn
        .query_row(
            "SELECT owner_dept, deleted FROM sf_record WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get::<_, i64>(1)? != 0)),
        )
        .optional()?)
}

fn map_rule(r: &rusqlite::Row) -> rusqlite::Result<RuleRecord> {
    Ok(RuleRecord {
        rule: Rule {
            id: r.get(0)?,
            from_dept: r.get(1)?,
            from_kind: r.get(2)?,
            field: r.get(3)?,
            to_dept: r.get(4)?,
            note: r.get(5)?,
            active: r.get::<_, i64>(6)? != 0,
        },
        revision: r.get(7)?,
    })
}

const RULE_COLS: &str = "id, from_dept, from_kind, field, to_dept, note, active, revision";

impl ProjectStore {
    /// Record that `from` depends on `to`. Both must exist and not be deleted.
    pub fn add_ref(
        &mut self,
        from: &str,
        to: &str,
        role: &str,
        actor: &str,
    ) -> Result<i64, StoreError> {
        check_actor(actor)?;
        check_id(from)?;
        check_id(to)?;
        check_role(role)?;
        if from == to {
            return Err(
                WriteError::BadId(format!("{from}: a record cannot depend on itself")).into(),
            );
        }
        let tx = self.conn.transaction()?;
        for id in [from, to] {
            match live_record(&tx, id)? {
                None => return Err(WriteError::NotFound(id.to_string()).into()),
                Some((_, true)) => return Err(WriteError::AlreadyDeleted(id.to_string()).into()),
                Some(_) => {}
            }
        }
        let dup: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM sf_ref WHERE from_record = ?1 AND to_record = ?2
               AND role = ?3 AND removed_at IS NULL)",
            params![from, to, role],
            |r| r.get(0),
        )?;
        if dup {
            return Err(
                WriteError::BadId(format!("{from} -> {to} ({role}) already exists")).into(),
            );
        }
        tx.execute(
            "INSERT INTO sf_ref (from_record, to_record, role, created_by) VALUES (?1, ?2, ?3, ?4)",
            params![from, to, role, actor],
        )?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        Ok(id)
    }

    /// Remove a reference. The row stays, marked removed.
    pub fn remove_ref(&mut self, ref_id: i64, actor: &str) -> Result<(), StoreError> {
        check_actor(actor)?;
        let n = self.conn.execute(
            "UPDATE sf_ref SET removed_by = ?2, removed_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             WHERE id = ?1 AND removed_at IS NULL",
            params![ref_id, actor],
        )?;
        if n == 0 {
            return Err(WriteError::NotFound(format!("reference {ref_id}")).into());
        }
        Ok(())
    }

    /// Active references from or to a record (`None` = all).
    pub fn list_refs(&self, record: Option<&str>) -> Result<Vec<RefRecord>, StoreError> {
        Ok(self
            .conn
            .prepare(
                "SELECT id, from_record, to_record, role, created_by FROM sf_ref
                 WHERE removed_at IS NULL AND (?1 IS NULL OR from_record = ?1 OR to_record = ?1)
                 ORDER BY id",
            )?
            .query_map([record], |r| {
                Ok(RefRecord {
                    id: r.get(0)?,
                    from_record: r.get(1)?,
                    to_record: r.get(2)?,
                    role: r.get(3)?,
                    created_by: r.get(4)?,
                })
            })?
            .collect::<Result<_, _>>()?)
    }

    /// Active references that point at, or start from, a deleted record.
    /// Deleting a record never silently drops what depends on it.
    pub fn unresolved_refs(&self) -> Result<Vec<UnresolvedRef>, StoreError> {
        Ok(self
            .conn
            .prepare(
                "SELECT x.id, x.from_record, x.to_record,
                        CASE WHEN t.deleted = 1 THEN 'target_deleted' ELSE 'source_deleted' END
                 FROM sf_ref x
                 JOIN sf_record f ON f.id = x.from_record
                 JOIN sf_record t ON t.id = x.to_record
                 WHERE x.removed_at IS NULL AND (t.deleted = 1 OR f.deleted = 1)
                 ORDER BY x.id",
            )?
            .query_map([], |r| {
                Ok(UnresolvedRef {
                    ref_id: r.get(0)?,
                    from_record: r.get(1)?,
                    to_record: r.get(2)?,
                    why: r.get(3)?,
                })
            })?
            .collect::<Result<_, _>>()?)
    }

    /// Live records that live records of *other* departments depend on.
    pub fn shared_resources(&self) -> Result<Vec<SharedResource>, StoreError> {
        type UseRow = (String, Option<String>, String, Option<String>, String);
        let rows: Vec<UseRow> = self
            .conn
            .prepare(
                "SELECT t.id, t.owner_dept, f.id, f.owner_dept, x.role
                 FROM sf_ref x
                 JOIN sf_record f ON f.id = x.from_record
                 JOIN sf_record t ON t.id = x.to_record
                 WHERE x.removed_at IS NULL AND t.deleted = 0 AND f.deleted = 0
                   AND IFNULL(t.owner_dept, '') <> IFNULL(f.owner_dept, '')
                 ORDER BY t.rowid, x.id",
            )?
            .query_map([], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })?
            .collect::<Result<_, _>>()?;
        let mut out: Vec<SharedResource> = Vec::new();
        for (id, owner, user, user_dept, role) in rows {
            match out.last_mut().filter(|s| s.record_id == id) {
                Some(s) => s.used_by.push((user, user_dept, role)),
                None => out.push(SharedResource {
                    record_id: id,
                    owner_dept: owner,
                    used_by: vec![(user, user_dept, role)],
                }),
            }
        }
        Ok(out)
    }

    /// Add a dependency rule (revision 1). Both departments must exist.
    pub fn add_rule(&mut self, rule: &Rule, actor: &str) -> Result<(), StoreError> {
        check_actor(actor)?;
        check_rule(rule)?;
        let tx = self.conn.transaction()?;
        insert_rule(&tx, rule, actor, "created")?;
        tx.commit()?;
        Ok(())
    }

    /// Switch a rule on or off. History keeps every state.
    pub fn set_rule_active(
        &mut self,
        id: &str,
        active: bool,
        base_revision: i64,
        actor: &str,
        note: &str,
    ) -> Result<i64, StoreError> {
        check_actor(actor)?;
        let tx = self.conn.transaction()?;
        let cur: Option<i64> = tx
            .query_row(
                "SELECT revision FROM sf_dependency_rule WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .optional()?;
        let cur = cur.ok_or_else(|| WriteError::NotFound(format!("rule {id}")))?;
        let rev = cablepath_showfile::next_revision(
            Some(cablepath_showfile::Current {
                revision: cur,
                deleted: false,
            }),
            Some(base_revision),
        )?;
        tx.execute(
            "UPDATE sf_dependency_rule SET active = ?2, revision = ?3 WHERE id = ?1",
            params![id, active, rev],
        )?;
        tx.execute(
            "INSERT INTO sf_dependency_rule_history (rule_id, revision, active, note, actor)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, rev, active, note, actor],
        )?;
        tx.commit()?;
        Ok(rev)
    }

    pub fn list_rules(&self) -> Result<Vec<RuleRecord>, StoreError> {
        Ok(self
            .conn
            .prepare(&format!(
                "SELECT {RULE_COLS} FROM sf_dependency_rule ORDER BY rowid"
            ))?
            .query_map([], map_rule)?
            .collect::<Result<_, _>>()?)
    }

    /// Copy the starter rules whose two departments both exist (by key) into
    /// ordinary rows. A rule already present is skipped, so this is safe to
    /// repeat. Returns the ids it created.
    pub fn seed_rule_templates(&mut self, actor: &str) -> Result<Vec<String>, StoreError> {
        check_actor(actor)?;
        let tx = self.conn.transaction()?;
        let mut made = Vec::new();
        for t in rule_templates() {
            let id = format!("rule-{}", t.n);
            let dept = |key: &str| -> Result<Option<String>, StoreError> {
                Ok(tx
                    .query_row(
                        "SELECT id FROM sf_department WHERE key = ?1 COLLATE NOCASE",
                        [key],
                        |r| r.get(0),
                    )
                    .optional()?)
            };
            let (Some(from), Some(to)) = (dept(t.from_key)?, dept(t.to_key)?) else {
                continue;
            };
            let exists: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM sf_dependency_rule WHERE id = ?1)",
                [&id],
                |r| r.get(0),
            )?;
            if exists {
                continue;
            }
            let rule = Rule {
                id: id.clone(),
                from_dept: from,
                from_kind: t.from_kind.into(),
                field: t.field.map(String::from),
                to_dept: to,
                note: t.note.into(),
                active: true,
            };
            insert_rule(&tx, &rule, actor, "from template")?;
            made.push(id);
        }
        tx.commit()?;
        Ok(made)
    }

    /// What revision `revision` of a record may affect: the rules that fire
    /// for the fields it changed, and the records that depend on it. It only
    /// flags possible impact; it never says a department has accounted for it.
    pub fn impact_of(&self, record_id: &str, revision: i64) -> Result<Impact, StoreError> {
        let hist = self.record_history(record_id)?;
        let this = hist
            .iter()
            .find(|r| r.revision == revision)
            .ok_or_else(|| WriteError::NotFound(format!("{record_id} revision {revision}")))?;
        let prev = hist.iter().find(|r| r.revision == revision - 1);
        let whole = prev.is_none() || this.deleted || prev.is_some_and(|p| p.deleted);
        let fields = changed_fields(prev.map(|p| p.payload.as_str()), Some(&this.payload));
        self.impact_from(
            record_id,
            revision,
            this.owner_dept.clone(),
            &this.kind,
            whole,
            fields,
        )
    }

    /// Impact of a change described by its parts. Shared by `impact_of` (a revision
    /// that was written) and the revert preview (one that would be).
    pub(crate) fn impact_from(
        &self,
        record_id: &str,
        revision: i64,
        owner: Option<String>,
        kind: &str,
        whole: bool,
        fields: Vec<String>,
    ) -> Result<Impact, StoreError> {
        let change = if whole {
            Change::Whole
        } else {
            Change::Fields(fields.clone())
        };
        let mut rules = Vec::new();
        if let Some(o) = &owner {
            for r in self.list_rules()? {
                if rule_matches(&r.rule, o, kind, &change) {
                    rules.push(RuleHit {
                        rule_id: r.rule.id,
                        to_dept: r.rule.to_dept,
                        note: r.rule.note,
                    });
                }
            }
        }
        let referencing: Vec<RefHit> = self
            .conn
            .prepare(
                "SELECT x.from_record, f.owner_dept, x.role FROM sf_ref x
                 JOIN sf_record f ON f.id = x.from_record
                 WHERE x.to_record = ?1 AND x.removed_at IS NULL AND f.deleted = 0 ORDER BY x.id",
            )?
            .query_map([record_id], |r| {
                Ok(RefHit {
                    from_record: r.get(0)?,
                    from_dept: r.get(1)?,
                    role: r.get(2)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        let mut departments: Vec<String> = rules
            .iter()
            .map(|r| r.to_dept.clone())
            .chain(referencing.iter().filter_map(|r| r.from_dept.clone()))
            .filter(|d| Some(d) != owner.as_ref())
            .collect();
        departments.sort();
        departments.dedup();
        Ok(Impact {
            record_id: record_id.to_string(),
            revision,
            whole_record: whole,
            changed_fields: fields,
            rules,
            referencing,
            departments,
        })
    }

    /// Impact of a record's latest revision.
    pub fn impact_of_latest(&self, record_id: &str) -> Result<Impact, StoreError> {
        let rec: SfRecord = self
            .get_record(record_id)?
            .ok_or_else(|| WriteError::NotFound(record_id.to_string()))?;
        self.impact_of(record_id, rec.revision)
    }
}

fn insert_rule(
    tx: &rusqlite::Transaction,
    r: &Rule,
    actor: &str,
    note: &str,
) -> Result<(), StoreError> {
    for d in [&r.from_dept, &r.to_dept] {
        let ok: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM sf_department WHERE id = ?1)",
            [d],
            |x| x.get(0),
        )?;
        if !ok {
            return Err(WriteError::UnknownDepartment(d.clone()).into());
        }
    }
    let dup: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM sf_dependency_rule WHERE id = ?1)",
        [&r.id],
        |x| x.get(0),
    )?;
    if dup {
        return Err(WriteError::BadId(format!("{}: rule already exists", r.id)).into());
    }
    tx.execute(
        "INSERT INTO sf_dependency_rule (id, from_dept, from_kind, field, to_dept, note, active)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            r.id,
            r.from_dept,
            r.from_kind,
            r.field,
            r.to_dept,
            r.note,
            r.active
        ],
    )?;
    tx.execute(
        "INSERT INTO sf_dependency_rule_history (rule_id, revision, active, note, actor)
         VALUES (?1, 1, ?2, ?3, ?4)",
        params![r.id, r.active, note, actor],
    )?;
    Ok(())
}
