//! Compare and revert one record (ideas phase 4, slice S4).
//!
//! History is append-only. "Revert" never removes or edits a revision: it
//! writes a NEW revision whose payload is a copy of an older one, with the note
//! "restored from version N". Ownership and source reference stay what they are
//! now (handing a record back to an earlier owner is a separate, noted act).
//! A preview shows which fields change and which departments may be affected
//! before anything is written; the revert itself goes through the same write
//! path as any edit (stale-base check, and change notifications on the next
//! sweep).

use crate::deps::Impact;
use crate::showfile::{SfRecord, SfWrite};
use crate::{ProjectStore, StoreError};
use cablepath_showfile::WriteError;
use cablepath_showfile::deps::{changed_fields, field_json};

/// One field that differs between two revisions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldDiff {
    pub field: String,
    /// JSON text of the value, `None` when the field is absent on that side.
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RevertPreview {
    pub record_id: String,
    pub current_revision: i64,
    pub target_revision: i64,
    /// The revision number the revert would create.
    pub new_revision: i64,
    pub diffs: Vec<FieldDiff>,
    pub impact: Impact,
    /// What the user sees: "Version 7, restored from version 5".
    pub label: String,
}

/// "Version 7".
pub fn version_label(revision: i64) -> String {
    format!("Version {revision}")
}

impl ProjectStore {
    fn revision_of(
        &self,
        id: &str,
        revision: i64,
    ) -> Result<crate::showfile::SfRevision, StoreError> {
        self.record_history(id)?
            .into_iter()
            .find(|r| r.revision == revision)
            .ok_or_else(|| WriteError::NotFound(format!("{id} revision {revision}")).into())
    }

    /// Fields that differ between two revisions of one record (sorted by name).
    pub fn diff_revisions(&self, id: &str, a: i64, b: i64) -> Result<Vec<FieldDiff>, StoreError> {
        let (ra, rb) = (self.revision_of(id, a)?, self.revision_of(id, b)?);
        Ok(changed_fields(Some(&ra.payload), Some(&rb.payload))
            .into_iter()
            .map(|f| FieldDiff {
                from: field_json(&ra.payload, &f),
                to: field_json(&rb.payload, &f),
                field: f,
            })
            .collect())
    }

    fn revert_check(
        &self,
        id: &str,
        to_revision: i64,
    ) -> Result<(SfRecord, crate::showfile::SfRevision), StoreError> {
        let cur = self
            .get_record(id)?
            .ok_or_else(|| WriteError::NotFound(id.to_string()))?;
        if cur.kind.starts_with("show.") {
            return Err(WriteError::BadId(id.to_string()).into());
        }
        let target = self.revision_of(id, to_revision)?;
        if target.deleted {
            return Err(WriteError::NotFound(format!(
                "{id} revision {to_revision} is a deletion, not a state to restore"
            ))
            .into());
        }
        if to_revision == cur.revision && !cur.deleted {
            return Err(
                WriteError::NotFound(format!("{id} is already at revision {to_revision}")).into(),
            );
        }
        Ok((cur, target))
    }

    /// What reverting `id` to `to_revision` would change and who may be
    /// affected. Writes nothing.
    pub fn preview_revert(&self, id: &str, to_revision: i64) -> Result<RevertPreview, StoreError> {
        let (cur, target) = self.revert_check(id, to_revision)?;
        let fields = if cur.deleted {
            Vec::new()
        } else {
            changed_fields(Some(&cur.payload), Some(&target.payload))
        };
        let new_revision = cur.revision + 1;
        let impact = self.impact_from(
            id,
            new_revision,
            cur.owner_dept.clone(),
            &cur.kind,
            cur.deleted,
            fields.clone(),
        )?;
        let diffs = fields
            .iter()
            .map(|f| FieldDiff {
                field: f.clone(),
                from: field_json(&cur.payload, f),
                to: field_json(&target.payload, f),
            })
            .collect();
        Ok(RevertPreview {
            record_id: id.to_string(),
            current_revision: cur.revision,
            target_revision: to_revision,
            new_revision,
            diffs,
            impact,
            label: format!(
                "{}, restored from {}",
                version_label(new_revision),
                version_label(to_revision).to_lowercase()
            ),
        })
    }

    /// Append a new revision that restores the payload of `to_revision`.
    /// Returns the new revision number. Nothing is deleted.
    pub fn revert_record(
        &mut self,
        id: &str,
        to_revision: i64,
        actor: &str,
        note: &str,
    ) -> Result<i64, StoreError> {
        let (cur, target) = self.revert_check(id, to_revision)?;
        let mut text = format!("restored from version {to_revision}");
        if !note.trim().is_empty() {
            text.push_str(": ");
            text.push_str(note.trim());
        }
        self.put_record(&SfWrite {
            id,
            kind: &cur.kind,
            owner_dept: cur.owner_dept.as_deref(),
            source_ref: cur.source_ref.as_deref(),
            payload: &target.payload,
            base_revision: Some(cur.revision),
            actor,
            note: &text,
        })
    }
}
