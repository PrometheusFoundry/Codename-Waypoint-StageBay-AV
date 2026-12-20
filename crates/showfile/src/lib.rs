//! Pure rules of the unified show file (ADR-0010).
//!
//! A show file is made of **records**: each has a stable id, a kind, one
//! owning department (or none = Master), an optional reference to the module
//! record it indexes, and a revision. This crate holds the validation and the
//! revision rule only. No I/O, no clock reads, no length calculation: lengths
//! only ever come from the measurement engine.

use std::fmt;

pub const MAX_ID_LEN: usize = 64;
pub const MAX_KIND_LEN: usize = 48;
/// Id of the single record that marks a project as having a Master Show File.
pub const SHOW_INFO_ID: &str = "show";
/// Kind of that record. Kinds starting with `show.` are reserved for the app.
pub const SHOW_INFO_KIND: &str = "show.info";
const RESERVED_PREFIX: &str = "show.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WriteError {
    /// Empty, too long, or characters outside `A-Z a-z 0-9 _ . : -`.
    BadId(String),
    /// Kinds are lowercase `a-z0-9_.`, start with a letter, max 48 characters.
    BadKind(String),
    /// A reference reads `module:id`, both parts non-empty.
    BadSourceRef(String),
    /// Kinds starting with `show.` belong to the app.
    ReservedKind(String),
    /// The payload must be one JSON object.
    PayloadNotObject,
    /// The caller's base revision is not the current one. Nothing was written.
    StaleBase {
        current: i64,
        base: Option<i64>,
    },
    /// A write for a new id must not name a base revision.
    NewRecordWithBase(i64),
    /// No record has this id.
    NotFound(String),
    /// The record is already deleted (a tombstone).
    AlreadyDeleted(String),
    /// The owning department does not exist.
    UnknownDepartment(String),
    /// The actor (who made the change) must be named.
    BlankActor,
    BlankName,
    /// The Master Show File already exists in this project.
    MasterExists,
    /// No Master Show File has been created yet.
    NoMaster,
    /// Department key already used (ignoring case).
    DuplicateDepartment(String),
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use WriteError::*;
        match self {
            BadId(s) => write!(f, "invalid id {s:?}"),
            BadKind(s) => write!(f, "invalid kind {s:?}"),
            BadSourceRef(s) => write!(f, "invalid reference {s:?} (expected module:id)"),
            ReservedKind(s) => write!(f, "kind {s:?} is reserved"),
            PayloadNotObject => write!(f, "payload must be a JSON object"),
            StaleBase { current, base } => {
                write!(
                    f,
                    "stale write: record is at revision {current}, base was {base:?}"
                )
            }
            NewRecordWithBase(b) => write!(f, "new record cannot have a base revision ({b})"),
            NotFound(id) => write!(f, "no record {id:?}"),
            AlreadyDeleted(id) => write!(f, "record {id:?} is already deleted"),
            UnknownDepartment(d) => write!(f, "unknown department {d:?}"),
            BlankActor => write!(f, "the actor must be named"),
            BlankName => write!(f, "a name is required"),
            MasterExists => write!(f, "this project already has a Master Show File"),
            NoMaster => write!(f, "create the Master Show File first"),
            DuplicateDepartment(k) => write!(f, "department {k:?} already exists"),
        }
    }
}

impl std::error::Error for WriteError {}

fn id_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | ':' | '-')
}

pub fn check_id(id: &str) -> Result<(), WriteError> {
    if id.is_empty() || id.len() > MAX_ID_LEN || !id.chars().all(id_char) {
        return Err(WriteError::BadId(id.to_string()));
    }
    Ok(())
}

/// A kind is data, not code: any well-formed name is accepted, so users can
/// add departments and record types without a release. `show.*` is reserved.
pub fn check_kind(kind: &str) -> Result<(), WriteError> {
    check_kind_syntax(kind)?;
    if kind.starts_with(RESERVED_PREFIX) {
        return Err(WriteError::ReservedKind(kind.to_string()));
    }
    Ok(())
}

pub fn check_kind_syntax(kind: &str) -> Result<(), WriteError> {
    let mut chars = kind.chars();
    let ok = kind.len() <= MAX_KIND_LEN
        && chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '.'));
    if ok {
        Ok(())
    } else {
        Err(WriteError::BadKind(kind.to_string()))
    }
}

/// `module:id`, for example `takeoff.route:C001`. The module part is lowercase
/// `a-z0-9_.`; the id part is non-empty and has no whitespace.
pub fn check_source_ref(r: &str) -> Result<(), WriteError> {
    let ok = r.split_once(':').is_some_and(|(m, id)| {
        !m.is_empty()
            && m.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '.'))
            && !id.is_empty()
            && !id.chars().any(char::is_whitespace)
    });
    if ok {
        Ok(())
    } else {
        Err(WriteError::BadSourceRef(r.to_string()))
    }
}

/// What a write is about to replace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Current {
    pub revision: i64,
    pub deleted: bool,
}

/// The revision rule. Conflicts are found by comparing revisions, never
/// timestamps. Returns the revision the write will have.
///
/// * new record: no base, revision 1;
/// * existing record: `base` must equal the current revision, result is +1;
/// * a write over a tombstone with the right base restores the record as a new
///   revision (history keeps the deletion).
pub fn next_revision(current: Option<Current>, base: Option<i64>) -> Result<i64, WriteError> {
    match (current, base) {
        (None, None) => Ok(1),
        (None, Some(b)) => Err(WriteError::NewRecordWithBase(b)),
        (Some(c), Some(b)) if b == c.revision => Ok(c.revision + 1),
        (Some(c), b) => Err(WriteError::StaleBase {
            current: c.revision,
            base: b,
        }),
    }
}

/// The revision a delete will have. A delete is a tombstone revision.
pub fn next_revision_for_delete(
    id: &str,
    current: Option<Current>,
    base: i64,
) -> Result<i64, WriteError> {
    let c = current.ok_or_else(|| WriteError::NotFound(id.to_string()))?;
    if c.deleted {
        return Err(WriteError::AlreadyDeleted(id.to_string()));
    }
    next_revision(Some(c), Some(base))
}

pub fn check_actor(actor: &str) -> Result<(), WriteError> {
    if actor.trim().is_empty() {
        Err(WriteError::BlankActor)
    } else {
        Ok(())
    }
}

/// Where a production stands (Master Show File, general information).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProjectStatus {
    #[default]
    Planning,
    Prep,
    OnSite,
    Wrapped,
    Archived,
}

impl ProjectStatus {
    pub fn code(self) -> &'static str {
        match self {
            ProjectStatus::Planning => "planning",
            ProjectStatus::Prep => "prep",
            ProjectStatus::OnSite => "on_site",
            ProjectStatus::Wrapped => "wrapped",
            ProjectStatus::Archived => "archived",
        }
    }
    pub fn from_code(s: &str) -> Option<Self> {
        Some(match s {
            "planning" => ProjectStatus::Planning,
            "prep" => ProjectStatus::Prep,
            "on_site" => ProjectStatus::OnSite,
            "wrapped" => ProjectStatus::Wrapped,
            "archived" => ProjectStatus::Archived,
            _ => return None,
        })
    }
}
