//! Migration 25: scoped role grants (ADR-0010 phase 8). Synthetic data only.

use cablepath_project_store::*;
use cablepath_showfile::WriteError;
use cablepath_showfile::perm::*;

fn store() -> (std::path::PathBuf, ProjectStore) {
    let dir = std::env::temp_dir()
        .join(format!(
            "cpav-perm-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
        .join("p");
    std::fs::create_dir_all(dir.parent().unwrap()).unwrap();
    let mut s = ProjectStore::create(&dir).unwrap();
    let keys: Vec<&str> = cablepath_showfile::templates()
        .iter()
        .map(|t| t.key)
        .collect();
    s.seed_templates(&keys, "td").unwrap();
    (dir, s)
}

fn g(p: &str, role: Role, scope: Scope) -> Grant {
    Grant {
        person: p.into(),
        role,
        scope,
        effect: Effect::Allow,
    }
}

fn t(d: &str, k: &str, r: &str) -> Target {
    Target {
        dept: Some(d.into()),
        kind: Some(k.into()),
        record: Some(r.into()),
    }
}

fn denied(r: Result<(), StoreError>) -> Option<&'static str> {
    match r {
        Err(StoreError::ShowFile(WriteError::NotPermitted(_, _, why))) => Some(why),
        _ => None,
    }
}

#[test]
fn an_unconfigured_show_is_open_and_the_first_grant_must_be_a_director() {
    let (_d, mut s) = store();
    assert!(s.permissions_open().unwrap());
    assert!(
        s.require("anyone", Action::Manage, &Target::default())
            .is_ok()
    );
    // a viewer cannot be the first grant: nobody could manage afterwards
    let e = s
        .add_grant(&g("amy", Role::Viewer, Scope::Show), "amy")
        .unwrap_err();
    assert!(matches!(e, StoreError::ShowFile(WriteError::BadGrant(_))));
    s.add_grant(&g("dee", Role::TechnicalDirector, Scope::Show), "dee")
        .unwrap();
    assert!(!s.permissions_open().unwrap());
    assert_eq!(
        denied(s.require("anyone", Action::Read, &t("dept-audio", "eq", "r1"))),
        Some("no_grant")
    );
}

#[test]
fn only_a_director_manages_grants_and_scopes_decide_what_others_can_do() {
    let (_d, mut s) = store();
    s.add_grant(&g("dee", Role::TechnicalDirector, Scope::Show), "dee")
        .unwrap();
    s.add_grant(
        &g(
            "amy",
            Role::DepartmentHead,
            Scope::Department("dept-audio".into()),
        ),
        "dee",
    )
    .unwrap();
    s.add_grant(&g("vic", Role::Viewer, Scope::Show), "dee")
        .unwrap();
    s.add_grant(
        &g(
            "mo",
            Role::DepartmentMember,
            Scope::Module("dept-video".into(), "cue".into()),
        ),
        "dee",
    )
    .unwrap();

    assert!(
        s.require("amy", Action::Write, &t("dept-audio", "eq", "r1"))
            .is_ok()
    );
    assert!(
        s.require("amy", Action::Acknowledge, &t("dept-audio", "eq", "r1"))
            .is_ok()
    );
    assert_eq!(
        denied(s.require("amy", Action::Write, &t("dept-video", "eq", "r1"))),
        Some("no_grant")
    );
    assert_eq!(
        denied(s.require("amy", Action::Manage, &Target::default())),
        Some("no_grant")
    );
    assert_eq!(
        denied(s.require("vic", Action::Write, &t("dept-video", "eq", "r1"))),
        Some("role_lacks_action")
    );
    assert!(
        s.require("vic", Action::Read, &t("dept-video", "eq", "r1"))
            .is_ok()
    );
    assert!(
        s.require("mo", Action::Write, &t("dept-video", "cue", "c1"))
            .is_ok()
    );
    assert!(
        s.require("mo", Action::Write, &t("dept-video", "wall", "w1"))
            .is_err()
    );

    // a department head cannot hand out grants
    let e = s
        .add_grant(&g("amy", Role::TechnicalDirector, Scope::Show), "amy")
        .unwrap_err();
    assert!(denied(Err(e)).is_some());
    // a record can be narrowed for one person with a deny
    s.add_grant(
        &Grant {
            person: "amy".into(),
            role: Role::DepartmentMember,
            scope: Scope::Record("r9".into()),
            effect: Effect::Deny,
        },
        "dee",
    )
    .unwrap();
    assert_eq!(
        denied(s.require("amy", Action::Write, &t("dept-audio", "eq", "r9"))),
        Some("explicit_deny")
    );
    assert!(
        s.require("amy", Action::Write, &t("dept-audio", "eq", "r1"))
            .is_ok()
    );
}

#[test]
fn unknown_departments_are_refused_in_grants() {
    let (_d, mut s) = store();
    s.add_grant(&g("dee", Role::TechnicalDirector, Scope::Show), "dee")
        .unwrap();
    let e = s
        .add_grant(
            &g(
                "amy",
                Role::DepartmentHead,
                Scope::Department("dept-nope".into()),
            ),
            "dee",
        )
        .unwrap_err();
    assert!(matches!(
        e,
        StoreError::ShowFile(WriteError::UnknownDepartment(_))
    ));
}

#[test]
fn revoking_keeps_the_grant_in_the_list_and_never_locks_the_show() {
    let (_d, mut s) = store();
    let td = s
        .add_grant(&g("dee", Role::TechnicalDirector, Scope::Show), "dee")
        .unwrap();
    let v = s
        .add_grant(&g("vic", Role::Viewer, Scope::Show), "dee")
        .unwrap();
    // the last director cannot be revoked while other grants remain
    let e = s.revoke_grant(td, "dee").unwrap_err();
    assert!(matches!(e, StoreError::ShowFile(WriteError::BadGrant(_))));
    s.revoke_grant(v, "dee").unwrap();
    assert!(
        s.require("vic", Action::Read, &t("dept-audio", "eq", "r1"))
            .is_err()
    );
    let all = s.list_grants(false).unwrap();
    assert_eq!(all.len(), 2);
    assert_eq!(all[1].revoked_by.as_deref(), Some("dee"));
    assert_eq!(s.list_grants(true).unwrap().len(), 1);
    // revoking twice is refused; revoking the only grant opens the show again
    assert!(s.revoke_grant(v, "dee").is_err());
    s.revoke_grant(td, "dee").unwrap();
    assert!(s.permissions_open().unwrap());
}

#[test]
fn the_table_refuses_rewrites_and_deletes() {
    let (dir, mut s) = store();
    s.add_grant(&g("dee", Role::TechnicalDirector, Scope::Show), "dee")
        .unwrap();
    drop(s);
    let conn = rusqlite::Connection::open(dir.join("data").join("project.sqlite")).unwrap();
    for sql in [
        "DELETE FROM sf_grant",
        "UPDATE sf_grant SET role = 'viewer'",
        "UPDATE sf_grant SET person = 'x', revoked_at = 'now', revoked_by = 'x'",
        "UPDATE sf_grant SET revoked_at = NULL, revoked_by = NULL",
        "INSERT INTO sf_grant (person, role, effect, scope, scope_dept, created_by)
         VALUES ('a','viewer','allow','show','dept-audio','x')",
        "INSERT INTO sf_grant (person, role, effect, scope, created_by)
         VALUES ('a','boss','allow','show','x')",
    ] {
        assert!(conn.execute(sql, []).is_err(), "{sql} must be refused");
    }
}
