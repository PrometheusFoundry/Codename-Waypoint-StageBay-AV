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
