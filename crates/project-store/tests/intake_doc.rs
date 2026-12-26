//! The intake record and the one-transaction save (migration 44).

use cablepath_project_store::{IntakeDocs, ProjectStore};

fn store(name: &str) -> (std::path::PathBuf, ProjectStore) {
    let dir = std::env::temp_dir().join(format!(
        "cpav-intakedoc-{}-{name}.cablepath",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let s = ProjectStore::create(&dir).unwrap();
    (dir, s)
}

#[test]
fn given_documents_are_replaced_and_the_others_kept() {
    let (dir, mut s) = store("replace");
    s.save_gear(Some(r#"{"a":1}"#)).unwrap();
    s.save_led_project(Some(r#"{"b":1}"#)).unwrap();
    s.save_intake(IntakeDocs {
        gear: Some(r#"{"a":2}"#),
        intake: Some(r#"{"format":1}"#),
        ..Default::default()
    })
    .unwrap();
    drop(s);
    let s = ProjectStore::open(&dir).unwrap();
    assert_eq!(s.load_gear().unwrap().unwrap(), r#"{"a":2}"#);
    assert_eq!(s.load_led_project().unwrap().unwrap(), r#"{"b":1}"#);
    assert_eq!(s.load_rigging().unwrap(), None);
    assert_eq!(s.load_intake().unwrap().unwrap(), r#"{"format":1}"#);
}

#[test]
fn one_refused_document_leaves_every_document_as_it_was() {
    let (_dir, mut s) = store("atomic");
    s.save_gear(Some(r#"{"a":1}"#)).unwrap();
    let e = s.save_intake(IntakeDocs {
        gear: Some(r#"{"a":2}"#),
        intake: Some("not json"),
        ..Default::default()
    });
    assert!(e.is_err());
    assert_eq!(s.load_gear().unwrap().unwrap(), r#"{"a":1}"#);
    assert_eq!(s.load_intake().unwrap(), None);
}
