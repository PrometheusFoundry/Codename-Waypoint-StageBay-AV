//! The unified show file (migrations 18 and 19, ADR-0010): the Master Show File info,
//! departments, and records with an append-only revision history.
//!
//! Every write is one transaction: the record row and its revision row land
//! together or not at all. Conflicts are found by comparing revisions. Nothing
//! is ever deleted: a delete appends a tombstone revision.

use crate::{ProjectStore, StoreError};
use cablepath_showfile::{
    Current, ProjectStatus, SHOW_INFO_ID, SHOW_INFO_KIND, WriteError, check_actor, check_dept_key,
    check_id, check_kind, check_kind_syntax, check_modules, check_source_ref, next_revision,
    next_revision_for_delete, template,
};
use rusqlite::{OptionalExtension, Transaction, params};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShowInfo {
    pub name: String,
    pub project_number: String,
    pub client: String,
    pub venue: String,
    pub status: ProjectStatus,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SfDepartment {
    pub id: String,
    pub key: String,
    pub name_fr: String,
    pub name_en: String,
    pub lead: String,
    pub status: String,
    pub archived: bool,
    /// Record kinds this department's workspace shows, in order.
    pub modules: Vec<String>,
    /// Filled when read; ignored on write.
    pub revision: i64,
}

/// One revision of a department, from the append-only history.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SfDepartmentRevision {
    pub revision: i64,
    pub department: SfDepartment,
    pub actor: String,
    pub note: String,
    pub at: String,
}

/// What a department sees in its own workspace: its modules with live record
/// counts (zero included), plus owned kinds that no module lists.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DepartmentWorkspace {
    pub department: SfDepartment,
    pub modules: Vec<(String, i64)>,
    pub other_kinds: Vec<(String, i64)>,
    pub live_records: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SfRecord {
    pub id: String,
    pub kind: String,
    pub owner_dept: Option<String>,
    pub source_ref: Option<String>,
    pub revision: i64,
    pub payload: String,
    pub deleted: bool,
    pub created_at: String,
    pub updated_at: String,
}

/// One revision of a record, as kept in the append-only history.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SfRevision {
    pub revision: i64,
    pub kind: String,
    pub owner_dept: Option<String>,
    pub source_ref: Option<String>,
    pub payload: String,
    pub deleted: bool,
    pub actor: String,
    pub note: String,
    pub base_revision: Option<i64>,
    pub at: String,
}

/// A write. `base_revision` is `None` for a new record and the revision the
/// caller last saw for an existing one.
#[derive(Clone, Debug)]
pub struct SfWrite<'a> {
    pub id: &'a str,
    pub kind: &'a str,
    pub owner_dept: Option<&'a str>,
    pub source_ref: Option<&'a str>,
    pub payload: &'a str,
    pub base_revision: Option<i64>,
    pub actor: &'a str,
    pub note: &'a str,
}

#[derive(Clone, Debug, Default)]
pub struct RecordFilter<'a> {
    pub kind: Option<&'a str>,
    /// `Some(None)` = records owned by Master only.
    pub owner_dept: Option<Option<&'a str>>,
    pub include_deleted: bool,
}

/// Counts for the Master dashboard, computed from the authoritative rows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MasterSummary {
    pub live_records: i64,
    pub deleted_records: i64,
    /// (department id or `None` for Master-owned, live records).
    pub by_department: Vec<(Option<String>, i64)>,
    pub by_kind: Vec<(String, i64)>,
}

fn json_check(tx: &Transaction, payload: &str) -> Result<(), StoreError> {
    let ok: bool = tx.query_row(
        "SELECT CASE WHEN json_valid(?1) THEN json_type(?1) = 'object' ELSE 0 END",
        [payload],
        |r| r.get(0),
    )?;
    if ok {
        Ok(())
    } else {
        Err(WriteError::PayloadNotObject.into())
    }
}

pub(crate) fn current(tx: &Transaction, id: &str) -> Result<Option<Current>, StoreError> {
    Ok(tx
        .query_row(
            "SELECT revision, deleted FROM sf_record WHERE id = ?1",
            [id],
            |r| {
                Ok(Current {
                    revision: r.get(0)?,
                    deleted: r.get::<_, i64>(1)? != 0,
                })
            },
        )
        .optional()?)
}

/// `None` = no such department, `Some(archived)` otherwise.
pub(crate) fn dept_archived(tx: &Transaction, id: &str) -> Result<Option<bool>, StoreError> {
    Ok(tx
        .query_row(
            "SELECT archived FROM sf_department WHERE id = ?1",
            [id],
            |r| Ok(r.get::<_, i64>(0)? != 0),
        )
        .optional()?)
}

/// Shared by `put_record` and the Master info write. `reserved_ok` lets the
/// app write its own `show.*` kinds.
pub(crate) fn put(tx: &Transaction, w: &SfWrite, reserved_ok: bool) -> Result<i64, StoreError> {
    check_id(w.id)?;
    if reserved_ok {
        check_kind_syntax(w.kind)?
    } else {
        check_kind(w.kind)?
    }
    if let Some(r) = w.source_ref {
        check_source_ref(r)?;
    }
    check_actor(w.actor)?;
    json_check(tx, w.payload)?;
    let cur = current(tx, w.id)?;
    if let Some(d) = w.owner_dept {
        match dept_archived(tx, d)? {
            None => return Err(WriteError::UnknownDepartment(d.to_string()).into()),
            // An archived department keeps the records it already owns
            // editable; it cannot take new ones.
            Some(true) if !record_owned_by(tx, w.id, d)? => {
                return Err(WriteError::DepartmentArchived(d.to_string()).into());
            }
            Some(_) => {}
        }
    }
    let rev = next_revision(cur, w.base_revision)?;
    if rev == 1 {
        tx.execute(
            "INSERT INTO sf_record (id, kind, owner_dept, source_ref, revision, payload)
             VALUES (?1, ?2, ?3, ?4, 1, ?5)",
            params![w.id, w.kind, w.owner_dept, w.source_ref, w.payload],
        )?;
    } else {
        tx.execute(
            "UPDATE sf_record SET kind = ?2, owner_dept = ?3, source_ref = ?4, revision = ?5,
                    payload = ?6, deleted = 0,
                    updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             WHERE id = ?1",
            params![w.id, w.kind, w.owner_dept, w.source_ref, rev, w.payload],
        )?;
    }
    tx.execute(
        "INSERT INTO sf_record_revision
           (record_id, revision, kind, owner_dept, source_ref, payload, deleted, actor, note, base_revision)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?7, ?8, ?9)",
        params![w.id, rev, w.kind, w.owner_dept, w.source_ref, w.payload, w.actor, w.note, w.base_revision],
    )?;
    Ok(rev)
}

fn record_owned_by(tx: &Transaction, id: &str, dept: &str) -> Result<bool, StoreError> {
    Ok(tx
        .query_row(
            "SELECT 1 FROM sf_record WHERE id = ?1 AND owner_dept = ?2",
            [id, dept],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

fn map_record(r: &rusqlite::Row) -> rusqlite::Result<SfRecord> {
    Ok(SfRecord {
        id: r.get(0)?,
        kind: r.get(1)?,
        owner_dept: r.get(2)?,
        source_ref: r.get(3)?,
        revision: r.get(4)?,
        payload: r.get(5)?,
        deleted: r.get::<_, i64>(6)? != 0,
        created_at: r.get(7)?,
        updated_at: r.get(8)?,
    })
}

const RECORD_COLS: &str =
    "id, kind, owner_dept, source_ref, revision, payload, deleted, created_at, updated_at";

impl ProjectStore {
    /// Create the Master Show File: records the show information as revision 1
    /// of the reserved `show.info` record. Refused if it already exists.
    pub fn create_master(&mut self, info: &ShowInfo, actor: &str) -> Result<(), StoreError> {
        if info.name.trim().is_empty() {
            return Err(WriteError::BlankName.into());
        }
        let tx = self.conn.transaction()?;
        if current(&tx, SHOW_INFO_ID)?.is_some() {
            return Err(WriteError::MasterExists.into());
        }
        put_info(&tx, info, None, actor, "created")?;
        tx.commit()?;
        Ok(())
    }

    pub fn has_master(&self) -> Result<bool, StoreError> {
        Ok(self
            .conn
            .query_row(
                "SELECT 1 FROM sf_record WHERE id = ?1",
                [SHOW_INFO_ID],
                |_| Ok(()),
            )
            .optional()?
            .is_some())
    }

    /// The show information and its current revision.
    pub fn show_info(&self) -> Result<Option<(ShowInfo, i64)>, StoreError> {
        let row = self
            .conn
            .query_row(
                "SELECT json_extract(payload,'$.name'), json_extract(payload,'$.project_number'),
                        json_extract(payload,'$.client'), json_extract(payload,'$.venue'),
                        json_extract(payload,'$.status'), revision
                 FROM sf_record WHERE id = ?1",
                [SHOW_INFO_ID],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, i64>(5)?,
                    ))
                },
            )
            .optional()?;
        let Some((name, project_number, client, venue, status, rev)) = row else {
            return Ok(None);
        };
        let status = ProjectStatus::from_code(&status)
            .ok_or_else(|| StoreError::Corrupt(format!("show status {status:?}")))?;
        Ok(Some((
            ShowInfo {
                name,
                project_number,
                client,
                venue,
                status,
            },
            rev,
        )))
    }

    /// Replace the show information. `base_revision` is the revision the
    /// caller last read; a stale base is refused and nothing is written.
    pub fn update_show_info(
        &mut self,
        info: &ShowInfo,
        base_revision: i64,
        actor: &str,
        note: &str,
    ) -> Result<i64, StoreError> {
        if info.name.trim().is_empty() {
            return Err(WriteError::BlankName.into());
        }
        let tx = self.conn.transaction()?;
        if current(&tx, SHOW_INFO_ID)?.is_none() {
            return Err(WriteError::NoMaster.into());
        }
        let rev = put_info(&tx, info, Some(base_revision), actor, note)?;
        tx.commit()?;
        Ok(rev)
    }

    /// Add a department (revision 1). The id and key are the caller's; keys
    /// are unique ignoring case. The modules default to none.
    pub fn add_department(&mut self, d: &SfDepartment, actor: &str) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        insert_department(&tx, d, actor, "created")?;
        tx.commit()?;
        Ok(())
    }

    /// Create departments from built-in templates, all or nothing. A template
    /// whose key already exists is skipped, so seeding twice changes nothing.
    /// Returns the ids it created.
    pub fn seed_templates(
        &mut self,
        keys: &[&str],
        actor: &str,
    ) -> Result<Vec<String>, StoreError> {
        let tpls = keys
            .iter()
            .map(|k| template(k).ok_or_else(|| WriteError::UnknownTemplate((*k).to_string())))
            .collect::<Result<Vec<_>, _>>()?;
        let tx = self.conn.transaction()?;
        let mut made = Vec::new();
        for t in tpls {
            let exists: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM sf_department WHERE key = ?1 COLLATE NOCASE)",
                [t.key],
                |r| r.get(0),
            )?;
            if exists {
                continue;
            }
            let d = SfDepartment {
                id: format!("dept-{}", t.key),
                key: t.key.to_string(),
                name_fr: t.name_fr.to_string(),
                name_en: t.name_en.to_string(),
                modules: t.modules.iter().map(|m| m.to_string()).collect(),
                ..Default::default()
            };
            insert_department(&tx, &d, actor, "from template")?;
            made.push(d.id);
        }
        tx.commit()?;
        Ok(made)
    }

    /// Change a department's name, key, lead, status and modules. The caller
    /// passes the revision it read; a stale one is refused. Archiving has its
    /// own call.
    pub fn update_department(
        &mut self,
        d: &SfDepartment,
        base_revision: i64,
        actor: &str,
        note: &str,
    ) -> Result<i64, StoreError> {
        check_actor(actor)?;
        check_dept_key(&d.key)?;
        check_modules(&d.modules)?;
        if d.name_fr.trim().is_empty() || d.name_en.trim().is_empty() {
            return Err(WriteError::BlankName.into());
        }
        let tx = self.conn.transaction()?;
        let rev = next_dept_revision(&tx, &d.id, base_revision)?;
        let clash: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM sf_department WHERE key = ?1 COLLATE NOCASE AND id <> ?2)",
            [&d.key, &d.id],
            |r| r.get(0),
        )?;
        if clash {
            return Err(WriteError::DuplicateDepartment(d.key.clone()).into());
        }
        tx.execute(
            "UPDATE sf_department SET key = ?2, name_fr = ?3, name_en = ?4, lead = ?5,
                    status = ?6, modules = ?7, revision = ?8 WHERE id = ?1",
            params![
                d.id,
                d.key,
                d.name_fr,
                d.name_en,
                d.lead,
                status_or_active(&d.status),
                modules_json(&d.modules),
                rev
            ],
        )?;
        dept_history(&tx, &d.id, rev, actor, note)?;
        tx.commit()?;
        Ok(rev)
    }

    /// Archive or restore a department. Its records and history stay; an
    /// archived department cannot take new records.
    pub fn set_department_archived(
        &mut self,
        id: &str,
        archived: bool,
        base_revision: i64,
        actor: &str,
        note: &str,
    ) -> Result<i64, StoreError> {
        check_actor(actor)?;
        let tx = self.conn.transaction()?;
        let rev = next_dept_revision(&tx, id, base_revision)?;
        tx.execute(
            "UPDATE sf_department SET archived = ?2, revision = ?3 WHERE id = ?1",
            params![id, archived, rev],
        )?;
        dept_history(&tx, id, rev, actor, note)?;
        tx.commit()?;
        Ok(rev)
    }

    pub fn get_department(&self, id: &str) -> Result<Option<SfDepartment>, StoreError> {
        read_departments(&self.conn, Some(id)).map(|mut v| v.pop())
    }

    pub fn list_departments(&self) -> Result<Vec<SfDepartment>, StoreError> {
        read_departments(&self.conn, None)
    }

    pub fn department_history(&self, id: &str) -> Result<Vec<SfDepartmentRevision>, StoreError> {
        self
            .conn
            .prepare(
                "SELECT revision, key, name_fr, name_en, lead, status, archived, modules, actor, note, at
                 FROM sf_department_history WHERE dept_id = ?1 ORDER BY revision",
            )?
            .query_map([id], |r| {
                let modules: String = r.get(7)?;
                Ok((
                    SfDepartmentRevision {
                        revision: r.get(0)?,
                        department: SfDepartment {
                            id: id.to_string(),
                            key: r.get(1)?,
                            name_fr: r.get(2)?,
                            name_en: r.get(3)?,
                            lead: r.get(4)?,
                            status: r.get(5)?,
                            archived: r.get::<_, i64>(6)? != 0,
                            modules: Vec::new(),
                            revision: r.get(0)?,
                        },
                        actor: r.get(8)?,
                        note: r.get(9)?,
                        at: r.get(10)?,
                    },
                    modules,
                ))
            })?
            .map(|x| {
                let (mut rev, m) = x?;
                rev.department.modules = parse_modules(&self.conn, &m)?;
                Ok(rev)
            })
            .collect::<Result<_, StoreError>>()
    }

    /// The department's own workspace: its modules with live counts, and the
    /// owned kinds that no module lists. Counts come from the authoritative
    /// rows; nothing is copied.
    pub fn department_workspace(
        &self,
        id: &str,
    ) -> Result<Option<DepartmentWorkspace>, StoreError> {
        let Some(department) = self.get_department(id)? else {
            return Ok(None);
        };
        let counts: Vec<(String, i64)> = self
            .conn
            .prepare(
                "SELECT kind, COUNT(*) FROM sf_record
                 WHERE owner_dept = ?1 AND deleted = 0 GROUP BY kind ORDER BY kind",
            )?
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        let live_records = counts.iter().map(|c| c.1).sum();
        let modules = department
            .modules
            .iter()
            .map(|m| {
                (
                    m.clone(),
                    counts.iter().find(|c| &c.0 == m).map_or(0, |c| c.1),
                )
            })
            .collect();
        let other_kinds = counts
            .into_iter()
            .filter(|c| !department.modules.contains(&c.0))
            .collect();
        Ok(Some(DepartmentWorkspace {
            department,
            modules,
            other_kinds,
            live_records,
        }))
    }

    /// Create or change a record. Returns its new revision. A stale
    /// `base_revision` is a conflict: nothing is written.
    pub fn put_record(&mut self, w: &SfWrite) -> Result<i64, StoreError> {
        let tx = self.conn.transaction()?;
        let rev = put(&tx, w, false)?;
        tx.commit()?;
        Ok(rev)
    }

    /// Tombstone a record. History and the last payload are kept.
    pub fn delete_record(
        &mut self,
        id: &str,
        base_revision: i64,
        actor: &str,
        note: &str,
    ) -> Result<i64, StoreError> {
        check_actor(actor)?;
        if id == SHOW_INFO_ID {
            return Err(WriteError::BadId(id.to_string()).into());
        }
        let tx = self.conn.transaction()?;
        let rev = tombstone(&tx, id, base_revision, actor, note)?;
        tx.commit()?;
        Ok(rev)
    }

    pub fn get_record(&self, id: &str) -> Result<Option<SfRecord>, StoreError> {
        Ok(self
            .conn
            .query_row(
                &format!("SELECT {RECORD_COLS} FROM sf_record WHERE id = ?1"),
                [id],
                map_record,
            )
            .optional()?)
    }

    /// Records in creation order. The reserved `show.info` record is not listed.
    pub fn list_records(&self, f: &RecordFilter) -> Result<Vec<SfRecord>, StoreError> {
        let mut sql = format!("SELECT {RECORD_COLS} FROM sf_record WHERE kind NOT LIKE 'show.%'");
        let mut args: Vec<Option<String>> = Vec::new();
        if let Some(k) = f.kind {
            args.push(Some(k.to_string()));
            sql.push_str(&format!(" AND kind = ?{}", args.len()));
        }
        match f.owner_dept {
            None => {}
            Some(None) => sql.push_str(" AND owner_dept IS NULL"),
            Some(Some(d)) => {
                args.push(Some(d.to_string()));
                sql.push_str(&format!(" AND owner_dept = ?{}", args.len()));
            }
        }
        if !f.include_deleted {
            sql.push_str(" AND deleted = 0");
        }
        sql.push_str(" ORDER BY rowid");
        Ok(self
            .conn
            .prepare(&sql)?
            .query_map(rusqlite::params_from_iter(args.iter()), map_record)?
            .collect::<Result<_, _>>()?)
    }

    /// Every revision of a record, oldest first. Includes tombstones.
    pub fn record_history(&self, id: &str) -> Result<Vec<SfRevision>, StoreError> {
        Ok(self
            .conn
            .prepare(
                "SELECT revision, kind, owner_dept, source_ref, payload, deleted, actor, note,
                        base_revision, at
                 FROM sf_record_revision WHERE record_id = ?1 ORDER BY revision",
            )?
            .query_map([id], |r| {
                Ok(SfRevision {
                    revision: r.get(0)?,
                    kind: r.get(1)?,
                    owner_dept: r.get(2)?,
                    source_ref: r.get(3)?,
                    payload: r.get(4)?,
                    deleted: r.get::<_, i64>(5)? != 0,
                    actor: r.get(6)?,
                    note: r.get(7)?,
                    base_revision: r.get(8)?,
                    at: r.get(9)?,
                })
            })?
            .collect::<Result<_, _>>()?)
    }

    /// Aggregates over the authoritative rows. Nothing is stored or copied.
    pub fn master_summary(&self) -> Result<MasterSummary, StoreError> {
        let (live, dead): (i64, i64) = self.conn.query_row(
            "SELECT COALESCE(SUM(deleted = 0), 0), COALESCE(SUM(deleted = 1), 0)
             FROM sf_record WHERE kind NOT LIKE 'show.%'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let by_department = self
            .conn
            .prepare(
                "SELECT owner_dept, COUNT(*) FROM sf_record
                 WHERE deleted = 0 AND kind NOT LIKE 'show.%'
                 GROUP BY owner_dept ORDER BY owner_dept IS NULL, owner_dept",
            )?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        let by_kind = self
            .conn
            .prepare(
                "SELECT kind, COUNT(*) FROM sf_record
                 WHERE deleted = 0 AND kind NOT LIKE 'show.%'
                 GROUP BY kind ORDER BY kind",
            )?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(MasterSummary {
            live_records: live,
            deleted_records: dead,
            by_department,
            by_kind,
        })
    }
}

pub(crate) fn json_esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o
}

/// The show information as a JSON object. Strings are escaped here so the
/// store needs no JSON library; SQLite re-checks validity on insert.
fn info_payload(info: &ShowInfo) -> String {
    format!(
        "{{\"name\":\"{}\",\"project_number\":\"{}\",\"client\":\"{}\",\"venue\":\"{}\",\"status\":\"{}\"}}",
        json_esc(&info.name),
        json_esc(&info.project_number),
        json_esc(&info.client),
        json_esc(&info.venue),
        info.status.code()
    )
}

fn put_info(
    tx: &Transaction,
    info: &ShowInfo,
    base: Option<i64>,
    actor: &str,
    note: &str,
) -> Result<i64, StoreError> {
    let payload = info_payload(info);
    put(
        tx,
        &SfWrite {
            id: SHOW_INFO_ID,
            kind: SHOW_INFO_KIND,
            owner_dept: None,
            source_ref: None,
            payload: &payload,
            base_revision: base,
            actor,
            note,
        },
        true,
    )
}

fn status_or_active(s: &str) -> &str {
    if s.trim().is_empty() { "active" } else { s }
}

fn modules_json(modules: &[String]) -> String {
    // Module names are validated lowercase `a-z0-9_.`, so no escaping is needed.
    format!(
        "[{}]",
        modules
            .iter()
            .map(|m| format!("\"{m}\""))
            .collect::<Vec<_>>()
            .join(",")
    )
}

fn parse_modules(conn: &rusqlite::Connection, json: &str) -> Result<Vec<String>, StoreError> {
    Ok(conn
        .prepare("SELECT value FROM json_each(?1) ORDER BY key")?
        .query_map([json], |r| r.get(0))?
        .collect::<Result<_, _>>()?)
}

fn read_departments(
    conn: &rusqlite::Connection,
    id: Option<&str>,
) -> Result<Vec<SfDepartment>, StoreError> {
    let rows = conn
        .prepare(
            "SELECT id, key, name_fr, name_en, lead, status, archived, revision, modules
             FROM sf_department WHERE (?1 IS NULL OR id = ?1) ORDER BY rowid",
        )?
        .query_map([id], |r| {
            Ok((
                SfDepartment {
                    id: r.get(0)?,
                    key: r.get(1)?,
                    name_fr: r.get(2)?,
                    name_en: r.get(3)?,
                    lead: r.get(4)?,
                    status: r.get(5)?,
                    archived: r.get::<_, i64>(6)? != 0,
                    revision: r.get(7)?,
                    modules: Vec::new(),
                },
                r.get::<_, String>(8)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    rows.into_iter()
        .map(|(mut d, m)| {
            d.modules = parse_modules(conn, &m)?;
            Ok(d)
        })
        .collect()
}

pub(crate) fn insert_department(
    tx: &Transaction,
    d: &SfDepartment,
    actor: &str,
    note: &str,
) -> Result<(), StoreError> {
    check_actor(actor)?;
    check_id(&d.id)?;
    check_dept_key(&d.key)?;
    check_modules(&d.modules)?;
    if d.name_fr.trim().is_empty() || d.name_en.trim().is_empty() {
        return Err(WriteError::BlankName.into());
    }
    let dup: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM sf_department WHERE key = ?1 COLLATE NOCASE)",
        [&d.key],
        |r| r.get(0),
    )?;
    if dup {
        return Err(WriteError::DuplicateDepartment(d.key.clone()).into());
    }
    tx.execute(
        "INSERT INTO sf_department (id, key, name_fr, name_en, lead, status, archived, modules, revision)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1)",
        params![d.id, d.key, d.name_fr, d.name_en, d.lead, status_or_active(&d.status), d.archived, modules_json(&d.modules)],
    )?;
    dept_history(tx, &d.id, 1, actor, note)
}

fn next_dept_revision(tx: &Transaction, id: &str, base: i64) -> Result<i64, StoreError> {
    let cur: Option<i64> = tx
        .query_row(
            "SELECT revision FROM sf_department WHERE id = ?1",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    let Some(cur) = cur else {
        return Err(WriteError::UnknownDepartment(id.to_string()).into());
    };
    Ok(next_revision(
        Some(Current {
            revision: cur,
            deleted: false,
        }),
        Some(base),
    )?)
}

fn dept_history(
    tx: &Transaction,
    id: &str,
    rev: i64,
    actor: &str,
    note: &str,
) -> Result<(), StoreError> {
    tx.execute(
        "INSERT INTO sf_department_history
           (dept_id, revision, key, name_fr, name_en, lead, status, archived, modules, actor, note)
         SELECT id, ?2, key, name_fr, name_en, lead, status, archived, modules, ?3, ?4
         FROM sf_department WHERE id = ?1",
        params![id, rev, actor, note],
    )?;
    Ok(())
}

/// Append a tombstone revision (the caller commits).
pub(crate) fn tombstone(
    tx: &Transaction,
    id: &str,
    base_revision: i64,
    actor: &str,
    note: &str,
) -> Result<i64, StoreError> {
    let rev = next_revision_for_delete(id, current(tx, id)?, base_revision)?;
    tx.execute(
        "INSERT INTO sf_record_revision
           (record_id, revision, kind, owner_dept, source_ref, payload, deleted, actor, note, base_revision)
         SELECT id, ?2, kind, owner_dept, source_ref, payload, 1, ?3, ?4, ?5
         FROM sf_record WHERE id = ?1",
        params![id, rev, actor, note, base_revision],
    )?;
    tx.execute(
        "UPDATE sf_record SET revision = ?2, deleted = 1,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?1",
        params![id, rev],
    )?;
    Ok(rev)
}
