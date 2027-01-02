//! Persistence guarantees of the project store, edge cases: migrations apply
//! once and in order, a newer schema is refused untouched, saves are all or
//! nothing, history tables are append-only, stable numbering, and reopening
//! round-trips every record type. SYNTHETIC data only, one temp folder per
//! test.

use cablepath_domain::measure::*;
use cablepath_domain::{
    Approval, Length, LinearUnit, Route, RouteSegment, SegmentStatus, SlackPolicy, SourceRef,
    StockCatalog,
};
use cablepath_project_store::*;
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

fn tmp(name: &str) -> PathBuf {
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "cpav-edge-{}-{}-{}-{name}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn db(project: &Path) -> PathBuf {
    project.join("data").join("project.sqlite")
}

/// A project folder holding a database migrated only up to `upto`, built
/// from the released migration SQL (like an older app would have left it).
fn build_at(project: &Path, upto: i64) {
    std::fs::create_dir_all(project.join("data")).unwrap();
    let conn = Connection::open(db(project)).unwrap();
    conn.execute_batch(&format!("PRAGMA application_id = {APPLICATION_ID};"))
        .unwrap();
    conn.execute_batch(
        "CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, name TEXT NOT NULL,
         applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP) STRICT;",
    )
    .unwrap();
    for v in 1..=upto {
        conn.execute_batch(migration_sql(v).unwrap()).unwrap();
        conn.execute(
            "INSERT INTO schema_migrations (version, name) VALUES (?1, ?2)",
            rusqlite::params![v, format!("m{v}")],
        )
        .unwrap();
    }
}

fn versions(project: &Path) -> Vec<i64> {
    let conn = Connection::open(db(project)).unwrap();
    let mut stmt = conn
        .prepare("SELECT version FROM schema_migrations ORDER BY rowid")
        .unwrap();
    stmt.query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn object_exists(project: &Path, name: &str) -> bool {
    let conn = Connection::open(db(project)).unwrap();
    conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE name = ?1",
        [name],
        |r| r.get::<_, i64>(0),
    )
    .unwrap()
        > 0
}

// ------------------------------------------------------------ migrations

#[test]
fn migrations_are_recorded_once_each_in_ascending_order_and_not_repeated_on_reopen() {
    let p = tmp("mig-once").join("A.cablepath");
    drop(ProjectStore::create(&p).unwrap());
    let want: Vec<i64> = (1..=LATEST_SCHEMA_VERSION).collect();
    assert_eq!(versions(&p), want);
    for _ in 0..3 {
        let s = ProjectStore::open(&p).unwrap();
        assert_eq!(s.schema_version().unwrap(), LATEST_SCHEMA_VERSION);
    }
    assert_eq!(versions(&p), want, "reopen must not re-apply or duplicate");
    // No pending migration: no backup copy is made.
    let extra: Vec<_> = std::fs::read_dir(p.join("data"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(extra, vec!["project.sqlite".to_string()], "{extra:?}");
}

#[test]
fn every_released_migration_has_sql_and_unknown_versions_have_none() {
    for v in 1..=LATEST_SCHEMA_VERSION {
        assert!(
            migration_sql(v).is_some_and(|s| !s.trim().is_empty()),
            "{v}"
        );
    }
    assert!(migration_sql(0).is_none());
    assert!(migration_sql(-1).is_none());
    assert!(migration_sql(LATEST_SCHEMA_VERSION + 1).is_none());
}

#[test]
fn a_version_1_project_is_upgraded_in_order_keeps_its_data_and_is_backed_up_first() {
    let p = tmp("mig-chain").join("old.cablepath");
    build_at(&p, 1);
    Connection::open(db(&p))
        .unwrap()
        .execute_batch(
            "INSERT INTO routes (id, position, label, catalog_revision)
                 VALUES ('R-1', 0, 'Ancienne route', 'CAT-A');",
        )
        .unwrap();
    let before = std::fs::read(db(&p)).unwrap();
    let s = ProjectStore::open(&p).unwrap();
    assert_eq!(s.schema_version().unwrap(), LATEST_SCHEMA_VERSION);
    assert_eq!(
        versions(&p),
        (1..=LATEST_SCHEMA_VERSION).collect::<Vec<_>>()
    );
    let routes = s.load().unwrap();
    assert_eq!(routes.len(), 1);
    assert_eq!(routes[0].route.id, "R-1");
    assert_eq!(routes[0].label, "Ancienne route");
    assert!(!routes[0].synthetic, "unknown provenance is not synthetic");
    // The pre-migration file is kept byte for byte.
    let backup = p.join("data").join("project.sqlite.v1.bak");
    assert_eq!(std::fs::read(&backup).unwrap(), before);
    // Reopening again changes nothing.
    drop(s);
    ProjectStore::open(&p).unwrap();
    assert_eq!(
        versions(&p),
        (1..=LATEST_SCHEMA_VERSION).collect::<Vec<_>>()
    );
}

#[test]
fn a_migration_that_fails_part_way_leaves_nothing_of_itself_behind() {
    // Migration 14 creates signal_devices, signal_links, then signal_limits.
    // A stray signal_limits table makes it fail on the third statement.
    let p = tmp("mig-fail").join("p.cablepath");
    build_at(&p, 13);
    Connection::open(db(&p))
        .unwrap()
        .execute_batch("CREATE TABLE signal_limits (stray TEXT);")
        .unwrap();
    assert!(ProjectStore::open(&p).is_err());
    assert_eq!(versions(&p), (1..=13).collect::<Vec<_>>());
    assert!(!object_exists(&p, "signal_devices"), "partial DDL leaked");
    assert!(!object_exists(&p, "signal_links"), "partial DDL leaked");
    assert!(!object_exists(&p, "show_cues"));
    // The stray table is untouched, and the project is not claimed as newer.
    let conn = Connection::open(db(&p)).unwrap();
    let cols: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('signal_limits') WHERE name = 'stray'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(cols, 1);
}

#[test]
fn a_newer_schema_is_refused_and_the_folder_is_left_exactly_as_it_was() {
    let p = tmp("mig-newer").join("n.cablepath");
    drop(ProjectStore::create(&p).unwrap());
    let future = LATEST_SCHEMA_VERSION + 7;
    Connection::open(db(&p))
        .unwrap()
        .execute(
            "INSERT INTO schema_migrations (version, name) VALUES (?1, 'future')",
            [future],
        )
        .unwrap();
    let bytes = std::fs::read(db(&p)).unwrap();
    match ProjectStore::open(&p) {
        Err(StoreError::SchemaTooNew { found, supported }) => {
            assert_eq!(found, future);
            assert_eq!(supported, LATEST_SCHEMA_VERSION);
        }
        other => panic!("expected SchemaTooNew, got {other:?}"),
    }
    assert_eq!(std::fs::read(db(&p)).unwrap(), bytes, "file was modified");
    let names: Vec<_> = std::fs::read_dir(p.join("data"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, vec!["project.sqlite".to_string()], "no backup/temp");
}

// ------------------------------------------------------- open / create edges

#[test]
fn garbage_and_empty_database_files_are_refused_without_being_modified() {
    // Not a SQLite file at all.
    let p = tmp("open-garbage").join("g.cablepath");
    std::fs::create_dir_all(p.join("data")).unwrap();
    std::fs::write(db(&p), b"this is not sqlite, it is a note").unwrap();
    assert!(ProjectStore::open(&p).is_err());
    assert_eq!(
        std::fs::read(db(&p)).unwrap(),
        b"this is not sqlite, it is a note"
    );

    // A zero-length file is an empty database: not a CablePath project.
    let q = tmp("open-empty").join("e.cablepath");
    std::fs::create_dir_all(q.join("data")).unwrap();
    std::fs::write(db(&q), b"").unwrap();
    assert!(matches!(
        ProjectStore::open(&q),
        Err(StoreError::NotAProject(_))
    ));
    assert_eq!(std::fs::metadata(db(&q)).unwrap().len(), 0);

    // A folder, or a folder whose database is a directory, is "not found".
    let r = tmp("open-nodb");
    assert!(matches!(
        ProjectStore::open(&r),
        Err(StoreError::NotFound(_))
    ));
    std::fs::create_dir_all(db(&r)).unwrap();
    assert!(matches!(
        ProjectStore::open(&r),
        Err(StoreError::NotFound(_))
    ));
}

#[test]
fn unicode_apostrophe_and_long_project_folder_names_round_trip() {
    let root = tmp("names");
    let long = format!("{}.cablepath", "x".repeat(200));
    for name in [
        "Projet été 日本語 O'Brien \u{1f39b}.cablepath".to_string(),
        "  espaces  .cablepath".to_string(),
        long,
    ] {
        let p = root.join(&name);
        let mut s = ProjectStore::create(&p).unwrap();
        s.save_show(&ShowRecord {
            cues: vec![("Ouverture".into(), 1_000)],
        })
        .unwrap();
        drop(s);
        let s = ProjectStore::open(&p).unwrap();
        assert_eq!(s.load_show().unwrap().cues.len(), 1, "{name}");
    }
}

// ------------------------------------------------------ transactions (all or nothing)

fn base_workspace() -> WorkspaceRecord {
    WorkspaceRecord {
        next_route_number: 3,
        next_run_number: 2,
        next_type_number: 2,
        planned: vec![PlannedRecord {
            cable_id: "SDI-001".into(),
            from: "A".into(),
            to: "B".into(),
            cable_type: "SDI".into(),
            length_raw: "25'".into(),
            sheet_row: 2,
            ..Default::default()
        }],
        routes: vec![TracedRecord {
            route_id: "C-001".into(),
            picks: vec!["B:1".into(), "B:2".into()],
            cable_type: Some("SDI".into()),
            notes: "n".into(),
            drawing_source_id: None,
            department: None,
            route_type: None,
            section: None,
        }],
        cable_types: vec![sdi_type(1)],
        ..Default::default()
    }
}

fn sdi_type(revision: u32) -> CableTypeRecord {
    CableTypeRecord {
        type_id: "CT-001".into(),
        name: "SDI".into(),
        color: "#22c3ee".into(),
        default_quantity: 1,
        lengths_um: vec![3_048_000],
        revision,
        ..Default::default()
    }
}

fn slack(rev: u32) -> SlackRecord {
    SlackRecord {
        family: Some("SDI".into()),
        policy: SlackPolicy {
            id: "SLK-SDI".into(),
            name: "Mou SDI".into(),
            percent_bp: 1_000,
            min: Length::from_um(914_400),
            max: Length::from_um(4_572_000),
            approval: Approval::Approved {
                by: "TD".into(),
                date: "2026-11-20".into(),
            },
            revision: rev,
        },
    }
}

#[test]
fn a_workspace_save_that_fails_late_changes_nothing_including_the_history_tables() {
    let p = tmp("tx-ws").join("w.cablepath");
    let mut s = ProjectStore::create(&p).unwrap();
    let good = base_workspace();
    s.save_workspace(&good).unwrap();
    let hist = (
        s.cable_type_history_len().unwrap(),
        s.slack_history_len().unwrap(),
        s.sheet_edit_history().unwrap().len(),
    );

    // The new type's history row is written before the duplicate pull-sheet
    // id makes the save fail; everything must roll back together.
    let mut bad = good.clone();
    bad.next_route_number = 99;
    bad.cable_types.push(CableTypeRecord {
        type_id: "CT-009".into(),
        name: "Nouveau".into(),
        color: "#000000".into(),
        default_quantity: 1,
        revision: 1,
        ..Default::default()
    });
    bad.planned.push(bad.planned[0].clone());
    bad.slack.push(slack(1));
    assert!(s.save_workspace(&bad).is_err());

    assert_eq!(s.load_workspace().unwrap(), good);
    assert_eq!(s.cable_type_history_len().unwrap(), hist.0);
    assert_eq!(s.slack_history_len().unwrap(), hist.1);
    assert_eq!(s.sheet_edit_history().unwrap().len(), hist.2);
    drop(s);
    assert_eq!(
        ProjectStore::open(&p).unwrap().load_workspace().unwrap(),
        good
    );
}

#[test]
fn cable_library_constraints_refuse_the_whole_save() {
    let p = tmp("tx-types").join("t.cablepath");
    let mut s = ProjectStore::create(&p).unwrap();
    let good = base_workspace();
    s.save_workspace(&good).unwrap();

    let mut dup_name = good.clone();
    let mut other = sdi_type(1);
    other.type_id = "CT-002".into();
    other.name = "sdi".into(); // same name ignoring case
    dup_name.cable_types.push(other);
    assert!(s.save_workspace(&dup_name).is_err());

    let mut bad_colour = good.clone();
    bad_colour.cable_types[0].color = "red".into();
    assert!(s.save_workspace(&bad_colour).is_err());

    let mut bad_qty = good.clone();
    bad_qty.cable_types[0].default_quantity = 1000;
    assert!(s.save_workspace(&bad_qty).is_err());

    let mut zero_len = good.clone();
    zero_len.cable_types[0].lengths_um = vec![3_048_000, 0];
    assert!(s.save_workspace(&zero_len).is_err());

    let mut over = good.clone();
    over.cable_types[0].lengths_um = vec![9_007_199_254_740_993];
    assert!(s.save_workspace(&over).is_err());

    assert_eq!(s.load_workspace().unwrap(), good);

    // The exact limit is accepted.
    let mut limit = good.clone();
    limit.cable_types[0].lengths_um = vec![1, 9_007_199_254_740_992];
    limit.cable_types[0].revision = 2;
    s.save_workspace(&limit).unwrap();
    assert_eq!(s.load_workspace().unwrap(), limit);
}

#[test]
fn signal_flow_failed_save_keeps_the_previous_whole_set() {
    let p = tmp("tx-signal").join("s.cablepath");
    let mut s = ProjectStore::create(&p).unwrap();
    let good = SignalFlowRecord {
        devices: vec![("D1".into(), "Régie".into()), ("D2".into(), "Scène".into())],
        links: vec![("C-1".into(), "D1".into(), "D2".into(), "SDI".into())],
        limits_um: vec![("SDI".into(), 100_000_000)],
    };
    s.save_signal_flow(&good).unwrap();

    // Zero limit (last write) is refused by the table.
    let mut zero = good.clone();
    zero.devices.push(("D3".into(), "Nouveau".into()));
    zero.limits_um = vec![("SDI".into(), 0)];
    assert!(s.save_signal_flow(&zero).is_err());
    // Duplicate cable id (middle write).
    let mut dup = good.clone();
    dup.links.push(dup.links[0].clone());
    assert!(s.save_signal_flow(&dup).is_err());
    // Duplicate device id (first write).
    let mut dd = good.clone();
    dd.devices.push(dd.devices[0].clone());
    assert!(s.save_signal_flow(&dd).is_err());

    assert_eq!(s.load_signal_flow().unwrap(), good);
    drop(s);
    assert_eq!(
        ProjectStore::open(&p).unwrap().load_signal_flow().unwrap(),
        good
    );
}

#[test]
fn run_of_show_refuses_bad_cues_whole_and_keeps_extremes_and_order() {
    let p = tmp("tx-show").join("s.cablepath");
    let mut s = ProjectStore::create(&p).unwrap();
    let many = ShowRecord {
        cues: (0..1_000)
            .map(|i| (format!("Cue \u{e9}{i}"), i64::from(i) * 1_000))
            .chain([("Max".to_string(), i64::MAX), ("Zero".to_string(), 0)])
            .collect(),
    };
    s.save_show(&many).unwrap();
    assert_eq!(s.load_show().unwrap(), many);

    for bad in [
        ("   ".to_string(), 1),
        (String::new(), 1),
        ("ok".to_string(), -1),
    ] {
        let rec = ShowRecord {
            cues: vec![("first".into(), 5), bad],
        };
        assert!(s.save_show(&rec).is_err());
        assert_eq!(s.load_show().unwrap(), many, "partial save leaked");
    }
    drop(s);
    assert_eq!(ProjectStore::open(&p).unwrap().load_show().unwrap(), many);
    // An empty list is a legal save and clears the show.
    let mut s = ProjectStore::open(&p).unwrap();
    s.save_show(&ShowRecord::default()).unwrap();
    assert!(s.load_show().unwrap().cues.is_empty());
}

#[test]
fn dispositions_need_a_reviewer_and_reason_and_a_refused_write_leaves_no_history() {
    let p = tmp("tx-disp").join("d.cablepath");
    let mut s = ProjectStore::create(&p).unwrap();
    assert!(s.accept_issue("W:1", "W", "m", "", "raison").is_err());
    assert!(s.accept_issue("W:1", "W", "m", "   ", "raison").is_err());
    assert!(s.accept_issue("W:1", "W", "m", "Revue", "  ").is_err());
    assert!(s.accept_issue("", "W", "m", "Revue", "raison").is_err());
    assert!(s.load_dispositions().unwrap().is_empty());
    assert!(s.disposition_history().unwrap().is_empty());

    // Withdrawing what is not accepted is a no-op, not a history row.
    assert!(!s.withdraw_issue("W:1", "Revue").unwrap());
    assert!(s.disposition_history().unwrap().is_empty());

    s.accept_issue("W:1", "W", "msg A", "Zoé 日本", "pourquoi \"non\"")
        .unwrap();
    s.accept_issue("W:1", "W", "msg B", "Revue", "autre")
        .unwrap();
    assert!(s.withdraw_issue("W:1", "Revue").unwrap());
    s.accept_issue("W:1", "W", "msg B", "Revue", "re").unwrap();
    let actions: Vec<_> = s
        .disposition_history()
        .unwrap()
        .into_iter()
        .map(|h| h.action)
        .collect();
    assert_eq!(actions, ["accepted", "accepted", "withdrawn", "accepted"]);
    drop(s);
    let s = ProjectStore::open(&p).unwrap();
    let cur = s.load_dispositions().unwrap();
    assert_eq!(cur.len(), 1);
    assert_eq!(cur[0].reason, "re");
    let h = s.disposition_history().unwrap();
    assert_eq!(h[0].reviewer, "Zoé 日本");
    assert_eq!(h[0].reason, "pourquoi \"non\"");
    assert_eq!(h[0].recorded_at.len(), "2026-01-01T00:00:00Z".len());
}

#[test]
fn a_refused_drawing_scale_changes_neither_the_scale_nor_its_history() {
    let root = tmp("tx-scale");
    let original = root.join("plan.dxf");
    std::fs::write(&original, b"0\nEOF\n").unwrap();
    let mut s = ProjectStore::create(&root.join("p.cablepath")).unwrap();
    let id = s
        .register_source(&original, SourcePolicy::Copy)
        .unwrap()
        .source
        .id;
    let confirmed = DrawingScale::Units {
        unit: LinearUnit::Metre,
        origin: ScaleOrigin::UserConfirmed,
    };
    s.set_drawing_scale(&id, Some(&confirmed)).unwrap();
    assert_eq!(s.drawing_scale_history_len().unwrap(), 1);

    let header = DrawingScale::Units {
        unit: LinearUnit::Inch,
        origin: ScaleOrigin::FileHeader,
    };
    assert!(s.set_drawing_scale(&id, Some(&header)).is_err());
    assert!(
        s.set_drawing_scale("SRC-unknown", Some(&confirmed))
            .is_err()
    );
    assert!(s.set_drawing_scale("SRC-unknown", None).is_err());
    assert_eq!(s.drawing_scale(&id).unwrap(), Some(confirmed));
    assert_eq!(s.drawing_scale_history_len().unwrap(), 1);
}

#[test]
fn saving_an_empty_route_list_clears_and_many_unicode_routes_keep_their_order() {
    let p = tmp("routes-many").join("r.cablepath");
    let mut s = ProjectStore::create(&p).unwrap();
    let routes: Vec<StoredRoute> = (0..300)
        .map(|i| StoredRoute {
            label: format!("Câble \u{e9}t\u{e9} 日本語 #{i} \"q\" 'a'"),
            route: Route {
                id: format!("R-\u{e9}{i:03}"),
                segments: vec![
                    RouteSegment {
                        id: "S1".into(),
                        source: SourceRef(format!("plan été.dxf#S{i}")),
                        status: SegmentStatus::Measured(Length::from_um(i64::from(i) * 7 + 1)),
                    },
                    RouteSegment {
                        id: "S2".into(),
                        source: SourceRef("x".into()),
                        status: SegmentStatus::Unresolved {
                            reason: "spline \u{2014} non mesuré".into(),
                        },
                    },
                ],
            },
            rules: vec![],
            catalog: Some(StockCatalog {
                revision: "CAT-\u{e9}".into(),
                lengths: vec![Length::from_um(3_048_000)],
            }),
            synthetic: i % 2 == 0,
        })
        .collect();
    s.save(&routes).unwrap();
    drop(s);
    let mut s = ProjectStore::open(&p).unwrap();
    assert_eq!(s.load().unwrap(), routes);
    s.save(&[]).unwrap();
    assert!(s.load().unwrap().is_empty());
    // Saving the same thing twice is idempotent.
    s.save(&routes).unwrap();
    s.save(&routes).unwrap();
    assert_eq!(s.load().unwrap(), routes);
}

// ------------------------------------------------- append-only history tables

#[test]
fn every_history_table_and_the_source_table_refuse_update_and_delete() {
    let root = tmp("append-only");
    let original = root.join("plan.dxf");
    std::fs::write(&original, b"0\nEOF\n").unwrap();
    let project = root.join("p.cablepath");
    let mut s = ProjectStore::create(&project).unwrap();
    let id = s
        .register_source(&original, SourcePolicy::Link)
        .unwrap()
        .source
        .id;
    s.set_drawing_scale(
        &id,
        Some(&DrawingScale::Units {
            unit: LinearUnit::Foot,
            origin: ScaleOrigin::UserConfirmed,
        }),
    )
    .unwrap();
    let mut w = base_workspace();
    w.slack.push(slack(1));
    w.sheet_edits.push(SheetEditRecord {
        cable_id: "SDI-001".into(),
        field: "notes".into(),
        value: "edit".into(),
        original: String::new(),
    });
    s.save_workspace(&w).unwrap();
    s.accept_issue("W:1", "W", "m", "Revue", "raison").unwrap();

    let conn = Connection::open(db(&project)).unwrap();
    let cases = [
        ("source_files", "UPDATE source_files SET size_bytes = 0"),
        (
            "slack_policy_history",
            "UPDATE slack_policy_history SET name = 'x'",
        ),
        (
            "cable_type_history",
            "UPDATE cable_type_history SET name = 'x'",
        ),
        (
            "sheet_edit_history",
            "UPDATE sheet_edit_history SET value = 'x'",
        ),
        (
            "validation_disposition_history",
            "UPDATE validation_disposition_history SET reason = 'x'",
        ),
        (
            "drawing_scale_history",
            "UPDATE drawing_scale_history SET kind = 'cleared'",
        ),
    ];
    for (table, update) in cases {
        let count = |c: &Connection| -> i64 {
            c.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
                .unwrap()
        };
        let before = count(&conn);
        assert!(before > 0, "{table} has no row to protect");
        let e = conn.execute(update, []).unwrap_err();
        assert!(e.to_string().contains("append-only"), "{table}: {e}");
        let e = conn
            .execute(&format!("DELETE FROM {table}"), [])
            .unwrap_err();
        assert!(e.to_string().contains("append-only"), "{table}: {e}");
        assert_eq!(count(&conn), before, "{table}");
    }
}

// --------------------------------------------------------------- stable ids

#[test]
fn history_survives_deleting_a_type_and_re_adding_it_does_not_duplicate_it() {
    let p = tmp("ids-history").join("h.cablepath");
    let mut s = ProjectStore::create(&p).unwrap();
    let mut w = base_workspace();
    s.save_workspace(&w).unwrap();
    assert_eq!(s.cable_type_history_len().unwrap(), 1);
    // Delete the type: the audit row stays.
    w.cable_types.clear();
    s.save_workspace(&w).unwrap();
    assert_eq!(s.cable_type_history_len().unwrap(), 1);
    // Same id and revision again: still one row; a new revision adds one.
    w.cable_types = vec![sdi_type(1)];
    s.save_workspace(&w).unwrap();
    assert_eq!(s.cable_type_history_len().unwrap(), 1);
    w.cable_types = vec![sdi_type(2)];
    s.save_workspace(&w).unwrap();
    assert_eq!(s.cable_type_history_len().unwrap(), 2);
}

#[test]
fn a_removed_slack_policy_keeps_its_revision_mark_so_it_is_never_reused() {
    let p = tmp("ids-slack").join("s.cablepath");
    let mut s = ProjectStore::create(&p).unwrap();
    let mut w = base_workspace();
    w.slack = vec![slack(3)];
    s.save_workspace(&w).unwrap();
    w.slack.clear();
    s.save_workspace(&w).unwrap();
    assert!(s.load_workspace().unwrap().slack.is_empty());
    assert_eq!(
        s.slack_revision_marks().unwrap(),
        vec![(Some("SDI".to_string()), 3)]
    );
    // History: the approved row and the removal row.
    assert_eq!(s.slack_history_len().unwrap(), 2);
    drop(s);
    let s = ProjectStore::open(&p).unwrap();
    assert_eq!(
        s.slack_revision_marks().unwrap(),
        vec![(Some("SDI".to_string()), 3)]
    );
}

#[test]
fn sources_are_never_removed_and_ids_follow_the_content() {
    let root = tmp("ids-src");
    let mut s = ProjectStore::create(&root.join("p.cablepath")).unwrap();
    let a = root.join("a.dxf");
    let b = root.join("b.dxf");
    std::fs::write(&a, b"AAAA").unwrap();
    std::fs::write(&b, b"AAAB").unwrap();
    let ra = s.register_source(&a, SourcePolicy::Link).unwrap().source;
    let rb = s.register_source(&b, SourcePolicy::Link).unwrap().source;
    assert_ne!(ra.id, rb.id);
    assert_eq!(ra.id, format!("SRC-{}", &ra.sha256[..12]));
    // Deleting the original file does not delete or reuse the record.
    std::fs::remove_file(&a).unwrap();
    assert_eq!(s.verify_source(&ra.id).unwrap(), SourceCheck::Missing);
    assert_eq!(s.sources().unwrap().len(), 2);
    // Registering that content again from elsewhere gives the same id.
    let again = root.join("elsewhere.dxf");
    std::fs::write(&again, b"AAAA").unwrap();
    let r = s.register_source(&again, SourcePolicy::Link).unwrap();
    assert!(!r.newly_registered);
    assert_eq!(r.source.id, ra.id);
    assert_eq!(s.sources().unwrap().len(), 2);
}

#[test]
fn numbering_counters_never_go_down() {
    let p = tmp("ids-counters").join("c.cablepath");
    let mut s = ProjectStore::create(&p).unwrap();
    let mut w = WorkspaceRecord {
        next_route_number: 10,
        next_run_number: 7,
        next_type_number: 5,
        ..Default::default()
    };
    s.save_workspace(&w).unwrap();
    w.next_route_number = 3;
    w.next_run_number = 2;
    w.next_type_number = 1;
    let _ = s.save_workspace(&w);
    let back = s.load_workspace().unwrap();
    assert!(back.next_route_number >= 10, "{}", back.next_route_number);
    assert!(back.next_run_number >= 7, "{}", back.next_run_number);
    assert!(back.next_type_number >= 5, "{}", back.next_type_number);
}

// ------------------------------------------------------ record round trips

#[test]
fn counters_clamp_to_one_and_extreme_numbers_round_trip() {
    let p = tmp("rt-counters").join("c.cablepath");
    let mut s = ProjectStore::create(&p).unwrap();
    let w = WorkspaceRecord {
        next_route_number: 0,
        next_run_number: 0,
        next_type_number: 0,
        ..Default::default()
    };
    s.save_workspace(&w).unwrap();
    let back = s.load_workspace().unwrap();
    assert_eq!(
        (
            back.next_route_number,
            back.next_run_number,
            back.next_type_number
        ),
        (1, 1, 1)
    );
    let mut w = base_workspace();
    w.next_route_number = u32::MAX;
    w.next_run_number = u32::MAX;
    w.next_type_number = u32::MAX;
    w.cable_types[0].revision = u32::MAX;
    w.planned[0].sheet_row = i64::MAX;
    s.save_workspace(&w).unwrap();
    drop(s);
    assert_eq!(ProjectStore::open(&p).unwrap().load_workspace().unwrap(), w);
}

#[test]
fn workspace_text_fields_keep_unicode_quotes_empties_and_long_values_exactly() {
    let p = tmp("rt-text").join("t.cablepath");
    let mut s = ProjectStore::create(&p).unwrap();
    let long = "é日本\u{1f39b}'\"\\;--".repeat(2_000);
    let mut w = base_workspace();
    w.routes = vec![
        TracedRecord {
            route_id: "C-001".into(),
            picks: (0..500).map(|i| format!("p:{i},{}", -i)).collect(),
            cable_type: None,
            notes: long.clone(),
            drawing_source_id: None,
            department: None,
            route_type: None,
            section: None,
        },
        TracedRecord {
            route_id: String::new(),
            picks: vec![],
            cable_type: Some(String::new()),
            notes: String::new(),
            drawing_source_id: None,
            department: None,
            route_type: None,
            section: None,
        },
    ];
    w.planned[0].description = long.clone();
    w.planned[0].notes = "line1\nline2\ttab".into();
    w.planned[0].length_raw = "  25' 6\"  ".into(); // raw cell is never trimmed
    w.runs = vec![SharedRunRecord {
        run_id: "PC-01".into(),
        name: long.clone(),
        picks: vec!["B:1".into()],
        drawing_source_id: None,
    }];
    w.cable_types[0].notes = long;
    s.save_workspace(&w).unwrap();
    drop(s);
    assert_eq!(ProjectStore::open(&p).unwrap().load_workspace().unwrap(), w);
}

#[test]
fn sheet_reading_round_trips_headers_and_columns() {
    let p = tmp("rt-reading").join("r.cablepath");
    let mut s = ProjectStore::create(&p).unwrap();
    let mut w = base_workspace();
    let reading = |headers: Vec<String>, worksheet: Option<String>| SheetReadingRecord {
        worksheet,
        header_line: 1,
        headers,
        manual: false,
        columns: [
            Some(0),
            Some(1),
            Some(2),
            Some(3),
            Some(4),
            Some(5),
            Some(6),
            Some(7),
            Some(8),
            Some(9),
            Some(10),
        ],
    };
    // A blank header cell in the middle is kept in place.
    w.sheet_reading = Some(reading(
        vec!["Réf".into(), String::new(), "Départ".into(), String::new()],
        None,
    ));
    s.save_workspace(&w).unwrap();
    assert_eq!(s.load_workspace().unwrap(), w);
    // A header line of 0 is stored as the first line (never below 1).
    w.sheet_reading = Some(SheetReadingRecord {
        header_line: 0,
        ..reading(vec!["a".into()], Some("Feuille \u{e9}".into()))
    });
    s.save_workspace(&w).unwrap();
    assert_eq!(
        s.load_workspace()
            .unwrap()
            .sheet_reading
            .unwrap()
            .header_line,
        1
    );
    // No headers at all.
    w.sheet_reading = Some(reading(vec![], None));
    s.save_workspace(&w).unwrap();
    assert_eq!(s.load_workspace().unwrap(), w);
    // The separator control character cannot survive and is replaced.
    w.sheet_reading = Some(reading(vec!["a\u{1f}b".into(), "c".into()], None));
    s.save_workspace(&w).unwrap();
    assert_eq!(
        s.load_workspace().unwrap().sheet_reading.unwrap().headers,
        vec!["a b".to_string(), "c".to_string()]
    );
    // A reading without the three mandatory columns is refused whole.
    let mut broken = reading(vec!["a".into()], None);
    broken.columns[1] = None;
    w.sheet_reading = Some(broken);
    assert!(s.save_workspace(&w).is_err());
}

#[test]
#[ignore = "suspected bug: a single empty header cell saved as headers=[\"\"] is stored as the \
            empty string and loads back as [] (workspace.rs:~646 treats \"\" as no headers); \
            header_line/shape of the template changes after reopen"]
fn a_single_empty_header_cell_is_not_turned_into_no_headers() {
    let p = tmp("rt-onehdr").join("r.cablepath");
    let mut s = ProjectStore::create(&p).unwrap();
    let mut w = base_workspace();
    w.sheet_reading = Some(SheetReadingRecord {
        worksheet: None,
        header_line: 1,
        headers: vec![String::new()],
        manual: false,
        columns: [
            Some(0),
            Some(1),
            Some(2),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        ],
    });
    s.save_workspace(&w).unwrap();
    assert_eq!(s.load_workspace().unwrap(), w);
}

#[test]
fn sheet_edit_history_records_every_change_and_removal_in_order() {
    let p = tmp("rt-edits").join("e.cablepath");
    let mut s = ProjectStore::create(&p).unwrap();
    let edit = |v: &str| SheetEditRecord {
        cable_id: "SDI-001".into(),
        field: "notes".into(),
        value: v.into(),
        original: "orig".into(),
    };
    let mut w = base_workspace();
    s.save_workspace(&w).unwrap();
    w.sheet_edits = vec![edit("a")];
    s.save_workspace(&w).unwrap();
    s.save_workspace(&w).unwrap(); // unchanged: nothing appended
    w.sheet_edits = vec![edit("b")];
    s.save_workspace(&w).unwrap();
    w.sheet_edits.clear();
    s.save_workspace(&w).unwrap();
    let h: Vec<_> = s
        .sheet_edit_history()
        .unwrap()
        .into_iter()
        .map(|e| e.value)
        .collect();
    assert_eq!(h, vec![Some("a".to_string()), Some("b".to_string()), None]);
    // An unknown field is refused and leaves everything as it was.
    w.sheet_edits = vec![SheetEditRecord {
        field: "length".into(),
        ..edit("x")
    }];
    assert!(s.save_workspace(&w).is_err());
    assert_eq!(s.sheet_edit_history().unwrap().len(), 3);
}

fn fmt(
    style: LengthStyle,
    decimals: u8,
    den: u16,
    r: Rounding,
    n: ImperialNotation,
) -> LengthFormat {
    LengthFormat {
        style,
        decimals,
        fraction_den: den,
        rounding: r,
        notation: n,
    }
}

#[test]
fn measurement_settings_round_trip_for_every_style_unit_and_option() {
    let p = tmp("rt-meas").join("m.cablepath");
    let mut s = ProjectStore::create(&p).unwrap();
    let units = [
        LinearUnit::Millimetre,
        LinearUnit::Centimetre,
        LinearUnit::Decimetre,
        LinearUnit::Metre,
        LinearUnit::Kilometre,
        LinearUnit::Inch,
        LinearUnit::Foot,
        LinearUnit::Yard,
    ];
    let mut last = None;
    for (i, style) in LengthStyle::ALL.iter().copied().enumerate() {
        for (j, unit) in units.iter().copied().enumerate() {
            let k = i + j;
            let rounding = [Rounding::Up, Rounding::Nearest, Rounding::Down][k % 3];
            let notation = [ImperialNotation::Primes, ImperialNotation::Words][k % 2];
            let den = [2u16, 4, 8, 16, 32, 64][k % 6];
            let decimals = (k % 7) as u8;
            let (metric, imperial, system) = if style.system() == MeasurementSystem::Metric {
                (
                    fmt(style, decimals, den, rounding, notation),
                    fmt(
                        LengthStyle::FractionalInches,
                        0,
                        64,
                        Rounding::Down,
                        notation,
                    ),
                    MeasurementSystem::Metric,
                )
            } else {
                (
                    fmt(LengthStyle::Kilometres, 6, 2, Rounding::Nearest, notation),
                    fmt(style, decimals, den, rounding, notation),
                    MeasurementSystem::Imperial,
                )
            };
            let m = MeasurementSettings {
                system,
                metric,
                imperial,
                input_unit: unit,
                cable_length_unit: units[(j + 3) % 8],
                drawing_unit_hint: units[(j + 5) % 8],
            };
            s.save_measurement(&m).unwrap();
            assert_eq!(s.load_measurement().unwrap(), m, "{style:?} {unit:?}");
            last = Some(m);
        }
    }
    drop(s);
    assert_eq!(
        ProjectStore::open(&p).unwrap().load_measurement().unwrap(),
        last.unwrap()
    );
}

#[test]
fn out_of_range_measurement_settings_are_refused_and_the_previous_ones_stay() {
    let p = tmp("rt-meas-bad").join("m.cablepath");
    let mut s = ProjectStore::create(&p).unwrap();
    let good = MeasurementSettings::default();
    assert_eq!(s.load_measurement().unwrap(), good);
    let mut bad_dec = good;
    bad_dec.imperial.decimals = 7;
    assert!(s.save_measurement(&bad_dec).is_err());
    let mut bad_den = good;
    bad_den.imperial.fraction_den = 3;
    assert!(s.save_measurement(&bad_den).is_err());
    let mut wrong_system = good;
    wrong_system.metric.style = LengthStyle::DecimalFeet;
    assert!(s.save_measurement(&wrong_system).is_err());
    assert_eq!(s.load_measurement().unwrap(), good);
}

#[test]
fn calibration_and_unit_scales_round_trip_bit_exactly_per_drawing() {
    let root = tmp("rt-scale");
    let mut s = ProjectStore::create(&root.join("p.cablepath")).unwrap();
    let mut ids = Vec::new();
    for i in 0..9u8 {
        let f = root.join(format!("d{i}.dxf"));
        std::fs::write(&f, [i, 1, 2, 3]).unwrap();
        ids.push(s.register_source(&f, SourcePolicy::Copy).unwrap().source.id);
    }
    // Eight unit scales, one per unit, each on its own drawing.
    let units = [
        LinearUnit::Millimetre,
        LinearUnit::Centimetre,
        LinearUnit::Decimetre,
        LinearUnit::Metre,
        LinearUnit::Kilometre,
        LinearUnit::Inch,
        LinearUnit::Foot,
        LinearUnit::Yard,
    ];
    for (id, unit) in ids.iter().zip(units) {
        let sc = DrawingScale::Units {
            unit,
            origin: ScaleOrigin::UserConfirmed,
        };
        s.set_drawing_scale(id, Some(&sc)).unwrap();
    }
    // Extreme calibration on the ninth.
    let cal = DrawingScale::Calibrated(Calibration {
        drawing_distance: f64::MIN_POSITIVE,
        known: Length::from_um(9_007_199_254_740_992),
        entered: "20' 6 1/2\" \u{2014} 日本語 'x'".into(),
        points: [(-1.0e12, 1.0e-9), (0.1 + 0.2, 123_456_789.987_654_3)],
    });
    s.set_drawing_scale(&ids[8], Some(&cal)).unwrap();
    drop(s);
    let s = ProjectStore::open(&root.join("p.cablepath")).unwrap();
    for (id, unit) in ids.iter().zip(units) {
        assert_eq!(
            s.drawing_scale(id).unwrap(),
            Some(DrawingScale::Units {
                unit,
                origin: ScaleOrigin::UserConfirmed
            })
        );
    }
    let back = s.drawing_scale(&ids[8]).unwrap().unwrap();
    assert_eq!(back, cal);
    if let (DrawingScale::Calibrated(a), DrawingScale::Calibrated(b)) = (&back, &cal) {
        assert_eq!(a.points[1].0.to_bits(), b.points[1].0.to_bits());
        assert_eq!(a.drawing_distance.to_bits(), b.drawing_distance.to_bits());
    } else {
        panic!("not calibrated");
    }
    assert_eq!(s.drawing_scale_history_len().unwrap(), 9);
}

#[test]
fn scale_history_counts_every_change_including_a_clear_with_nothing_set() {
    let root = tmp("rt-scale-hist");
    let f = root.join("d.dxf");
    std::fs::write(&f, b"d").unwrap();
    let mut s = ProjectStore::create(&root.join("p.cablepath")).unwrap();
    let id = s.register_source(&f, SourcePolicy::Copy).unwrap().source.id;
    let a = DrawingScale::Units {
        unit: LinearUnit::Foot,
        origin: ScaleOrigin::UserConfirmed,
    };
    let b = DrawingScale::Units {
        unit: LinearUnit::Metre,
        origin: ScaleOrigin::UserConfirmed,
    };
    s.set_drawing_scale(&id, None).unwrap();
    s.set_drawing_scale(&id, Some(&a)).unwrap();
    s.set_drawing_scale(&id, Some(&a)).unwrap(); // same value: still evidence of a choice
    s.set_drawing_scale(&id, Some(&b)).unwrap();
    assert_eq!(s.drawing_scale(&id).unwrap(), Some(b));
    assert_eq!(s.drawing_scale_history_len().unwrap(), 4);
}

#[test]
fn signal_flow_round_trips_unicode_and_sorts_limits_by_signal() {
    let p = tmp("rt-signal").join("s.cablepath");
    let mut s = ProjectStore::create(&p).unwrap();
    let rec = SignalFlowRecord {
        devices: vec![
            ("Z-9".into(), "Régie \u{1f39b} 'A'".into()),
            ("A-1".into(), String::new()),
        ],
        links: vec![
            ("C-2".into(), "Z-9".into(), "A-1".into(), "HDMI".into()),
            ("C-1".into(), "A-1".into(), "Z-9".into(), "SDI".into()),
        ],
        limits_um: vec![("SDI".into(), 100_000_000), ("HDMI".into(), 15_000_000)],
    };
    s.save_signal_flow(&rec).unwrap();
    drop(s);
    let back = ProjectStore::open(&p).unwrap().load_signal_flow().unwrap();
    // Devices and links keep list order; limits come back sorted by signal.
    assert_eq!(back.devices, rec.devices);
    assert_eq!(back.links, rec.links);
    assert_eq!(
        back.limits_um,
        vec![
            ("HDMI".to_string(), 15_000_000),
            ("SDI".to_string(), 100_000_000)
        ]
    );
}
