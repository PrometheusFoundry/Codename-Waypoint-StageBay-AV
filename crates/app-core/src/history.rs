//! Screens' read and write of show-file history: the activity timeline,
//! the revisions of one record, the diff between two, and restoring a past
//! revision as a new one. Thin layer over `project-store` (activity.rs,
//! revisions.rs): the only logic here is the permission check, which the
//! store does not do.
//!
//! Rights are enforced by the application, not by cryptography.

use crate::AppError;
use crate::workspace::ProjectWorkspace;
use cablepath_app_dto::showfile::*;
use cablepath_project_store::{ActivityFilter, StoreError};
use cablepath_showfile::perm::{Action, Target};

fn err(e: StoreError) -> AppError {
    AppError::Store(e.to_string())
}

impl ProjectWorkspace {
    /// Newest-first timeline. `person` needs Read on the filtered department,
    /// or on the whole show when no department is asked for; events that
    /// belong to no department are then part of that whole-show view.
    pub fn sf_activity(
        &self,
        person: &str,
        f: &ActivityFilterDto,
    ) -> Result<Vec<ActivityEventDto>, AppError> {
        self.sf_need_read(
            person,
            &Target {
                dept: f.dept.clone(),
                ..Default::default()
            },
        )?;
        let rows = self
            .store_ref()
            .activity_timeline(&ActivityFilter {
                dept: f.dept.clone(),
                actor: f.actor.clone(),
                kind: f.kind.clone(),
                limit: f.limit,
            })
            .map_err(err)?;
        Ok(rows
            .into_iter()
            .map(|e| ActivityEventDto {
                at: e.at,
                kind: e.kind,
                actor: e.actor,
                dept: e.dept,
                subject: e.subject,
                detail: e.detail,
            })
            .collect())
    }

    /// Every revision of a record, oldest first (tombstones included).
    pub fn sf_record_revisions(
        &self,
        person: &str,
        id: &str,
    ) -> Result<Vec<RevisionDto>, AppError> {
        self.sf_need_record_read(person, id)?;
        Ok(self
            .store_ref()
            .record_history(id)
            .map_err(err)?
            .into_iter()
            .map(|r| RevisionDto {
                revision: r.revision,
                at: r.at,
                actor: r.actor,
                note: r.note,
                deleted: r.deleted,
            })
            .collect())
    }

    /// Fields that differ between two revisions of a record.
    pub fn sf_diff_revisions(
        &self,
        person: &str,
        id: &str,
        a: i64,
        b: i64,
    ) -> Result<Vec<FieldDiffDto>, AppError> {
        self.sf_need_record_read(person, id)?;
        Ok(self
            .store_ref()
            .diff_revisions(id, a, b)
            .map_err(err)?
            .into_iter()
            .map(|d| FieldDiffDto {
                field: d.field,
                from: d.from,
                to: d.to,
            })
            .collect())
    }

    /// What restoring `to_revision` would change and who it may affect, plus
    /// whether `person` may do it. Writes nothing.
    pub fn sf_preview_revert(
        &self,
        person: &str,
        id: &str,
        to_revision: i64,
    ) -> Result<RevertPreviewDto, AppError> {
        self.sf_need_record_read(person, id)?;
        let p = self
            .store_ref()
            .preview_revert(id, to_revision)
            .map_err(err)?;
        let denied = self.sf_revert_denied(person, id);
        let mut lines: Vec<String> = p
            .impact
            .rules
            .iter()
            .map(|r| {
                if r.note.is_empty() {
                    format!("{} ({})", r.rule_id, r.to_dept)
                } else {
                    format!("{} ({}): {}", r.rule_id, r.to_dept, r.note)
                }
            })
            .collect();
        lines.extend(p.impact.referencing.iter().map(|r| {
            format!(
                "{} ({}, {})",
                r.from_record,
                r.from_dept.as_deref().unwrap_or("-"),
                r.role
            )
        }));
        Ok(RevertPreviewDto {
            record_id: p.record_id,
            current_revision: p.current_revision,
            target_revision: p.target_revision,
            new_revision: p.new_revision,
            label: p.label,
            diffs: p
                .diffs
                .into_iter()
                .map(|d| FieldDiffDto {
                    field: d.field,
                    from: d.from,
                    to: d.to,
                })
                .collect(),
            departments: p.impact.departments,
            impact_lines: lines,
            allowed: denied.is_none(),
            denied_reason: denied,
        })
    }

    /// Restore `to_revision` as a new revision; nothing is deleted. `person`
    /// needs Write on the record (checked against its owner and kind), like
    /// any other edit. Affected departments are noticed through the change
    /// sweep, exactly as for a normal write.
    pub fn sf_revert_record(
        &mut self,
        id: &str,
        to_revision: i64,
        person: &str,
        note: &str,
    ) -> Result<i64, AppError> {
        if let Some(why) = self.sf_revert_denied(person, id) {
            return Err(AppError::Store(why));
        }
        let rev = self
            .store_mut()
            .revert_record(id, to_revision, person, note)
            .map_err(err)?;
        self.sf_sweep(person)?;
        Ok(rev)
    }

    /// `Some(reason)` when `person` may not write the record as it stands.
    fn sf_revert_denied(&self, person: &str, id: &str) -> Option<String> {
        match self.store_ref().get_record(id) {
            Ok(Some(cur)) => self
                .sf_need_write(person, id, &cur.kind, cur.owner_dept.as_deref())
                .err()
                .map(|e| e.to_string()),
            Ok(None) => Some(format!("enregistrement inconnu : {id}")),
            Err(e) => Some(e.to_string()),
        }
    }

    /// Who holds a record, if anyone (needs Read on the record).
    pub fn sf_checkout_of(
        &self,
        person: &str,
        id: &str,
    ) -> Result<Option<CheckoutDto>, AppError> {
        self.sf_need_record_read(person, id)?;
        Ok(self
            .store_ref()
            .checkout_of(id)
            .map_err(err)?
            .map(checkout_dto))
    }

    /// Everything checked out now; records `person` may not read are left out.
    pub fn sf_checkouts(&self, person: &str) -> Result<Vec<CheckoutDto>, AppError> {
        let all = self.store_ref().list_checkouts().map_err(err)?;
        Ok(all
            .into_iter()
            .filter(|c| self.sf_need_record_read(person, &c.record_id).is_ok())
            .map(checkout_dto)
            .collect())
    }

    /// Note that `person` is working on a record. Needs Write on it. Advisory:
    /// it blocks no one, it tells them to ask first.
    pub fn sf_check_out(&mut self, id: &str, person: &str, note: &str) -> Result<(), AppError> {
        self.sf_need_record_write(person, id)?;
        self.store_mut().check_out(id, person, note).map_err(err)
    }

    /// Give a record back. Only the holder can.
    pub fn sf_check_in(&mut self, id: &str, person: &str) -> Result<(), AppError> {
        self.sf_need_record_write(person, id)?;
        self.store_mut().check_in(id, person).map_err(err)
    }

    /// Take a record from its holder; a reason is required and logged.
    pub fn sf_take_over(&mut self, id: &str, person: &str, reason: &str) -> Result<(), AppError> {
        self.sf_need_record_write(person, id)?;
        self.store_mut().take_over(id, person, reason).map_err(err)
    }

    fn sf_need_record_write(&self, person: &str, id: &str) -> Result<(), AppError> {
        match self.store_ref().get_record(id).map_err(err)? {
            Some(cur) => self.sf_need_write(person, id, &cur.kind, cur.owner_dept.as_deref()),
            None => Err(AppError::Store(format!("enregistrement inconnu : {id}"))),
        }
    }

    fn sf_need_read(&self, person: &str, t: &Target) -> Result<(), AppError> {
        self.store_ref()
            .require(person, Action::Read, t)
            .map_err(err)
    }

    fn sf_need_record_read(&self, person: &str, id: &str) -> Result<(), AppError> {
        let t = match self.store_ref().get_record(id).map_err(err)? {
            Some(cur) => Target {
                dept: cur.owner_dept,
                kind: Some(cur.kind),
                record: Some(id.to_string()),
            },
            None => Target {
                record: Some(id.to_string()),
                ..Default::default()
            },
        };
        self.sf_need_read(person, &t)
    }
}

fn checkout_dto(c: cablepath_project_store::Checkout) -> CheckoutDto {
    CheckoutDto {
        record_id: c.record_id,
        person: c.person,
        at: c.at,
        note: c.note,
    }
}
