//! M1.3 source registration: SHA-256 of originals, copy/link policy,
//! originals never modified. Synthetic files in temp folders only.

use cablepath_project_store::{
    LATEST_SCHEMA_VERSION, ProjectStore, SourceCheck, SourcePolicy, StoreError, sha256_file,
};
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

const CONTENT: &[u8] = b"SYNTHETIC SOURCE FILE\nnot client data\n";
/// `printf 'SYNTHETIC SOURCE FILE\nnot client data\n' | sha256sum`
const CONTENT_SHA: &str = "2ea8d882a9eeb7b876caf6c31e80a7097ca442bf9be4e3b838dd218152aed092";
const EMPTY_SHA: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

struct Tmp(PathBuf);

impl Tmp {
    fn new() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!(
            "cablepath-sources-test-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("inbox")).unwrap();
        Tmp(root)
    }
    fn project(&self) -> PathBuf {
        self.0.join("demo.cablepath")
    }
    fn original(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let p = self.0.join("inbox").join(name);
        std::fs::write(&p, bytes).unwrap();
        p
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn snapshot(p: &Path) -> (Vec<u8>, std::time::SystemTime, bool) {
    let meta = std::fs::metadata(p).unwrap();
    (
        std::fs::read(p).unwrap(),
        meta.modified().unwrap(),
        meta.permissions().readonly(),
    )
}

#[test]
fn sha256_matches_the_reference_tool() {
    let tmp = Tmp::new();
    assert_eq!(
        sha256_file(&tmp.original("a.dxf", CONTENT)).unwrap(),
        CONTENT_SHA
    );
    assert_eq!(
        sha256_file(&tmp.original("empty.csv", b"")).unwrap(),
        EMPTY_SHA
    );
}

#[test]
fn copy_policy_stores_an_identical_copy_and_leaves_the_original_untouched() {
    let tmp = Tmp::new();
    let original = tmp.original("Salle 517 plan.DXF", CONTENT);
    let before = snapshot(&original);
    let mut store = ProjectStore::create(&tmp.project()).unwrap();

    let reg = store
        .register_source(&original, SourcePolicy::Copy)
        .unwrap();
    assert!(reg.newly_registered);
    let s = &reg.source;
    assert_eq!(s.sha256, CONTENT_SHA);
    assert_eq!(s.id, format!("SRC-{}", &CONTENT_SHA[..12]));
    assert_eq!(s.original_name, "Salle 517 plan.DXF");
    assert_eq!(s.original_path, original);
    assert_eq!(s.policy, SourcePolicy::Copy);
    assert_eq!(s.size_bytes, CONTENT.len() as u64);
    assert_eq!(s.media_type, "image/vnd.dxf");
    assert!(!s.registered_at.is_empty());

    let rel = s.stored_path.clone().expect("a copy has a stored path");
    assert!(rel.is_relative());
    assert!(rel.starts_with(Path::new("sources").join("originals")));
    let copy = tmp.project().join(&rel);
    assert_eq!(std::fs::read(&copy).unwrap(), CONTENT);
    assert!(
        std::fs::metadata(&copy).unwrap().permissions().readonly(),
        "the stored copy is read-only"
    );

    // The original is byte-for-byte, timestamp and permission unchanged.
    assert_eq!(snapshot(&original), before);
    assert_eq!(store.verify_source(&s.id).unwrap(), SourceCheck::Matches);
}

#[test]
fn link_policy_records_the_path_and_detects_later_changes() {
    let tmp = Tmp::new();
    let original = tmp.original("pull-sheet.csv", CONTENT);
    let mut store = ProjectStore::create(&tmp.project()).unwrap();

    let s = store
        .register_source(&original, SourcePolicy::Link)
        .unwrap()
        .source;
    assert_eq!(s.policy, SourcePolicy::Link);
    assert_eq!(s.stored_path, None);
    assert_eq!(s.media_type, "text/csv");
    assert!(!tmp.project().join("sources").exists(), "nothing is copied");
    assert_eq!(store.verify_source(&s.id).unwrap(), SourceCheck::Matches);

    // Someone edits the linked file outside the app: reported, not hidden.
    std::fs::write(&original, b"edited").unwrap();
    match store.verify_source(&s.id).unwrap() {
        SourceCheck::Changed { found_sha256 } => assert_ne!(found_sha256, CONTENT_SHA),
        other => panic!("expected Changed, got {other:?}"),
    }
    std::fs::remove_file(&original).unwrap();
    assert_eq!(store.verify_source(&s.id).unwrap(), SourceCheck::Missing);
    // The record itself still holds the registered fingerprint.
    assert_eq!(store.sources().unwrap()[0].sha256, CONTENT_SHA);
}

#[test]
fn a_tampered_stored_copy_is_reported() {
    let tmp = Tmp::new();
    let original = tmp.original("a.pdf", CONTENT);
    let mut store = ProjectStore::create(&tmp.project()).unwrap();
    let s = store
        .register_source(&original, SourcePolicy::Copy)
        .unwrap()
        .source;
    let copy = tmp.project().join(s.stored_path.unwrap());
    let mut perms = std::fs::metadata(&copy).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    perms.set_readonly(false);
    std::fs::set_permissions(&copy, perms).unwrap();
    std::fs::write(&copy, b"tampered").unwrap();
    assert!(matches!(
        store.verify_source(&s.id).unwrap(),
        SourceCheck::Changed { .. }
    ));
}

#[test]
fn the_same_bytes_register_once() {
    let tmp = Tmp::new();
    let a = tmp.original("a.dxf", CONTENT);
    let b = tmp.original("copy of a.dxf", CONTENT);
    let mut store = ProjectStore::create(&tmp.project()).unwrap();
    let first = store.register_source(&a, SourcePolicy::Copy).unwrap();
    let again = store.register_source(&b, SourcePolicy::Copy).unwrap();
    assert!(first.newly_registered && !again.newly_registered);
    assert_eq!(again.source, first.source, "the first record is returned");
    assert_eq!(store.sources().unwrap().len(), 1);
    let copies = std::fs::read_dir(tmp.project().join("sources").join("originals"))
        .unwrap()
        .count();
    assert_eq!(copies, 1);
}

#[test]
fn bad_sources_are_refused_and_nothing_is_written() {
    let tmp = Tmp::new();
    let mut store = ProjectStore::create(&tmp.project()).unwrap();
    let missing = tmp.0.join("inbox").join("nope.dxf");
    let dir = tmp.0.join("inbox");
    for (path, policy) in [
        (missing.as_path(), SourcePolicy::Copy),
        (dir.as_path(), SourcePolicy::Link),
    ] {
        assert!(matches!(
            store.register_source(path, policy),
            Err(StoreError::SourceNotAFile(_))
        ));
    }
    assert!(matches!(
        store.register_source(Path::new("relative.dxf"), SourcePolicy::Link),
        Err(StoreError::SourceNotAbsolute(_))
    ));
    // A file inside the project folder is not an original.
    let inside = tmp.project().join("data").join("project.sqlite");
    assert!(matches!(
        store.register_source(&inside, SourcePolicy::Copy),
        Err(StoreError::SourceInsideProject(_))
    ));
    assert!(store.sources().unwrap().is_empty());
    assert!(!tmp.project().join("sources").exists());
}

#[test]
fn unknown_source_id_is_an_error() {
    let tmp = Tmp::new();
    let store = ProjectStore::create(&tmp.project()).unwrap();
    assert!(matches!(
        store.verify_source("SRC-000000000000"),
        Err(StoreError::UnknownSource(_))
    ));
}

#[test]
fn sources_survive_reopen_in_registration_order() {
    let tmp = Tmp::new();
    let a = tmp.original("b-second-name.xlsx", b"one");
    let b = tmp.original("a-first-name.dwg", b"two");
    {
        let mut store = ProjectStore::create(&tmp.project()).unwrap();
        store.register_source(&a, SourcePolicy::Copy).unwrap();
        store.register_source(&b, SourcePolicy::Link).unwrap();
    }
    let store = ProjectStore::open(&tmp.project()).unwrap();
    let names: Vec<_> = store
        .sources()
        .unwrap()
        .into_iter()
        .map(|s| (s.original_name, s.policy, s.media_type))
        .collect();
    assert_eq!(
        names,
        [
            (
                "b-second-name.xlsx".to_string(),
                SourcePolicy::Copy,
                "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet".to_string()
            ),
            (
                "a-first-name.dwg".to_string(),
                SourcePolicy::Link,
                "image/vnd.dwg".to_string()
            ),
        ]
    );
}

#[test]
fn source_records_are_append_only_in_the_database() {
    let tmp = Tmp::new();
    let original = tmp.original("a.dxf", CONTENT);
    {
        let mut store = ProjectStore::create(&tmp.project()).unwrap();
        store
            .register_source(&original, SourcePolicy::Copy)
            .unwrap();
        assert_eq!(store.schema_version().unwrap(), LATEST_SCHEMA_VERSION);
    }
    let conn = Connection::open(tmp.project().join("data").join("project.sqlite")).unwrap();
    assert!(
        conn.execute("UPDATE source_files SET sha256 = 'x'", [])
            .is_err()
    );
    assert!(conn.execute("DELETE FROM source_files", []).is_err());
    let sha: String = conn
        .query_row("SELECT sha256 FROM source_files", [], |r| r.get(0))
        .unwrap();
    assert_eq!(sha, CONTENT_SHA);
}

#[test]
fn a_version_3_project_gains_source_registration_and_keeps_its_routes() {
    use cablepath_project_store::migration_sql;
    let tmp = Tmp::new();
    let data = tmp.project().join("data");
    std::fs::create_dir_all(&data).unwrap();
    {
        let conn = Connection::open(data.join("project.sqlite")).unwrap();
        conn.execute_batch(
            "CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, name TEXT NOT NULL,
             applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP) STRICT;",
        )
        .unwrap();
        for v in 1..=3 {
            conn.execute_batch(migration_sql(v).unwrap()).unwrap();
            conn.execute(
                "INSERT INTO schema_migrations (version, name) VALUES (?1, 'old')",
                [v],
            )
            .unwrap();
        }
        conn.execute_batch(
            "INSERT INTO routes (id, position, label, catalog_revision, synthetic)
                 VALUES ('R-1', 0, 'SYNTHETIC: one', NULL, 1);",
        )
        .unwrap();
    }
    let mut store = ProjectStore::open(&tmp.project()).unwrap();
    assert_eq!(store.schema_version().unwrap(), LATEST_SCHEMA_VERSION);
    assert_eq!(store.load().unwrap()[0].route.id, "R-1");
    assert!(data.join("project.sqlite.v3.bak").is_file(), "backup first");
    let original = tmp.original("a.dxf", CONTENT);
    store
        .register_source(&original, SourcePolicy::Link)
        .unwrap();
    assert_eq!(store.sources().unwrap().len(), 1);
}

#[test]
fn registering_the_same_content_again_repairs_a_damaged_copy() {
    let root = std::env::temp_dir().join(format!(
        "cpav-repair-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let original = root.join("plan.dxf");
    std::fs::write(&original, b"0\nEOF\n").unwrap();
    let dir = root.join("p.cablepath");
    let mut store = ProjectStore::create(&dir).unwrap();
    let reg = store
        .register_source(&original, SourcePolicy::Copy)
        .unwrap();
    let copy = dir.join(reg.source.stored_path.as_ref().unwrap());
    let mut perms = std::fs::metadata(&copy).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    perms.set_readonly(false);
    std::fs::set_permissions(&copy, perms).unwrap();
    std::fs::write(&copy, b"damaged").unwrap();
    assert!(matches!(
        store.verify_source(&reg.source.id).unwrap(),
        SourceCheck::Changed { .. }
    ));
    let again = store
        .register_source(&original, SourcePolicy::Copy)
        .unwrap();
    assert!(!again.newly_registered);
    assert_eq!(again.source, reg.source);
    assert_eq!(
        store.verify_source(&reg.source.id).unwrap(),
        SourceCheck::Matches
    );
    assert!(std::fs::metadata(&copy).unwrap().permissions().readonly());
}
