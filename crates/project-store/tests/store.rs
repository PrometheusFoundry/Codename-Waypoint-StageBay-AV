//! Project store behaviour on SYNTHETIC data only, in throwaway temp folders.

use cablepath_app_core::SyntheticProject;
use cablepath_domain::*;
use cablepath_project_store::{
    APPLICATION_ID, LATEST_SCHEMA_VERSION, ProjectStore, StoreError, StoredRoute, migration_sql,
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

/// A fresh, not-yet-existing `project.cablepath` path under the OS temp dir.
struct TempProject(PathBuf);

impl TempProject {
    fn new() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!(
            "cablepath-store-test-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        TempProject(root)
    }
    fn path(&self) -> PathBuf {
        self.0.join("project.cablepath")
    }
}

impl Drop for TempProject {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn synthetic_routes() -> Vec<StoredRoute> {
    SyntheticProject::new()
        .routes()
        .iter()
        .map(|r| StoredRoute {
            label: r.label.to_string(),
            route: r.route.clone(),
            rules: r.rules.clone(),
            catalog: Some(r.catalog.clone()),
            synthetic: true,
        })
        .collect()
}

#[test]
fn create_makes_the_project_folder_layout() {
    let tmp = TempProject::new();
    ProjectStore::create(&tmp.path()).unwrap();
    assert!(tmp.path().join("data").join("project.sqlite").is_file());
}

#[test]
fn create_refuses_an_existing_project_and_open_refuses_a_missing_one() {
    let tmp = TempProject::new();
    assert!(matches!(
        ProjectStore::open(&tmp.path()),
        Err(StoreError::NotFound(_))
    ));
    ProjectStore::create(&tmp.path()).unwrap();
    assert!(matches!(
        ProjectStore::create(&tmp.path()),
        Err(StoreError::AlreadyExists(_))
    ));
}

#[test]
fn synthetic_routes_round_trip_exactly() {
    let tmp = TempProject::new();
    let input = synthetic_routes();
    assert_eq!(input.len(), 3);
    let mut store = ProjectStore::create(&tmp.path()).unwrap();
    store.save(&input).unwrap();
    drop(store);
    let loaded = ProjectStore::open(&tmp.path()).unwrap().load().unwrap();
    assert_eq!(loaded, input);
}

#[test]
fn unresolved_segment_and_pending_rule_survive_round_trip() {
    let tmp = TempProject::new();
    let mut store = ProjectStore::create(&tmp.path()).unwrap();
    store.save(&synthetic_routes()).unwrap();
    let loaded = store.load().unwrap();
    let r2 = loaded.iter().find(|r| r.route.id == "R-002").unwrap();
    assert_eq!(
        r2.route.segments[1].status,
        SegmentStatus::Unresolved {
            reason: "spline not supported".into()
        }
    );
    assert_eq!(
        r2.route.segments[1].source,
        SourceRef("synthetic.dxf#S2".into())
    );
    let pending = r2.rules.iter().find(|r| r.id == "AL1").unwrap();
    assert_eq!(pending.approval, Approval::Pending);
    assert_eq!(pending.kind, RuleKind::Allowance);
    assert_eq!(pending.length, Length::from_um(1_000_000));
}

#[test]
fn extreme_integer_lengths_survive_without_float_loss() {
    // 2^53 + 1 µm is not representable as f64: a float path would corrupt it.
    let big = (1_i64 << 53) + 1;
    let tmp = TempProject::new();
    let route = StoredRoute {
        label: "SYNTHETIC: big".into(),
        route: Route {
            id: "R-BIG".into(),
            segments: vec![RouteSegment {
                id: "S1".into(),
                source: SourceRef("synthetic.dxf#S1".into()),
                status: SegmentStatus::Measured(Length::from_um(big)),
            }],
        },
        rules: vec![],
        catalog: Some(StockCatalog {
            revision: "CAT-BIG".into(),
            lengths: vec![Length::from_um(i64::MAX)],
        }),
        synthetic: false,
    };
    let mut store = ProjectStore::create(&tmp.path()).unwrap();
    store.save(std::slice::from_ref(&route)).unwrap();
    assert_eq!(store.load().unwrap(), vec![route]);
}

#[test]
fn opening_a_newer_schema_is_refused() {
    let tmp = TempProject::new();
    drop(ProjectStore::create(&tmp.path()).unwrap());
    let db = tmp.path().join("data").join("project.sqlite");
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.execute(
        "INSERT INTO schema_migrations (version, name) VALUES (?1, 'from the future')",
        [LATEST_SCHEMA_VERSION + 1],
    )
    .unwrap();
    drop(conn);
    match ProjectStore::open(&tmp.path()) {
        Err(StoreError::SchemaTooNew { found, supported }) => {
            assert_eq!(found, LATEST_SCHEMA_VERSION + 1);
            assert_eq!(supported, LATEST_SCHEMA_VERSION);
        }
        other => panic!("expected SchemaTooNew, got {other:?}"),
    }
}

#[test]
fn failed_save_rolls_back_and_leaves_the_previous_save_intact() {
    let tmp = TempProject::new();
    let good = synthetic_routes();
    let mut store = ProjectStore::create(&tmp.path()).unwrap();
    store.save(&good).unwrap();

    // Force a real failure part-way through the next save: a trigger (added
    // from outside, like a disk or lock error would) aborts the third route.
    let db = tmp.path().join("data").join("project.sqlite");
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.execute_batch(
        "CREATE TRIGGER fail_r3 BEFORE INSERT ON routes WHEN NEW.id = 'R-003'
         BEGIN SELECT RAISE(ABORT, 'forced failure'); END;",
    )
    .unwrap();
    let mut changed = synthetic_routes();
    changed[0].label = "CHANGED: must not persist".into();
    let err = store.save(&changed).unwrap_err();
    assert!(err.to_string().contains("forced failure"), "{err}");
    conn.execute_batch("DROP TRIGGER fail_r3;").unwrap();
    drop(conn);

    assert_eq!(store.load().unwrap(), good);
    drop(store);
    assert_eq!(
        ProjectStore::open(&tmp.path()).unwrap().load().unwrap(),
        good
    );
}

#[test]
fn migrations_are_idempotent_on_reopen() {
    let tmp = TempProject::new();
    let input = synthetic_routes();
    let mut store = ProjectStore::create(&tmp.path()).unwrap();
    store.save(&input).unwrap();
    drop(store);
    for _ in 0..3 {
        let store = ProjectStore::open(&tmp.path()).unwrap();
        assert_eq!(store.schema_version().unwrap(), LATEST_SCHEMA_VERSION);
        assert_eq!(store.load().unwrap(), input);
    }
    let conn = rusqlite::Connection::open(tmp.path().join("data").join("project.sqlite")).unwrap();
    let rows: i64 = conn
        .query_row("SELECT COUNT(*) FROM schema_migrations", [], |r| r.get(0))
        .unwrap();
    assert_eq!(rows, LATEST_SCHEMA_VERSION);
}

#[test]
fn empty_project_loads_as_empty() {
    let tmp = TempProject::new();
    let store = ProjectStore::create(&tmp.path()).unwrap();
    assert_eq!(store.load().unwrap(), Vec::<StoredRoute>::new());
}

#[test]
fn synthetic_flag_round_trips_per_route() {
    let tmp = TempProject::new();
    let mut input = synthetic_routes();
    input[1].synthetic = false;
    let mut store = ProjectStore::create(&tmp.path()).unwrap();
    store.save(&input).unwrap();
    let flags: Vec<bool> = store.load().unwrap().iter().map(|r| r.synthetic).collect();
    assert_eq!(flags, [true, false, true]);
}

#[test]
fn a_version_1_project_migrates_and_its_routes_are_not_marked_synthetic() {
    let tmp = TempProject::new();
    let data = tmp.path().join("data");
    std::fs::create_dir_all(&data).unwrap();
    let conn = rusqlite::Connection::open(data.join("project.sqlite")).unwrap();
    conn.execute_batch(
        "CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, name TEXT NOT NULL,
         applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP) STRICT;",
    )
    .unwrap();
    conn.execute_batch(migration_sql(1).unwrap()).unwrap();
    conn.execute_batch(
        "INSERT INTO schema_migrations (version, name) VALUES (1, 'v1');
         INSERT INTO routes (id, position, label, catalog_revision) VALUES ('R-OLD', 0, 'old', 'CAT-1');
         INSERT INTO segments (route_id, position, id, source_ref, measured_um)
             VALUES ('R-OLD', 0, 'S1', 'synthetic.dxf#S1', 5000000);",
    )
    .unwrap();
    drop(conn);

    let store = ProjectStore::open(&tmp.path()).unwrap();
    assert_eq!(store.schema_version().unwrap(), LATEST_SCHEMA_VERSION);
    assert_eq!(app_id(&tmp), APPLICATION_ID);
    let loaded = store.load().unwrap();
    assert_eq!(loaded.len(), 1);
    assert!(!loaded[0].synthetic);
    assert_eq!(
        loaded[0].route.segments[0].status,
        SegmentStatus::Measured(Length::from_um(5_000_000))
    );
}

// --- F1: the store is lossless; the domain flags, the store never rejects ---

fn seg(id: &str, um: i64) -> RouteSegment {
    RouteSegment {
        id: id.into(),
        source: SourceRef(format!("synthetic.dxf#{id}")),
        status: SegmentStatus::Measured(Length::from_um(um)),
    }
}

fn odd_routes() -> Vec<StoredRoute> {
    let rule = |id: &str, um: i64| RoutingRule {
        id: id.into(),
        name: "Slack".into(),
        kind: RuleKind::Slack,
        length: Length::from_um(um),
        approval: Approval::Pending,
        revision: 0,
    };
    vec![
        StoredRoute {
            label: "SYNTHETIC: duplicates and negatives".into(),
            route: Route {
                id: "R-X".into(),
                segments: vec![seg("S1", 1_000_000), seg("S1", -2_000_000)],
            },
            rules: vec![rule("SL1", 500_000), rule("SL1", -1)],
            catalog: Some(StockCatalog {
                revision: "CAT-NEG".into(),
                lengths: vec![Length::from_um(-5), Length::from_um(10_000_000)],
            }),
            synthetic: true,
        },
        StoredRoute {
            label: "SYNTHETIC: same route id, no catalog".into(),
            route: Route {
                id: "R-X".into(),
                segments: vec![seg("S1", 1_000_000)],
            },
            rules: vec![],
            catalog: None,
            synthetic: true,
        },
        StoredRoute {
            label: "SYNTHETIC: empty revision is not a missing catalog".into(),
            route: Route {
                id: "R-Y".into(),
                segments: vec![],
            },
            rules: vec![],
            catalog: Some(StockCatalog {
                revision: String::new(),
                lengths: vec![],
            }),
            synthetic: false,
        },
    ]
}

#[test]
fn duplicate_ids_negative_lengths_and_missing_catalogs_round_trip_exactly() {
    let tmp = TempProject::new();
    let input = odd_routes();
    let mut store = ProjectStore::create(&tmp.path()).unwrap();
    store.save(&input).unwrap();
    drop(store);
    assert_eq!(
        ProjectStore::open(&tmp.path()).unwrap().load().unwrap(),
        input
    );
}

fn build_v2(tmp: &TempProject) {
    let data = tmp.path().join("data");
    std::fs::create_dir_all(&data).unwrap();
    let conn = rusqlite::Connection::open(data.join("project.sqlite")).unwrap();
    conn.execute_batch(
        "CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, name TEXT NOT NULL,
         applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP) STRICT;",
    )
    .unwrap();
    conn.execute_batch(migration_sql(1).unwrap()).unwrap();
    conn.execute_batch(migration_sql(2).unwrap()).unwrap();
    conn.execute_batch(
        "INSERT INTO schema_migrations (version, name) VALUES (1, 'v1'), (2, 'v2');
         INSERT INTO routes (id, position, label, catalog_revision, synthetic)
             VALUES ('R-1', 0, 'SYNTHETIC: one', 'CAT-A', 1), ('R-2', 1, 'two', 'CAT-B', 0);
         INSERT INTO segments (route_id, position, id, source_ref, measured_um, unresolved_reason)
             VALUES ('R-1', 0, 'S1', 'a#S1', 4000000, NULL), ('R-1', 1, 'S2', 'a#S2', NULL, 'spline'),
                    ('R-2', 0, 'S1', 'b#S1', 7, NULL);
         INSERT INTO rules (route_id, position, id, name, kind, length_um, approved_by, approved_date, revision)
             VALUES ('R-1', 0, 'V1', 'Rise', 'vertical_transition', 6000000, 'TD', '2026-10-24', 3);
         INSERT INTO catalog_lengths (route_id, position, length_um)
             VALUES ('R-1', 0, 30000000), ('R-1', 1, 50000000);",
    )
    .unwrap();
}

#[test]
fn a_version_2_project_migrates_to_v3_with_its_data_intact() {
    let tmp = TempProject::new();
    build_v2(&tmp);
    let store = ProjectStore::open(&tmp.path()).unwrap();
    assert_eq!(store.schema_version().unwrap(), LATEST_SCHEMA_VERSION);
    let loaded = store.load().unwrap();
    assert_eq!(
        loaded,
        vec![
            StoredRoute {
                label: "SYNTHETIC: one".into(),
                route: Route {
                    id: "R-1".into(),
                    segments: vec![
                        RouteSegment {
                            id: "S1".into(),
                            source: SourceRef("a#S1".into()),
                            status: SegmentStatus::Measured(Length::from_um(4_000_000)),
                        },
                        RouteSegment {
                            id: "S2".into(),
                            source: SourceRef("a#S2".into()),
                            status: SegmentStatus::Unresolved {
                                reason: "spline".into()
                            },
                        },
                    ],
                },
                rules: vec![RoutingRule {
                    id: "V1".into(),
                    name: "Rise".into(),
                    kind: RuleKind::VerticalTransition,
                    length: Length::from_um(6_000_000),
                    approval: Approval::Approved {
                        by: "TD".into(),
                        date: "2026-10-24".into()
                    },
                    revision: 3,
                }],
                catalog: Some(StockCatalog {
                    revision: "CAT-A".into(),
                    lengths: vec![Length::from_um(30_000_000), Length::from_um(50_000_000)],
                }),
                synthetic: true,
            },
            StoredRoute {
                label: "two".into(),
                route: Route {
                    id: "R-2".into(),
                    segments: vec![RouteSegment {
                        id: "S1".into(),
                        source: SourceRef("b#S1".into()),
                        status: SegmentStatus::Measured(Length::from_um(7)),
                    }],
                },
                rules: vec![],
                // v2 always had a revision; an empty catalog list stays Some.
                catalog: Some(StockCatalog {
                    revision: "CAT-B".into(),
                    lengths: vec![],
                }),
                synthetic: false,
            },
        ]
    );
}

// --- F3: identify before writing, back up before migrating ---

fn app_id(tmp: &TempProject) -> i32 {
    let conn = rusqlite::Connection::open(tmp.path().join("data").join("project.sqlite")).unwrap();
    conn.query_row("PRAGMA application_id", [], |r| r.get(0))
        .unwrap()
}

#[test]
fn a_new_project_carries_the_cablepath_application_id() {
    let tmp = TempProject::new();
    drop(ProjectStore::create(&tmp.path()).unwrap());
    assert_eq!(app_id(&tmp), APPLICATION_ID);
}

fn foreign_db(tmp: &TempProject, application_id: i32) -> Vec<u8> {
    let data = tmp.path().join("data");
    std::fs::create_dir_all(&data).unwrap();
    let db = data.join("project.sqlite");
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.execute_batch(&format!(
        "PRAGMA application_id = {application_id};
         CREATE TABLE notes (body TEXT); INSERT INTO notes VALUES ('someone else''s data');"
    ))
    .unwrap();
    drop(conn);
    std::fs::read(&db).unwrap()
}

#[test]
fn a_foreign_sqlite_file_is_refused_and_left_byte_for_byte_untouched() {
    for id in [0, 0x1234_5678] {
        let tmp = TempProject::new();
        let before = foreign_db(&tmp, id);
        assert!(
            matches!(
                ProjectStore::open(&tmp.path()),
                Err(StoreError::NotAProject(_))
            ),
            "application_id {id}"
        );
        let after = std::fs::read(tmp.path().join("data").join("project.sqlite")).unwrap();
        assert_eq!(before, after, "application_id {id}");
    }
}

#[test]
fn a_pending_migration_backs_up_the_database_first() {
    let tmp = TempProject::new();
    build_v2(&tmp);
    let original = std::fs::read(tmp.path().join("data").join("project.sqlite")).unwrap();
    drop(ProjectStore::open(&tmp.path()).unwrap());
    let backup = tmp.path().join("data").join("project.sqlite.v2.bak");
    assert_eq!(std::fs::read(&backup).unwrap(), original);
    // Reopening an up-to-date project makes no further backup.
    drop(ProjectStore::open(&tmp.path()).unwrap());
    let baks = std::fs::read_dir(tmp.path().join("data"))
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains(".bak")
        })
        .count();
    assert_eq!(baks, 1);
}

// --- F4: create only inside an existing parent, never over anything ---

#[test]
fn create_requires_an_existing_parent_and_creates_nothing_otherwise() {
    let tmp = TempProject::new();
    let missing_parent = tmp.0.join("missing");
    let path = missing_parent.join("p.cablepath");
    assert!(matches!(
        ProjectStore::create(&path),
        Err(StoreError::ParentMissing(_))
    ));
    assert!(!missing_parent.exists());
}

#[test]
fn create_refuses_an_existing_empty_folder_and_leaves_it_alone() {
    let tmp = TempProject::new();
    std::fs::create_dir(tmp.path()).unwrap();
    assert!(matches!(
        ProjectStore::create(&tmp.path()),
        Err(StoreError::AlreadyExists(_))
    ));
    assert!(tmp.path().is_dir());
    assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 0);
}
