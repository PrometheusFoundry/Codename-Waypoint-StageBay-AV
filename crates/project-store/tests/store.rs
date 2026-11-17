//! Project store behaviour on SYNTHETIC data only, in throwaway temp folders.

use cablepath_app_core::SyntheticProject;
use cablepath_domain::*;
use cablepath_project_store::{
    LATEST_SCHEMA_VERSION, ProjectStore, StoreError, StoredRoute, migration_sql,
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
            catalog: r.catalog.clone(),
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
        catalog: StockCatalog {
            revision: "CAT-BIG".into(),
            lengths: vec![Length::from_um(i64::MAX)],
        },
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

    // Second save: a valid first route, then a route whose segment ids collide.
    let mut bad = synthetic_routes();
    bad[0].label = "CHANGED: must not persist".into();
    let dup = bad[1].route.segments[0].clone();
    bad[1].route.segments.push(dup);
    assert!(store.save(&bad).is_err());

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
    assert_eq!(store.schema_version().unwrap(), 2);
    let loaded = store.load().unwrap();
    assert_eq!(loaded.len(), 1);
    assert!(!loaded[0].synthetic);
    assert_eq!(
        loaded[0].route.segments[0].status,
        SegmentStatus::Measured(Length::from_um(5_000_000))
    );
}
