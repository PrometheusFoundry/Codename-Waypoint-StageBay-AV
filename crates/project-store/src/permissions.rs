//! Scoped role grants (migration 25, ADR-0010 phase 8).
//!
//! App-enforced only: the person is a typed name and the database is a plain
//! file. See `cablepath_showfile::perm` for the rules and for what this does
//! not protect against.

use crate::{ProjectStore, StoreError};
use cablepath_showfile::perm::{
    Action, Decision, DenyReason, Effect, Grant, Role, Scope, Target, check_grant, decide,
};
use cablepath_showfile::{WriteError, check_actor};
use rusqlite::params;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrantRecord {
    pub id: i64,
    pub grant: Grant,
    pub created_by: String,
    pub created_at: String,
    pub revoked_by: Option<String>,
    pub revoked_at: Option<String>,
}

fn why(d: &DenyReason) -> &'static str {
    match d {
        DenyReason::NoGrant => "no_grant",
        DenyReason::ExplicitDeny => "explicit_deny",
        DenyReason::RoleLacksAction => "role_lacks_action",
    }
}

fn parts(s: &Scope) -> (&'static str, Option<&str>, Option<&str>, Option<&str>) {
    match s {
        Scope::Show => ("show", None, None, None),
        Scope::Department(d) => ("department", Some(d), None, None),
        Scope::Module(d, k) => ("module", Some(d), Some(k), None),
        Scope::Record(r) => ("record", None, None, Some(r)),
    }
}

impl ProjectStore {
    fn grants_where(&self, active_only: bool) -> Result<Vec<GrantRecord>, StoreError> {
        let sql = format!(
            "SELECT id, person, role, effect, scope, scope_dept, scope_kind, scope_record,
                    created_by, created_at, revoked_by, revoked_at
             FROM sf_grant {} ORDER BY id",
            if active_only {
                "WHERE revoked_at IS NULL"
            } else {
                ""
            }
        );
        let mut st = self.conn.prepare(&sql)?;
        let rows = st.query_map([], |r| {
            let scope: String = r.get(4)?;
            let (d, k, rec): (Option<String>, Option<String>, Option<String>) =
                (r.get(5)?, r.get(6)?, r.get(7)?);
            let scope = match scope.as_str() {
                "department" => Scope::Department(d.unwrap_or_default()),
                "module" => Scope::Module(d.unwrap_or_default(), k.unwrap_or_default()),
                "record" => Scope::Record(rec.unwrap_or_default()),
                _ => Scope::Show,
            };
            let role: String = r.get(2)?;
            let effect: String = r.get(3)?;
            Ok(GrantRecord {
                id: r.get(0)?,
                grant: Grant {
                    person: r.get(1)?,
                    // the table CHECK guarantees a known role
                    role: Role::from_code(&role).unwrap_or(Role::Viewer),
                    scope,
                    effect: if effect == "deny" {
                        Effect::Deny
                    } else {
                        Effect::Allow
                    },
                },
                created_by: r.get(8)?,
                created_at: r.get(9)?,
                revoked_by: r.get(10)?,
                revoked_at: r.get(11)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn list_grants(&self, active_only: bool) -> Result<Vec<GrantRecord>, StoreError> {
        self.grants_where(active_only)
    }

    /// True when the show has no active grant: nothing is enforced.
    pub fn permissions_open(&self) -> Result<bool, StoreError> {
        Ok(self.grants_where(true)?.is_empty())
    }

    pub fn can(
        &self,
        person: &str,
        action: Action,
        target: &Target,
    ) -> Result<Decision, StoreError> {
        let grants: Vec<Grant> = self
            .grants_where(true)?
            .into_iter()
            .map(|g| g.grant)
            .collect();
        Ok(decide(&grants, person, action, target))
    }

    /// `Err(NotPermitted)` when `person` may not do `action` on `target`.
    pub fn require(&self, person: &str, action: Action, target: &Target) -> Result<(), StoreError> {
        match self.can(person, action, target)? {
            Decision::Denied(d) => {
                Err(WriteError::NotPermitted(person.to_string(), action.code(), why(&d)).into())
            }
            _ => Ok(()),
        }
    }

    /// Give `g.person` a role over a scope. Needs `Manage` (or an open show).
    /// On an open show the first grant must be a Technical Director allow over
    /// the whole show, so nobody is locked out.
    pub fn add_grant(&mut self, g: &Grant, actor: &str) -> Result<i64, StoreError> {
        check_actor(actor)?;
        check_grant(g).map_err(WriteError::BadGrant)?;
        if let Some(d) = match &g.scope {
            Scope::Department(d) | Scope::Module(d, _) => Some(d),
            _ => None,
        } && self.get_department(d)?.is_none()
        {
            return Err(WriteError::UnknownDepartment(d.clone()).into());
        }
        self.require(actor, Action::Manage, &Target::default())?;
        if self.permissions_open()?
            && !(g.role == Role::TechnicalDirector
                && g.effect == Effect::Allow
                && g.scope == Scope::Show)
        {
            return Err(WriteError::BadGrant(
                "the first grant must make someone Technical Director of the whole show".into(),
            )
            .into());
        }
        let (scope, d, k, r) = parts(&g.scope);
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO sf_grant (person, role, effect, scope, scope_dept, scope_kind, scope_record, created_by)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                g.person.trim(),
                g.role.code(),
                if g.effect == Effect::Deny { "deny" } else { "allow" },
                scope,
                d,
                k,
                r,
                actor.trim()
            ],
        )?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        Ok(id)
    }

    /// End a grant. It stays in the list as revoked. Refused if it would leave
    /// other grants with no Technical Director over the whole show.
    pub fn revoke_grant(&mut self, id: i64, actor: &str) -> Result<(), StoreError> {
        check_actor(actor)?;
        self.require(actor, Action::Manage, &Target::default())?;
        let active = self.grants_where(true)?;
        let Some(target) = active.iter().find(|g| g.id == id) else {
            return Err(WriteError::BadGrant(format!("no active grant #{id}")).into());
        };
        let is_td = |g: &GrantRecord| {
            g.grant.role == Role::TechnicalDirector
                && g.grant.effect == Effect::Allow
                && g.grant.scope == Scope::Show
        };
        let others = active.iter().filter(|g| g.id != id).count();
        let tds_left = active.iter().filter(|g| g.id != id && is_td(g)).count();
        if is_td(target) && others > 0 && tds_left == 0 {
            return Err(WriteError::BadGrant(
                "this is the last Technical Director grant: revoke the others first".into(),
            )
            .into());
        }
        self.conn.execute(
            "UPDATE sf_grant SET revoked_by = ?2, revoked_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
             WHERE id = ?1",
            params![id, actor.trim()],
        )?;
        Ok(())
    }
}
