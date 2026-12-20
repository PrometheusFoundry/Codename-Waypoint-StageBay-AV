//! Package validation and the sync decision rule. Pure; no files.
use cablepath_showfile::package::*;

fn rev(n: i64, payload: &str) -> PkgRev {
    PkgRev {
        revision: n,
        kind: "led_wall".into(),
        owner_dept: Some("d-video".into()),
        source_ref: None,
        payload: payload.into(),
        deleted: false,
        actor: "video-head".into(),
        note: String::new(),
    }
}

fn item(id: &str, base: Option<i64>, revs: Vec<PkgRev>) -> PkgItem {
    PkgItem {
        id: id.into(),
        base,
        revs,
    }
}

fn pkg(kind: PackageKind, items: Vec<PkgItem>) -> Package {
    Package {
        format: FORMAT,
        kind,
        dept: PkgDept {
            id: "d-video".into(),
            key: "video".into(),
            name_fr: "Vidéo".into(),
            name_en: "Video".into(),
            lead: String::new(),
            modules: vec!["led_wall".into()],
        },
        created_by: "td".into(),
        items,
    }
}

#[test]
fn json_round_trip_and_validation() {
    let p = pkg(
        PackageKind::Changes,
        vec![item("w1", Some(2), vec![rev(3, "{}"), rev(4, "{\"a\":1}")])],
    );
    assert_eq!(Package::from_json(&p.to_json()).unwrap(), p);
    assert!(matches!(
        Package::from_json("nope"),
        Err(PackageError::Json(_))
    ));
    let mut bad = p.clone();
    bad.format = 9;
    assert_eq!(bad.validate(), Err(PackageError::Format(9)));
    let cases: Vec<(&str, Package)> = vec![
        (
            "no revisions",
            pkg(PackageKind::Changes, vec![item("a", None, vec![])]),
        ),
        (
            "gap",
            pkg(
                PackageKind::Changes,
                vec![item("a", Some(1), vec![rev(2, "{}"), rev(4, "{}")])],
            ),
        ),
        (
            "not after base",
            pkg(
                PackageKind::Changes,
                vec![item("a", Some(1), vec![rev(5, "{}")])],
            ),
        ),
        (
            "new not at 1",
            pkg(
                PackageKind::Changes,
                vec![item("a", None, vec![rev(3, "{}")])],
            ),
        ),
        (
            "snapshot with base",
            pkg(
                PackageKind::Snapshot,
                vec![item("a", Some(1), vec![rev(2, "{}")])],
            ),
        ),
        (
            "snapshot two revs",
            pkg(
                PackageKind::Snapshot,
                vec![item("a", None, vec![rev(1, "{}"), rev(2, "{}")])],
            ),
        ),
        (
            "dup",
            pkg(
                PackageKind::Snapshot,
                vec![
                    item("a", None, vec![rev(1, "{}")]),
                    item("a", None, vec![rev(1, "{}")]),
                ],
            ),
        ),
    ];
    for (name, c) in cases {
        assert!(c.validate().is_err(), "{name}");
    }
    // ownership: a revision owned by someone else is invalid
    let mut foreign = rev(1, "{}");
    foreign.owner_dept = Some("d-audio".into());
    assert!(
        pkg(PackageKind::Changes, vec![item("a", None, vec![foreign])])
            .validate()
            .is_err()
    );
    let mut unowned = rev(1, "{}");
    unowned.owner_dept = None;
    assert!(
        pkg(PackageKind::Changes, vec![item("a", None, vec![unowned])])
            .validate()
            .is_err()
    );
    let mut reserved = rev(1, "{}");
    reserved.kind = "show.info".into();
    assert!(
        pkg(PackageKind::Changes, vec![item("a", None, vec![reserved])])
            .validate()
            .is_err()
    );
}

fn local(rev: i64, baseline: Option<i64>, matches: bool) -> Local {
    Local {
        revision: rev,
        baseline,
        last_matches: matches,
    }
}

#[test]
fn classification_never_guesses() {
    let changes = item("w1", Some(2), vec![rev(3, "{}"), rev(4, "{}")]);
    // master still at the department's base: fast-forward
    assert_eq!(
        classify(&changes, Some(&local(2, None, false))),
        Action::FastForward
    );
    // master moved on: conflict, nothing overwritten
    assert_eq!(
        classify(&changes, Some(&local(3, None, false))),
        Action::Conflict(ConflictReason::Diverged {
            local: 3,
            base: Some(2)
        })
    );
    // already applied: harmless to import twice
    assert_eq!(
        classify(&changes, Some(&local(4, None, true))),
        Action::Noop
    );
    // same revision number but different content is a conflict, not a noop
    assert!(matches!(
        classify(&changes, Some(&local(4, None, false))),
        Action::Conflict(_)
    ));
    // sender based its work on a record this side lacks
    assert_eq!(
        classify(&changes, None),
        Action::Conflict(ConflictReason::MissingLocally { base: 2 })
    );
    // new record
    let new = item("n1", None, vec![rev(1, "{}")]);
    assert_eq!(classify(&new, None), Action::Create);
    // a record the sender created that already exists here is a conflict
    assert!(matches!(
        classify(&new, Some(&local(1, None, false))),
        Action::Conflict(_)
    ));
}

#[test]
fn snapshots_refresh_only_untouched_records() {
    let snap = item("w1", None, vec![rev(5, "{}")]);
    assert_eq!(classify(&snap, None), Action::Create);
    // department has not edited since it last synchronised at 3: jump to 5
    assert_eq!(
        classify(&snap, Some(&local(3, Some(3), false))),
        Action::FastForward
    );
    // department edited (rev 4 after baseline 3) while master moved to 5: conflict
    assert!(matches!(
        classify(&snap, Some(&local(4, Some(3), false))),
        Action::Conflict(_)
    ));
    // same content already here
    assert_eq!(
        classify(&snap, Some(&local(5, Some(5), true))),
        Action::Noop
    );
    // never synchronised and different: conflict
    assert!(matches!(
        classify(&snap, Some(&local(2, None, false))),
        Action::Conflict(_)
    ));
    assert_eq!(
        ConflictReason::Diverged {
            local: 4,
            base: None
        }
        .code(),
        "diverged:local=4:base=none"
    );
}
