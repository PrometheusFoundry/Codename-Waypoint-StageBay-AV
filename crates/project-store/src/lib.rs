//! Local project store: a `project.cablepath/` folder holding
//! `data/project.sqlite`. Offline only (SQLite is compiled in via the
//! `bundled` feature). Lengths are stored as integer micrometres; no floats.
//!
//! The schema is versioned by an ordered `schema_migrations` table. A
//! database written by a newer app (unknown version) is refused, never
//! modified. Every save replaces the stored routes inside one transaction:
//! either all of it lands or none of it does.

use cablepath_domain::*;
use rusqlite::{Connection, OpenFlags, Transaction, params};
use std::path::{Path, PathBuf};

/// Ordered migrations. Append only; never edit a released entry.
const MIGRATIONS: &[(i64, &str, &str)] = &[
    (
        1,
        "routes, segments, rules, stock catalogs",
        "
    CREATE TABLE routes (
        id               TEXT PRIMARY KEY,
        position         INTEGER NOT NULL UNIQUE,
        label            TEXT NOT NULL,
        catalog_revision TEXT NOT NULL
    ) STRICT;
    CREATE TABLE segments (
        route_id          TEXT NOT NULL REFERENCES routes(id) ON DELETE CASCADE,
        position          INTEGER NOT NULL,
        id                TEXT NOT NULL,
        source_ref        TEXT NOT NULL,
        measured_um       INTEGER CHECK (measured_um >= 0),
        unresolved_reason TEXT,
        CHECK ((measured_um IS NULL) <> (unresolved_reason IS NULL)),
        PRIMARY KEY (route_id, id),
        UNIQUE (route_id, position)
    ) STRICT;
    CREATE TABLE rules (
        route_id      TEXT NOT NULL REFERENCES routes(id) ON DELETE CASCADE,
        position      INTEGER NOT NULL,
        id            TEXT NOT NULL,
        name          TEXT NOT NULL,
        kind          TEXT NOT NULL CHECK (kind IN
                        ('vertical_transition', 'slack', 'service_loop', 'allowance')),
        length_um     INTEGER NOT NULL CHECK (length_um >= 0),
        approved_by   TEXT,
        approved_date TEXT,
        revision      INTEGER NOT NULL CHECK (revision >= 0),
        CHECK ((approved_by IS NULL) = (approved_date IS NULL)),
        PRIMARY KEY (route_id, id),
        UNIQUE (route_id, position)
    ) STRICT;
    CREATE TABLE catalog_lengths (
        route_id  TEXT NOT NULL REFERENCES routes(id) ON DELETE CASCADE,
        position  INTEGER NOT NULL,
        length_um INTEGER NOT NULL CHECK (length_um >= 0),
        PRIMARY KEY (route_id, position)
    ) STRICT;
    ",
    ),
    (
        2,
        "route provenance: synthetic flag",
        // Routes saved before v2 have unknown provenance and are not claimed
        // as synthetic.
        "ALTER TABLE routes ADD COLUMN synthetic INTEGER NOT NULL DEFAULT 0
             CHECK (synthetic IN (0, 1));",
    ),
];

pub const LATEST_SCHEMA_VERSION: i64 = MIGRATIONS[MIGRATIONS.len() - 1].0;

/// One route with the rules and stock catalog it is calculated with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredRoute {
    pub label: String,
    pub route: Route,
    pub rules: Vec<RoutingRule>,
    pub catalog: StockCatalog,
    /// True when the route is built-in sample data (drives the UI banner).
    pub synthetic: bool,
}

/// SQL of one released migration (used by upgrade tests).
pub fn migration_sql(version: i64) -> Option<&'static str> {
    MIGRATIONS.iter().find(|m| m.0 == version).map(|m| m.2)
}

#[derive(Debug)]
pub enum StoreError {
    NotFound(PathBuf),
    AlreadyExists(PathBuf),
    SchemaTooNew {
        found: i64,
        supported: i64,
    },
    /// Stored data that cannot be mapped back to domain values.
    Corrupt(String),
    Io(std::io::Error),
    Sqlite(rusqlite::Error),
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StoreError::NotFound(p) => write!(f, "no project at {}", p.display()),
            StoreError::AlreadyExists(p) => write!(f, "{} already exists", p.display()),
            StoreError::SchemaTooNew { found, supported } => write!(
                f,
                "project schema version {found} is newer than this app supports ({supported})"
            ),
            StoreError::Corrupt(m) => write!(f, "corrupt project data: {m}"),
            StoreError::Io(e) => write!(f, "file error: {e}"),
            StoreError::Sqlite(e) => write!(f, "database error: {e}"),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<rusqlite::Error> for StoreError {
    fn from(e: rusqlite::Error) -> Self {
        StoreError::Sqlite(e)
    }
}

impl From<std::io::Error> for StoreError {
    fn from(e: std::io::Error) -> Self {
        StoreError::Io(e)
    }
}

#[derive(Debug)]
pub struct ProjectStore {
    conn: Connection,
}

fn db_path(dir: &Path) -> PathBuf {
    dir.join("data").join("project.sqlite")
}

impl ProjectStore {
    /// Create a new project folder. Refuses any existing path.
    pub fn create(dir: &Path) -> Result<Self, StoreError> {
        if dir.exists() {
            return Err(StoreError::AlreadyExists(dir.to_path_buf()));
        }
        std::fs::create_dir_all(dir.join("data"))?;
        Self::connect(Connection::open(db_path(dir))?)
    }

    /// Open an existing project, applying any pending migrations.
    pub fn open(dir: &Path) -> Result<Self, StoreError> {
        let path = db_path(dir);
        if !path.is_file() {
            return Err(StoreError::NotFound(dir.to_path_buf()));
        }
        Self::connect(Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?)
    }

    fn connect(mut conn: Connection) -> Result<Self, StoreError> {
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
                version    INTEGER PRIMARY KEY,
                name       TEXT NOT NULL,
                applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
            ) STRICT;",
        )?;
        let found = current_version(&conn)?;
        if found > LATEST_SCHEMA_VERSION {
            return Err(StoreError::SchemaTooNew {
                found,
                supported: LATEST_SCHEMA_VERSION,
            });
        }
        for &(version, name, sql) in MIGRATIONS.iter().filter(|m| m.0 > found) {
            let tx = conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.execute(
                "INSERT INTO schema_migrations (version, name) VALUES (?1, ?2)",
                params![version, name],
            )?;
            tx.commit()?;
        }
        Ok(ProjectStore { conn })
    }

    pub fn schema_version(&self) -> Result<i64, StoreError> {
        current_version(&self.conn)
    }

    /// Replace all stored routes in one transaction (all or nothing).
    pub fn save(&mut self, routes: &[StoredRoute]) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM routes", [])?;
        for (pos, r) in routes.iter().enumerate() {
            insert_route(&tx, pos as i64, r)?;
        }
        tx.commit()?;
        Ok(())
    }

    /// All stored routes, in the order they were saved.
    pub fn load(&self) -> Result<Vec<StoredRoute>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, label, catalog_revision, synthetic FROM routes ORDER BY position",
        )?;
        let heads = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, bool>(3)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        heads
            .into_iter()
            .map(|(id, label, revision, synthetic)| {
                Ok(StoredRoute {
                    label,
                    rules: self.load_rules(&id)?,
                    catalog: StockCatalog {
                        revision,
                        lengths: self.load_catalog(&id)?,
                    },
                    synthetic,
                    route: Route {
                        segments: self.load_segments(&id)?,
                        id,
                    },
                })
            })
            .collect()
    }

    fn load_segments(&self, route_id: &str) -> Result<Vec<RouteSegment>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, source_ref, measured_um, unresolved_reason FROM segments
             WHERE route_id = ?1 ORDER BY position",
        )?;
        let rows = stmt
            .query_map([route_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<i64>>(2)?,
                    row.get::<_, Option<String>>(3)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows.into_iter()
            .map(|(id, source, um, reason)| {
                let status = match (um, reason) {
                    (Some(um), None) => SegmentStatus::Measured(Length::from_um(um)),
                    (None, Some(reason)) => SegmentStatus::Unresolved { reason },
                    _ => {
                        return Err(StoreError::Corrupt(format!(
                            "segment {route_id}/{id} is neither measured nor unresolved"
                        )));
                    }
                };
                Ok(RouteSegment {
                    id,
                    source: SourceRef(source),
                    status,
                })
            })
            .collect()
    }

    fn load_rules(&self, route_id: &str) -> Result<Vec<RoutingRule>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, kind, length_um, approved_by, approved_date, revision
             FROM rules WHERE route_id = ?1 ORDER BY position",
        )?;
        let rows = stmt
            .query_map([route_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, Option<String>>(4)?,
                    row.get::<_, Option<String>>(5)?,
                    row.get::<_, i64>(6)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows.into_iter()
            .map(|(id, name, kind, um, by, date, revision)| {
                let corrupt =
                    |what: &str| StoreError::Corrupt(format!("rule {route_id}/{id}: {what}"));
                let kind = kind_from_str(&kind).ok_or_else(|| corrupt("unknown kind"))?;
                let approval = match (by, date) {
                    (Some(by), Some(date)) => Approval::Approved { by, date },
                    (None, None) => Approval::Pending,
                    _ => return Err(corrupt("half-recorded approval")),
                };
                let revision =
                    u32::try_from(revision).map_err(|_| corrupt("revision out of range"))?;
                Ok(RoutingRule {
                    id: id.clone(),
                    name,
                    kind,
                    length: Length::from_um(um),
                    approval,
                    revision,
                })
            })
            .collect()
    }

    fn load_catalog(&self, route_id: &str) -> Result<Vec<Length>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT length_um FROM catalog_lengths WHERE route_id = ?1 ORDER BY position",
        )?;
        let lengths = stmt
            .query_map([route_id], |row| row.get::<_, i64>(0).map(Length::from_um))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(lengths)
    }
}

fn current_version(conn: &Connection) -> Result<i64, StoreError> {
    Ok(conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |r| r.get(0),
    )?)
}

fn insert_route(tx: &Transaction, pos: i64, r: &StoredRoute) -> Result<(), StoreError> {
    let route_id = &r.route.id;
    tx.execute(
        "INSERT INTO routes (id, position, label, catalog_revision, synthetic)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![route_id, pos, r.label, r.catalog.revision, r.synthetic],
    )?;
    for (i, s) in r.route.segments.iter().enumerate() {
        let (um, reason) = match &s.status {
            SegmentStatus::Measured(l) => (Some(l.um()), None),
            SegmentStatus::Unresolved { reason } => (None, Some(reason.as_str())),
        };
        tx.execute(
            "INSERT INTO segments (route_id, position, id, source_ref, measured_um, unresolved_reason)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![route_id, i as i64, s.id, s.source.0, um, reason],
        )?;
    }
    for (i, rule) in r.rules.iter().enumerate() {
        let (by, date) = match &rule.approval {
            Approval::Approved { by, date } => (Some(by.as_str()), Some(date.as_str())),
            Approval::Pending => (None, None),
        };
        tx.execute(
            "INSERT INTO rules (route_id, position, id, name, kind, length_um, approved_by, approved_date, revision)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                route_id,
                i as i64,
                rule.id,
                rule.name,
                kind_to_str(rule.kind),
                rule.length.um(),
                by,
                date,
                rule.revision
            ],
        )?;
    }
    for (i, l) in r.catalog.lengths.iter().enumerate() {
        tx.execute(
            "INSERT INTO catalog_lengths (route_id, position, length_um) VALUES (?1, ?2, ?3)",
            params![route_id, i as i64, l.um()],
        )?;
    }
    Ok(())
}

fn kind_to_str(k: RuleKind) -> &'static str {
    match k {
        RuleKind::VerticalTransition => "vertical_transition",
        RuleKind::Slack => "slack",
        RuleKind::ServiceLoop => "service_loop",
        RuleKind::Allowance => "allowance",
    }
}

fn kind_from_str(s: &str) -> Option<RuleKind> {
    Some(match s {
        "vertical_transition" => RuleKind::VerticalTransition,
        "slack" => RuleKind::Slack,
        "service_loop" => RuleKind::ServiceLoop,
        "allowance" => RuleKind::Allowance,
        _ => return None,
    })
}
