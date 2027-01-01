//! Project-wide activity timeline (ideas phase 4, slice S3). Read-only: one
//! query over rows the app already writes (record revisions, changes,
//! acknowledgements, grants, conflicts, generated documents). No new table and
//! no copy of any data, so the timeline can never disagree with the records.
//! Newest first. Events the app does not record yet (imports, validation
//! decisions) are simply absent; nothing is inferred.

use crate::{ProjectStore, StoreError};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActivityEvent {
    /// ISO date-time as stored.
    pub at: String,
    /// `revision`, `change`, `acknowledged`, `grant`, `revoke`, `conflict`,
    /// `conflict_resolved`, `document`, `checkout`.
    pub kind: String,
    /// Person who did it; empty when the source row does not name one.
    pub actor: String,
    /// Department involved, if any.
    pub dept: Option<String>,
    /// Record id, document name, person...
    pub subject: String,
    /// Short plain text (revision note, outcome, role...).
    pub detail: String,
}

#[derive(Clone, Debug, Default)]
pub struct ActivityFilter {
    pub dept: Option<String>,
    pub actor: Option<String>,
    pub kind: Option<String>,
    /// Maximum rows; default 200, never more than 2000.
    pub limit: Option<u32>,
}

const EVENTS: &str = "
SELECT at AS at, 'revision' AS kind, actor AS actor, owner_dept AS dept, record_id AS subject,
       CASE WHEN deleted = 1 THEN 'deleted (rev ' || revision || ')'
            WHEN note <> '' THEN note || ' (rev ' || revision || ')'
            ELSE 'rev ' || revision END AS detail
  FROM sf_record_revision
UNION ALL
SELECT created_at, 'change', raised_by, owner_dept, record_id,
       CASE WHEN whole_record = 1 THEN 'whole record' ELSE changed_fields END
  FROM sf_change
UNION ALL
SELECT n.ack_at, 'acknowledged', COALESCE(n.ack_by, ''), n.dept_id, c.record_id,
       n.status || CASE WHEN n.ack_note <> '' THEN ': ' || n.ack_note ELSE '' END
  FROM sf_notification n JOIN sf_change c ON c.id = n.change_id
 WHERE n.ack_at IS NOT NULL
UNION ALL
SELECT created_at, 'grant', created_by, scope_dept, person, effect || ' ' || role || ' on ' || scope
  FROM sf_grant
UNION ALL
SELECT revoked_at, 'revoke', revoked_by, scope_dept, person, role || ' on ' || scope
  FROM sf_grant WHERE revoked_at IS NOT NULL
UNION ALL
SELECT created_at, 'conflict', '', dept_id, record_id, reason FROM sf_conflict
UNION ALL
SELECT resolved_at, 'conflict_resolved', COALESCE(resolved_by, ''), dept_id, record_id, status
  FROM sf_conflict WHERE resolved_at IS NOT NULL
UNION ALL
SELECT at, 'checkout', person, NULL, record_id, action || CASE WHEN note <> '' THEN ': ' || note ELSE '' END FROM sf_checkout_log
UNION ALL
SELECT generated_at, 'document', '', NULL, doc, 'rev ' || revision FROM doc_stamp
";

impl ProjectStore {
    pub fn activity_timeline(&self, f: &ActivityFilter) -> Result<Vec<ActivityEvent>, StoreError> {
        let limit = i64::from(f.limit.unwrap_or(200).clamp(1, 2000));
        let sql = format!(
            "SELECT at, kind, actor, dept, subject, detail FROM ({EVENTS})
             WHERE (?1 IS NULL OR dept = ?1) AND (?2 IS NULL OR actor = ?2) AND (?3 IS NULL OR kind = ?3)
             ORDER BY at DESC, kind, subject LIMIT ?4"
        );
        let mut st = self.conn.prepare(&sql)?;
        let rows = st.query_map(rusqlite::params![f.dept, f.actor, f.kind, limit], |r| {
            Ok(ActivityEvent {
                at: r.get(0)?,
                kind: r.get(1)?,
                actor: r.get(2)?,
                dept: r.get(3)?,
                subject: r.get(4)?,
                detail: r.get(5)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }
}
