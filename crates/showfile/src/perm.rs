//! Roles and scoped permissions (ADR-0010 phase 8). Pure: no I/O.
//!
//! # What this is and is not
//! The app refuses actions a person has no grant for. The person is a name
//! the operator types; there is no login, no password and no encryption. Anyone
//! who can open the project folder can read and edit the database directly.
//! This layer prevents mistakes and keeps departments in their lane inside the
//! app. It is **not** a security boundary and must never be described as one.
//!
//! # Rules
//! - A grant gives a person a [`Role`] over a [`Scope`], as `Allow` or `Deny`.
//! - A grant applies to a target when its scope covers it. The **most
//!   specific** level that has any grant for the person decides:
//!   record, then module, then department, then show.
//!   At that level an action is allowed when an allow grant's role includes it
//!   and no deny grant's role includes it. A deny beats an allow at the same
//!   level.
//! - No applicable grant: refused, unless the show has no grants at all.
//!   A show with no grants is open (single operator, nothing configured yet).

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    TechnicalDirector,
    DepartmentHead,
    DepartmentMember,
    ProductionManager,
    Viewer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    Read,
    Write,
    /// Close a change notification for a department.
    Acknowledge,
    /// Departments, dependency rules, packages, grants.
    Manage,
}

impl Role {
    pub const ALL: [Role; 5] = [
        Role::TechnicalDirector,
        Role::DepartmentHead,
        Role::DepartmentMember,
        Role::ProductionManager,
        Role::Viewer,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Role::TechnicalDirector => "technical_director",
            Role::DepartmentHead => "department_head",
            Role::DepartmentMember => "department_member",
            Role::ProductionManager => "production_manager",
            Role::Viewer => "viewer",
        }
    }

    pub fn from_code(s: &str) -> Option<Self> {
        Role::ALL.into_iter().find(|r| r.code() == s)
    }

    pub fn allows(self, a: Action) -> bool {
        use Action::*;
        match self {
            Role::TechnicalDirector => true,
            Role::ProductionManager | Role::DepartmentHead => a != Manage,
            Role::DepartmentMember => matches!(a, Read | Write),
            Role::Viewer => a == Read,
        }
    }
}

impl Action {
    pub fn code(self) -> &'static str {
        match self {
            Action::Read => "read",
            Action::Write => "write",
            Action::Acknowledge => "acknowledge",
            Action::Manage => "manage",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scope {
    Show,
    Department(String),
    /// A record kind inside one department (a "module").
    Module(String, String),
    Record(String),
}

impl Scope {
    fn level(&self) -> u8 {
        match self {
            Scope::Show => 0,
            Scope::Department(_) => 1,
            Scope::Module(..) => 2,
            Scope::Record(_) => 3,
        }
    }

    pub fn covers(&self, t: &Target) -> bool {
        match self {
            Scope::Show => true,
            Scope::Department(d) => t.dept.as_deref() == Some(d),
            Scope::Module(d, k) => t.dept.as_deref() == Some(d) && t.kind.as_deref() == Some(k),
            Scope::Record(id) => t.record.as_deref() == Some(id),
        }
    }
}

/// What an action is aimed at. Unknown parts are `None` (for example a
/// department-level action has no record).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Target {
    pub dept: Option<String>,
    pub kind: Option<String>,
    pub record: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Allow,
    Deny,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grant {
    pub person: String,
    pub role: Role,
    pub scope: Scope,
    pub effect: Effect,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    Allowed,
    /// The show has no grants: nothing is enforced.
    OpenShow,
    Denied(DenyReason),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DenyReason {
    NoGrant,
    /// A deny grant at the deciding level.
    ExplicitDeny,
    /// A grant exists at the deciding level but its role lacks the action.
    RoleLacksAction,
}

impl Decision {
    pub fn is_allowed(&self) -> bool {
        !matches!(self, Decision::Denied(_))
    }
}

/// `grants` are the show's active grants. See the module rules.
pub fn decide(grants: &[Grant], person: &str, action: Action, target: &Target) -> Decision {
    if grants.is_empty() {
        return Decision::OpenShow;
    }
    let mine: Vec<&Grant> = grants
        .iter()
        .filter(|g| g.person == person && g.scope.covers(target))
        .collect();
    let Some(top) = mine.iter().map(|g| g.scope.level()).max() else {
        return Decision::Denied(DenyReason::NoGrant);
    };
    let here: Vec<&&Grant> = mine.iter().filter(|g| g.scope.level() == top).collect();
    if here
        .iter()
        .any(|g| g.effect == Effect::Deny && g.role.allows(action))
    {
        return Decision::Denied(DenyReason::ExplicitDeny);
    }
    if here
        .iter()
        .any(|g| g.effect == Effect::Allow && g.role.allows(action))
    {
        Decision::Allowed
    } else {
        Decision::Denied(DenyReason::RoleLacksAction)
    }
}

/// A grant is well formed: a non-blank person and non-blank scope parts.
pub fn check_grant(g: &Grant) -> Result<(), String> {
    if g.person.trim().is_empty() {
        return Err("person".into());
    }
    let blank = |s: &str| s.trim().is_empty();
    match &g.scope {
        Scope::Show => Ok(()),
        Scope::Department(d) if !blank(d) => Ok(()),
        Scope::Module(d, k) if !blank(d) && !blank(k) => Ok(()),
        Scope::Record(r) if !blank(r) => Ok(()),
        _ => Err("scope".into()),
    }
}
