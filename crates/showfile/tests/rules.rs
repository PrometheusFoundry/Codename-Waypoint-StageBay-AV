//! Revision, id and kind rules. Pure; no files.
use cablepath_showfile::*;

#[test]
fn ids_kinds_and_references_are_validated() {
    assert!(check_id("led-wall.W1:main_2").is_ok());
    for bad in ["", "a b", "é", &"x".repeat(65)] {
        assert!(
            matches!(check_id(bad), Err(WriteError::BadId(_))),
            "{bad:?}"
        );
    }
    assert!(check_kind("led_wall").is_ok());
    assert!(check_kind("task.rigging").is_ok());
    for bad in ["", "Led", "1wall", "a-b", &"k".repeat(49)] {
        assert!(
            matches!(check_kind(bad), Err(WriteError::BadKind(_))),
            "{bad:?}"
        );
    }
    assert!(matches!(
        check_kind("show.info"),
        Err(WriteError::ReservedKind(_))
    ));
    assert!(
        check_kind_syntax("show.info").is_ok(),
        "syntax alone allows the app's own kind"
    );
    assert!(check_source_ref("takeoff.route:C001").is_ok());
    for bad in ["", "route", ":x", "Route:x", "a:", "a:b c"] {
        assert!(
            matches!(check_source_ref(bad), Err(WriteError::BadSourceRef(_))),
            "{bad:?}"
        );
    }
    assert_eq!(check_actor("  "), Err(WriteError::BlankActor));
}

#[test]
fn revisions_advance_only_from_the_current_one() {
    let cur = |r, d| {
        Some(Current {
            revision: r,
            deleted: d,
        })
    };
    assert_eq!(next_revision(None, None), Ok(1));
    assert_eq!(
        next_revision(None, Some(1)),
        Err(WriteError::NewRecordWithBase(1))
    );
    assert_eq!(next_revision(cur(1, false), Some(1)), Ok(2));
    assert_eq!(
        next_revision(cur(3, false), Some(2)),
        Err(WriteError::StaleBase {
            current: 3,
            base: Some(2)
        }),
        "an old base is a conflict, never a silent overwrite"
    );
    assert_eq!(
        next_revision(cur(3, false), None),
        Err(WriteError::StaleBase {
            current: 3,
            base: None
        }),
        "an existing record cannot be re-created without a base"
    );
    assert_eq!(
        next_revision(cur(4, true), Some(4)),
        Ok(5),
        "restore is a new revision"
    );
}

#[test]
fn delete_is_a_tombstone_revision_and_only_once() {
    let live = Some(Current {
        revision: 2,
        deleted: false,
    });
    let dead = Some(Current {
        revision: 3,
        deleted: true,
    });
    assert_eq!(next_revision_for_delete("a", live, 2), Ok(3));
    assert!(matches!(
        next_revision_for_delete("a", live, 1),
        Err(WriteError::StaleBase { .. })
    ));
    assert_eq!(
        next_revision_for_delete("a", dead, 3),
        Err(WriteError::AlreadyDeleted("a".into()))
    );
    assert_eq!(
        next_revision_for_delete("a", None, 1),
        Err(WriteError::NotFound("a".into()))
    );
}

#[test]
fn status_codes_round_trip() {
    for s in [
        ProjectStatus::Planning,
        ProjectStatus::Prep,
        ProjectStatus::OnSite,
        ProjectStatus::Wrapped,
        ProjectStatus::Archived,
    ] {
        assert_eq!(ProjectStatus::from_code(s.code()), Some(s));
    }
    assert_eq!(ProjectStatus::from_code("x"), None);
}

#[test]
fn department_keys_modules_and_templates() {
    assert!(check_dept_key("staging_rigging").is_ok());
    for bad in ["", "Audio", "1a", "a-b", &"k".repeat(33)] {
        assert!(
            matches!(check_dept_key(bad), Err(WriteError::BadDepartmentKey(_))),
            "{bad:?}"
        );
    }
    assert!(check_modules(&["equipment".into(), "task".into()]).is_ok());
    assert_eq!(
        check_modules(&["task".into(), "task".into()]),
        Err(WriteError::DuplicateModule("task".into()))
    );
    assert!(matches!(
        check_modules(&["Bad".into()]),
        Err(WriteError::BadKind(_))
    ));
    let t = templates();
    assert_eq!(t.len(), 9);
    for tpl in t {
        assert!(check_dept_key(tpl.key).is_ok(), "{}", tpl.key);
        let mods: Vec<String> = tpl.modules.iter().map(|m| m.to_string()).collect();
        assert!(check_modules(&mods).is_ok(), "{}", tpl.key);
        assert!(!tpl.name_fr.is_empty() && !tpl.name_en.is_empty());
    }
    let keys: std::collections::HashSet<_> = t.iter().map(|x| x.key).collect();
    assert_eq!(keys.len(), t.len(), "template keys are unique");
    assert_eq!(template("video").unwrap().name_en, "Video");
    assert!(template("nope").is_none());
}
