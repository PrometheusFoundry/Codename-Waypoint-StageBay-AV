use cablepath_showfile::perm::*;

fn g(p: &str, role: Role, scope: Scope, effect: Effect) -> Grant {
    Grant {
        person: p.into(),
        role,
        scope,
        effect,
    }
}
fn t(d: &str, k: &str, r: &str) -> Target {
    Target {
        dept: Some(d.into()),
        kind: Some(k.into()),
        record: Some(r.into()),
    }
}

#[test]
fn a_show_without_grants_is_open_and_with_grants_is_closed() {
    assert_eq!(
        decide(&[], "x", Action::Manage, &t("a", "k", "r")),
        Decision::OpenShow
    );
    let gs = [g("amy", Role::Viewer, Scope::Show, Effect::Allow)];
    assert_eq!(
        decide(&gs, "bob", Action::Read, &t("a", "k", "r")),
        Decision::Denied(DenyReason::NoGrant)
    );
}

#[test]
fn roles_have_the_documented_actions() {
    use Action::*;
    let table = [
        (Role::TechnicalDirector, [true, true, true, true]),
        (Role::ProductionManager, [true, true, true, false]),
        (Role::DepartmentHead, [true, true, true, false]),
        (Role::DepartmentMember, [true, true, false, false]),
        (Role::Viewer, [true, false, false, false]),
    ];
    for (r, want) in table {
        let got = [Read, Write, Acknowledge, Manage].map(|a| r.allows(a));
        assert_eq!(got, want, "{r:?}");
        assert_eq!(Role::from_code(r.code()), Some(r));
    }
}

#[test]
fn scopes_cover_the_right_targets() {
    let gs = [g(
        "amy",
        Role::DepartmentHead,
        Scope::Department("audio".into()),
        Effect::Allow,
    )];
    assert!(decide(&gs, "amy", Action::Write, &t("audio", "eq", "r1")).is_allowed());
    assert!(!decide(&gs, "amy", Action::Write, &t("video", "eq", "r1")).is_allowed());
    // a target with no department is not covered by a department scope
    assert!(!decide(&gs, "amy", Action::Read, &Target::default()).is_allowed());
}

#[test]
fn the_most_specific_level_decides_so_a_record_can_be_narrowed_or_widened() {
    // head of audio, but one record is read-only for her
    let narrowed = [
        g(
            "amy",
            Role::DepartmentHead,
            Scope::Department("audio".into()),
            Effect::Allow,
        ),
        g(
            "amy",
            Role::Viewer,
            Scope::Record("r9".into()),
            Effect::Allow,
        ),
    ];
    assert!(decide(&narrowed, "amy", Action::Write, &t("audio", "eq", "r1")).is_allowed());
    assert_eq!(
        decide(&narrowed, "amy", Action::Write, &t("audio", "eq", "r9")),
        Decision::Denied(DenyReason::RoleLacksAction)
    );
    assert!(decide(&narrowed, "amy", Action::Read, &t("audio", "eq", "r9")).is_allowed());
    // viewer on the show, but may edit one module of lighting
    let widened = [
        g("bo", Role::Viewer, Scope::Show, Effect::Allow),
        g(
            "bo",
            Role::DepartmentMember,
            Scope::Module("lighting".into(), "cue".into()),
            Effect::Allow,
        ),
    ];
    assert!(decide(&widened, "bo", Action::Write, &t("lighting", "cue", "c1")).is_allowed());
    assert!(
        !decide(
            &widened,
            "bo",
            Action::Write,
            &t("lighting", "fixture", "f1")
        )
        .is_allowed()
    );
}

#[test]
fn deny_beats_allow_at_the_same_level_and_only_for_the_actions_it_names() {
    let gs = [
        g(
            "cy",
            Role::DepartmentHead,
            Scope::Department("power".into()),
            Effect::Allow,
        ),
        g(
            "cy",
            Role::DepartmentMember,
            Scope::Department("power".into()),
            Effect::Deny,
        ),
    ];
    // member role includes read and write: both denied; acknowledge is not
    assert_eq!(
        decide(&gs, "cy", Action::Write, &t("power", "k", "r")),
        Decision::Denied(DenyReason::ExplicitDeny)
    );
    assert!(decide(&gs, "cy", Action::Acknowledge, &t("power", "k", "r")).is_allowed());
}

#[test]
fn grants_are_checked_for_blank_parts() {
    assert!(check_grant(&g(" ", Role::Viewer, Scope::Show, Effect::Allow)).is_err());
    assert!(
        check_grant(&g(
            "a",
            Role::Viewer,
            Scope::Module("d".into(), "".into()),
            Effect::Allow
        ))
        .is_err()
    );
    assert!(check_grant(&g("a", Role::Viewer, Scope::Show, Effect::Allow)).is_ok());
}
