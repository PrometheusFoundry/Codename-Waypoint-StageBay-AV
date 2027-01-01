//! Activity timeline, revision diff and restore through the app layer, with
//! the permission check before a restore. Synthetic data only.

use cablepath_app_core::ProjectWorkspace;
use cablepath_app_dto::showfile::*;
use std::path::PathBuf;

fn open() -> (PathBuf, ProjectWorkspace) {
    let dir = std::env::temp_dir().join(format!(
        "cpav-hist-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let dir = dir.join("show.cablepath");
    let w = ProjectWorkspace::create(&dir).unwrap();
    (dir, w)
}

fn rec(payload: &str, base: Option<i64>) -> ShowRecordWriteDto {
    ShowRecordWriteDto {
        id: "amp-1".into(),
        kind: "equipment".into(),
        owner_dept: Some("dept-audio".into()),
        payload: payload.into(),
        base_revision: base,
        ..Default::default()
    }
}

fn grant(person: &str, role: &str, scope: &str, dept: Option<&str>) -> GrantDto {
    GrantDto {
        person: person.into(),
        role: role.into(),
        effect: "allow".into(),
        scope: scope.into(),
        dept: dept.map(String::from),
        ..Default::default()
    }
}

fn setup() -> (PathBuf, ProjectWorkspace) {
    let (d, mut w) = open();
    w.sf_create_master(
        &ShowInfoDto {
            name: "Gala".into(),
            status: "planning".into(),
            ..Default::default()
        },
        "dee",
    )
    .unwrap();
    w.sf_seed_templates(&["audio".into(), "video".into()], "dee")
        .unwrap();
    w.sf_put_record(&rec("{\"gain\":1}", None), "dee").unwrap();
    w.sf_put_record(&rec("{\"gain\":2}", Some(1)), "dee")
        .unwrap();
    w.sf_put_record(&rec("{\"gain\":3}", Some(2)), "dee")
        .unwrap();
    (d, w)
}

#[test]
fn revisions_diff_preview_and_restore_append_a_new_revision() {
    let (_d, mut w) = setup();
    let revs = w.sf_record_revisions("dee", "amp-1").unwrap();
    assert_eq!(
        revs.iter().map(|r| r.revision).collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
    let diff = w.sf_diff_revisions("dee", "amp-1", 1, 3).unwrap();
    assert_eq!(diff.len(), 1);
    assert_eq!(diff[0].field, "gain");
    assert_eq!(diff[0].from.as_deref(), Some("1"));
    assert_eq!(diff[0].to.as_deref(), Some("3"));

    let p = w.sf_preview_revert("dee", "amp-1", 1).unwrap();
    assert!(p.allowed && p.denied_reason.is_none());
    assert_eq!((p.current_revision, p.new_revision), (3, 4));
    assert_eq!(p.label, "Version 4, restored from version 1");
    // the preview wrote nothing
    assert_eq!(w.sf_record_revisions("dee", "amp-1").unwrap().len(), 3);

    let n = w.sf_revert_record("amp-1", 1, "dee", "oops").unwrap();
    assert_eq!(n, 4);
    let revs = w.sf_record_revisions("dee", "amp-1").unwrap();
    assert_eq!(revs.len(), 4, "history is never removed");
    assert!(revs[3].note.contains("restored from version 1"));
    assert!(revs[3].note.contains("oops"));
    // the restore shows in the timeline
    let ev = w.sf_activity("dee", &ActivityFilterDto::default()).unwrap();
    assert!(
        ev.iter()
            .any(|e| e.kind == "revision" && e.subject == "amp-1" && e.detail.contains("restored"))
    );
}

#[test]
fn restore_is_refused_and_the_preview_says_so_when_the_person_may_not_write() {
    let (_d, mut w) = setup();
    w.sf_add_grant(&grant("dee", "technical_director", "show", None), "dee")
        .unwrap();
    w.sf_add_grant(&grant("vic", "viewer", "show", None), "dee")
        .unwrap();
    w.sf_add_grant(
        &grant("vera", "department_head", "department", Some("dept-video")),
        "dee",
    )
    .unwrap();

    // a viewer can read and preview, but the preview says no and the restore is refused
    let p = w.sf_preview_revert("vic", "amp-1", 1).unwrap();
    assert!(!p.allowed);
    assert!(p.denied_reason.as_deref().unwrap().contains("vic"));
    let e = w.sf_revert_record("amp-1", 1, "vic", "").unwrap_err();
    assert!(e.to_string().contains("vic"), "{e}");
    assert_eq!(w.sf_record_revisions("dee", "amp-1").unwrap().len(), 3);

    // a head of another department may not restore an audio record either
    assert!(w.sf_revert_record("amp-1", 1, "vera", "").is_err());
    // the technical director may
    assert_eq!(w.sf_revert_record("amp-1", 2, "dee", "").unwrap(), 4);
}

#[test]
fn activity_is_filtered_and_needs_read_on_what_it_shows() {
    let (_d, mut w) = setup();
    w.sf_add_grant(&grant("dee", "technical_director", "show", None), "dee")
        .unwrap();
    w.sf_add_grant(
        &grant("vera", "department_head", "department", Some("dept-video")),
        "dee",
    )
    .unwrap();
    let by_dee = w
        .sf_activity(
            "dee",
            &ActivityFilterDto {
                actor: Some("dee".into()),
                kind: Some("revision".into()),
                ..Default::default()
            },
        )
        .unwrap();
    assert!(by_dee.len() >= 3);
    assert!(
        by_dee
            .iter()
            .all(|e| e.kind == "revision" && e.actor == "dee")
    );
    // vera cannot read the whole show, nor the audio department
    assert!(
        w.sf_activity("vera", &ActivityFilterDto::default())
            .is_err()
    );
    assert!(
        w.sf_activity(
            "vera",
            &ActivityFilterDto {
                dept: Some("dept-audio".into()),
                ..Default::default()
            }
        )
        .is_err()
    );
    assert!(
        w.sf_activity(
            "vera",
            &ActivityFilterDto {
                dept: Some("dept-video".into()),
                ..Default::default()
            }
        )
        .is_ok()
    );
    // and cannot read the history of an audio record
    assert!(w.sf_record_revisions("vera", "amp-1").is_err());
}

#[test]
fn checkouts_are_advisory_need_write_and_taking_over_needs_a_reason() {
    let (_d, mut w) = setup();
    w.sf_add_grant(&grant("dee", "technical_director", "show", None), "dee")
        .unwrap();
    w.sf_add_grant(&grant("vic", "viewer", "show", None), "dee")
        .unwrap();
    assert!(w.sf_checkout_of("dee", "amp-1").unwrap().is_none());
    w.sf_check_out("amp-1", "dee", "patch de la salle").unwrap();
    let c = w.sf_checkout_of("vic", "amp-1").unwrap().unwrap();
    assert_eq!(
        (c.person.as_str(), c.note.as_str()),
        ("dee", "patch de la salle")
    );
    assert_eq!(w.sf_checkouts("vic").unwrap().len(), 1);
    // a viewer cannot claim a record; the holder is named when someone else tries
    assert!(w.sf_check_out("amp-1", "vic", "").is_err());
    w.sf_add_grant(&grant("amy", "technical_director", "show", None), "dee")
        .unwrap();
    let e = w.sf_check_out("amp-1", "amy", "").unwrap_err().to_string();
    assert!(e.contains("dee"), "{e}");
    // only the holder gives it back; others take over with a reason
    assert!(w.sf_check_in("amp-1", "amy").is_err());
    assert!(w.sf_take_over("amp-1", "amy", "  ").is_err());
    w.sf_take_over("amp-1", "amy", "dee est parti").unwrap();
    assert_eq!(
        w.sf_checkout_of("dee", "amp-1").unwrap().unwrap().person,
        "amy"
    );
    w.sf_check_in("amp-1", "amy").unwrap();
    assert!(w.sf_checkouts("dee").unwrap().is_empty());
    // the record was never locked: writes still go through while it was held
    assert!(
        w.sf_put_record(&rec("{\"gain\":9}", Some(3)), "dee")
            .is_ok()
    );
}
