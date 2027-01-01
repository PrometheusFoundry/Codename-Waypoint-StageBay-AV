//! Document stamps (migration 49): append-only revision log. Synthetic data only.

use cablepath_project_store::*;

fn store(name: &str) -> ProjectStore {
    let dir = std::env::temp_dir().join(format!(
        "cpav-ds-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    ProjectStore::create(&dir.join("D.cablepath")).unwrap()
}

#[test]
fn same_source_keeps_the_revision_and_changed_source_adds_one() {
    let mut s = store("rev");
    let a = s
        .record_doc_generation("d", "one", "2027-01-01T10:00:00Z", "mm", 0)
        .unwrap();
    assert_eq!(a.revision, 1);
    let again = s
        .record_doc_generation("d", "one", "2027-01-02T10:00:00Z", "mm", 0)
        .unwrap();
    assert_eq!(again, a, "unchanged source: same stamp, nothing new logged");
    let b = s
        .record_doc_generation("d", "two", "2027-01-03T10:00:00Z", "mm", 2)
        .unwrap();
    assert_eq!((b.revision, b.unresolved), (2, 2));
    assert_eq!(s.latest_doc_stamp("d").unwrap().unwrap(), b);
    assert!(s.latest_doc_stamp("other").unwrap().is_none());
}

#[test]
fn stamps_are_append_only() {
    let mut s = store("append");
    s.record_doc_generation("d", "one", "t", "", 0).unwrap();
    assert_eq!(
        s.doc_staleness("d", "one").unwrap(),
        cablepath_showfile::docstamp::DocState::Current { revision: 1 }
    );
    assert_eq!(
        s.doc_staleness("d", "x").unwrap(),
        cablepath_showfile::docstamp::DocState::Stale { revision: 1 }
    );
    assert_eq!(doc_source_hash("one").len(), 64);
}
