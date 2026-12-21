//! Department packages (ADR-0010 phase 3): the unit of exchange between a
//! Master Show File and a department working on another machine.
//!
//! Two kinds share one format:
//! * `Snapshot`: Master to department. Each item carries the record's latest
//!   revision (`base` is `None`).
//! * `Changes`: department to Master. Each item carries the revisions made
//!   since the department's baseline, and `base` names that baseline.
//!
//! The rules here are pure. `classify` decides what a receiver does with one
//! item; it never guesses, and anything that does not line up exactly is a
//! `Conflict` that the receiver stores and a person resolves.

use crate::{
    WriteError, check_dept_key, check_id, check_kind_syntax, check_modules, check_source_ref,
};
use serde::{Deserialize, Serialize};

pub const FORMAT: u32 = 1;
/// Refuse absurd inputs before parsing them.
pub const MAX_ITEMS: usize = 100_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackageKind {
    Snapshot,
    Changes,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PkgDept {
    pub id: String,
    pub key: String,
    pub name_fr: String,
    pub name_en: String,
    pub lead: String,
    pub modules: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PkgRev {
    pub revision: i64,
    pub kind: String,
    pub owner_dept: Option<String>,
    pub source_ref: Option<String>,
    pub payload: String,
    pub deleted: bool,
    pub actor: String,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PkgItem {
    pub id: String,
    /// The revision the sender started from; `None` for a snapshot item or a
    /// record the sender created.
    pub base: Option<i64>,
    /// Consecutive revisions, oldest first (a snapshot has exactly one).
    pub revs: Vec<PkgRev>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Package {
    pub format: u32,
    pub kind: PackageKind,
    pub dept: PkgDept,
    pub created_by: String,
    pub items: Vec<PkgItem>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackageError {
    Json(String),
    Format(u32),
    TooManyItems(usize),
    /// An item failed validation (`id`, reason).
    BadItem(String, String),
    Rule(WriteError),
}

impl std::fmt::Display for PackageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PackageError::Json(e) => write!(f, "package is not valid JSON: {e}"),
            PackageError::Format(v) => write!(f, "package format {v} is not supported"),
            PackageError::TooManyItems(n) => write!(f, "package has too many items ({n})"),
            PackageError::BadItem(id, why) => write!(f, "item {id:?}: {why}"),
            PackageError::Rule(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for PackageError {}

impl From<WriteError> for PackageError {
    fn from(e: WriteError) -> Self {
        PackageError::Rule(e)
    }
}

impl Package {
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("a package always serialises")
    }

    /// Parse and validate. Nothing about the receiving project is checked here.
    pub fn from_json(text: &str) -> Result<Self, PackageError> {
        let p: Package =
            serde_json::from_str(text).map_err(|e| PackageError::Json(e.to_string()))?;
        p.validate()?;
        Ok(p)
    }

    pub fn validate(&self) -> Result<(), PackageError> {
        if self.format != FORMAT {
            return Err(PackageError::Format(self.format));
        }
        if self.items.len() > MAX_ITEMS {
            return Err(PackageError::TooManyItems(self.items.len()));
        }
        check_id(&self.dept.id)?;
        check_dept_key(&self.dept.key)?;
        check_modules(&self.dept.modules)?;
        if self.created_by.trim().is_empty() {
            return Err(WriteError::BlankActor.into());
        }
        let mut seen = std::collections::HashSet::new();
        for it in &self.items {
            check_id(&it.id)?;
            if !seen.insert(&it.id) {
                return Err(PackageError::BadItem(it.id.clone(), "listed twice".into()));
            }
            let bad = |why: &str| PackageError::BadItem(it.id.clone(), why.to_string());
            if it.revs.is_empty() {
                return Err(bad("no revisions"));
            }
            if self.kind == PackageKind::Snapshot && (it.base.is_some() || it.revs.len() != 1) {
                return Err(bad("a snapshot item has no base and exactly one revision"));
            }
            if let Some(b) = it.base
                && it.revs[0].revision != b + 1
            {
                return Err(bad("first revision must follow the base"));
            }
            if it.base.is_none() && self.kind == PackageKind::Changes && it.revs[0].revision != 1 {
                return Err(bad("a new record starts at revision 1"));
            }
            for w in it.revs.windows(2) {
                if w[1].revision != w[0].revision + 1 {
                    return Err(bad("revisions must be consecutive"));
                }
            }
            for r in &it.revs {
                if r.revision < 1 {
                    return Err(bad("revision below 1"));
                }
                check_kind_syntax(&r.kind)?;
                if let Some(s) = &r.source_ref {
                    check_source_ref(s)?;
                }
                if r.actor.trim().is_empty() {
                    return Err(WriteError::BlankActor.into());
                }
                if r.owner_dept.as_deref() != Some(self.dept.id.as_str()) {
                    return Err(bad(
                        "every revision must be owned by the package's department",
                    ));
                }
                if r.kind.starts_with("show.") {
                    return Err(WriteError::ReservedKind(r.kind.clone()).into());
                }
            }
        }
        Ok(())
    }
}

/// What the receiver holds for one record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Local {
    pub revision: i64,
    /// The revision at which this record was last synchronised with the
    /// other side, if ever.
    pub baseline: Option<i64>,
    /// The receiver's history at the item's last revision has exactly the
    /// item's last content (so the item was already applied).
    pub last_matches: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// No such record here: create it, keeping the sender's revision numbers.
    Create,
    /// Append the sender's revisions after the receiver's current one.
    FastForward,
    /// Already applied (or the receiver is ahead with identical content).
    Noop,
    /// Both sides changed, or the sender's base is not what the receiver has.
    /// Nothing is overwritten; the item is stored for a person to resolve.
    Conflict(ConflictReason),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConflictReason {
    /// The sender based its work on a record this side does not have.
    MissingLocally { base: i64 },
    /// The receiver's revision is not the sender's base.
    Diverged { local: i64, base: Option<i64> },
}

impl ConflictReason {
    pub fn code(&self) -> String {
        match self {
            ConflictReason::MissingLocally { base } => format!("missing_locally:{base}"),
            ConflictReason::Diverged { local, base } => {
                format!(
                    "diverged:local={local}:base={}",
                    base.map_or("none".into(), |b| b.to_string())
                )
            }
        }
    }
}

/// Decide what to do with one validated item. Conflicts are found by
/// comparing revisions, never timestamps.
pub fn classify(item: &PkgItem, local: Option<&Local>) -> Action {
    let last = item.revs.last().expect("validated: not empty").revision;
    let Some(l) = local else {
        return match item.base {
            None => Action::Create,
            Some(b) => Action::Conflict(ConflictReason::MissingLocally { base: b }),
        };
    };
    if l.revision >= last && l.last_matches {
        return Action::Noop;
    }
    if item.base == Some(l.revision) {
        return Action::FastForward;
    }
    // Snapshot item: safe to jump when this side has not changed the record
    // since the two sides last agreed.
    if item.base.is_none() && l.baseline == Some(l.revision) && last > l.revision {
        return Action::FastForward;
    }
    Action::Conflict(ConflictReason::Diverged {
        local: l.revision,
        base: item.base,
    })
}

/// One item as JSON, kept with a conflict so both versions survive.
pub fn item_to_json(item: &PkgItem) -> String {
    serde_json::to_string(item).expect("an item always serialises")
}

pub fn item_from_json(text: &str) -> Result<PkgItem, PackageError> {
    serde_json::from_str(text).map_err(|e| PackageError::Json(e.to_string()))
}
