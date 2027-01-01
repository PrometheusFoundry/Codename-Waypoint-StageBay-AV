//! Serde shapes of the unified show file (ADR-0010). Strings only; the app
//! core maps them from the store records. Timestamps are SQLite's, shown as is.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShowInfoDto {
    pub name: String,
    pub project_number: String,
    pub client: String,
    pub venue: String,
    /// `planning`, `prep`, `on_site`, `wrapped` or `archived`.
    pub status: String,
    /// Filled when read; the revision to send back when updating.
    #[serde(default)]
    pub revision: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepartmentDto {
    pub id: String,
    pub key: String,
    pub name_fr: String,
    pub name_en: String,
    #[serde(default)]
    pub lead: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub modules: Vec<String>,
    #[serde(default)]
    pub revision: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShowRecordDto {
    pub id: String,
    pub kind: String,
    /// `None` = owned by the Master (Technical Director).
    pub owner_dept: Option<String>,
    pub source_ref: Option<String>,
    pub revision: i64,
    /// One JSON object, as text.
    pub payload: String,
    pub deleted: bool,
    pub updated_at: String,
}

/// A record the screen wants to create or change. `base_revision` is `None`
/// for a new record, else the revision the screen last read.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShowRecordWriteDto {
    pub id: String,
    pub kind: String,
    pub owner_dept: Option<String>,
    pub source_ref: Option<String>,
    pub payload: String,
    pub base_revision: Option<i64>,
    #[serde(default)]
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CountDto {
    /// Department id or kind, depending on the list; `None` = Master-owned.
    pub key: Option<String>,
    pub count: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MasterSummaryDto {
    pub live_records: i64,
    pub deleted_records: i64,
    pub by_department: Vec<CountDto>,
    pub by_kind: Vec<CountDto>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeptTemplateDto {
    pub key: String,
    pub name_fr: String,
    pub name_en: String,
    pub modules: Vec<String>,
}

/// Everything the Production screens read, in one call.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShowFileStateDto {
    pub has_master: bool,
    pub info: Option<ShowInfoDto>,
    pub departments: Vec<DepartmentDto>,
    pub records: Vec<ShowRecordDto>,
    pub summary: MasterSummaryDto,
    pub templates: Vec<DeptTemplateDto>,
}

/// One role grant (ADR-0010 phase 8). `scope` is `show`, `department`,
/// `module` or `record`; `dept`, `kind` and `record` are set as the scope needs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrantDto {
    pub id: i64,
    pub person: String,
    /// `technical_director`, `department_head`, `department_member`,
    /// `production_manager` or `viewer`.
    pub role: String,
    /// `allow` or `deny`.
    pub effect: String,
    pub scope: String,
    pub dept: Option<String>,
    pub kind: Option<String>,
    pub record: Option<String>,
    pub created_by: String,
    pub created_at: String,
    pub revoked_by: Option<String>,
    pub revoked_at: Option<String>,
}

/// The permission settings and what `person` may do (for the screens).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionsDto {
    /// No grant exists: nothing is enforced yet.
    pub open: bool,
    pub grants: Vec<GrantDto>,
    /// Always false. The screens show this as a visible note.
    pub cryptographic: bool,
}

/// One department's notice about a change. `status` is `open`,
/// `acknowledged` or `no_impact`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangeNoticeDto {
    pub id: i64,
    pub dept_id: String,
    /// Why this department was flagged: `rule:<id>` and `ref:<record>`.
    pub via: String,
    pub status: String,
    pub ack_by: Option<String>,
    pub ack_note: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangeDto {
    pub id: i64,
    pub record_id: String,
    pub revision: i64,
    pub kind: String,
    pub owner_dept: Option<String>,
    pub whole_record: bool,
    pub changed_fields: Vec<String>,
    pub changed_by: String,
    pub created_at: String,
    pub notices: Vec<ChangeNoticeDto>,
}

/// The change inbox: for one department, or the whole show when `dept` is
/// `None`. A change flags possible impact only; it never says a department
/// has accounted for it. Only an acknowledgement says that.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangeInboxDto {
    pub dept: Option<String>,
    pub open_total: i64,
    pub by_department: Vec<CountDto>,
    pub changes: Vec<ChangeDto>,
}

/// A written report file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportFileDto {
    pub path: String,
    pub size_bytes: u64,
}

/// What an imported department package did. Conflicts are stored for review,
/// never applied.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportReportDto {
    pub department: String,
    pub created: Vec<String>,
    pub fast_forwarded: Vec<String>,
    pub unchanged: usize,
    pub conflicts: usize,
}

/// One file of a production package.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageFileDto {
    pub document: String,
    pub file: String,
    pub bytes: u64,
    pub sha256: String,
}

/// A document the package could not make, with the reason as the exporter said it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageSkipDto {
    pub document: String,
    pub reason: String,
}

/// What `Produce package` wrote. Skipped documents are listed, never filled.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageReportDto {
    pub folder: String,
    pub revision: String,
    pub included: Vec<PackageFileDto>,
    pub skipped: Vec<PackageSkipDto>,
}

/// One line of the project activity timeline (read-only).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivityEventDto {
    pub at: String,
    pub kind: String,
    pub actor: String,
    pub dept: Option<String>,
    pub subject: String,
    pub detail: String,
}

/// Filter of the timeline; every field optional.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivityFilterDto {
    #[serde(default)]
    pub dept: Option<String>,
    #[serde(default)]
    pub actor: Option<String>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub limit: Option<u32>,
}

/// One stored revision of a record.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevisionDto {
    pub revision: i64,
    pub at: String,
    pub actor: String,
    pub note: String,
    pub deleted: bool,
}

/// One field that differs between two revisions. `None` = absent on that side.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldDiffDto {
    pub field: String,
    pub from: Option<String>,
    pub to: Option<String>,
}

/// What restoring a past revision would do, and whether `person` may do it.
/// Nothing is written by asking.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevertPreviewDto {
    pub record_id: String,
    pub current_revision: i64,
    pub target_revision: i64,
    pub new_revision: i64,
    /// "Version 7, restored from version 5".
    pub label: String,
    pub diffs: Vec<FieldDiffDto>,
    /// Departments that may be affected (they get a notice; nothing is assumed).
    pub departments: Vec<String>,
    /// Rule notes and referencing records, as plain lines.
    pub impact_lines: Vec<String>,
    pub allowed: bool,
    /// The refusal, in the app's words, when `allowed` is false.
    pub denied_reason: Option<String>,
}

/// Whether a generated document still matches the project data.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocStateDto {
    /// Document key, for example `documentation`.
    pub document: String,
    /// `never`, `current` or `stale`.
    pub state: String,
    /// Revision letter of the latest generation, when there is one.
    pub revision: Option<String>,
}

/// Who is working on a record right now (advisory; it blocks nothing).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckoutDto {
    pub record_id: String,
    pub person: String,
    pub at: String,
    pub note: String,
}
