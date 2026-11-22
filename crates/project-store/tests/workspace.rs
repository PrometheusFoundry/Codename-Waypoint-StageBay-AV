//! Migration 5: the drawing workspace (picks, cable types, notes, slack
//! policies with an append-only history). Synthetic data only.

use cablepath_domain::{Approval, Length, SlackPolicy};
use cablepath_project_store::*;

fn tmp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-ws-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn policy(rev: u32, bp: u32) -> SlackPolicy {
    SlackPolicy {
        id: "SLK-SDI".into(),
        name: "Mou SDI".into(),
        percent_bp: bp,
        min: Length::from_um(914_400),
        max: Length::from_um(4_572_000),
        approval: Approval::Approved {
            by: "TD".into(),
            date: "2026-11-20".into(),
        },
        revision: rev,
    }
}

fn record() -> WorkspaceRecord {
    WorkspaceRecord {
        drawing_source_id: None,
        inventory_source_id: None,
        pullsheet_source_id: None,
        next_route_number: 4,
        planned: vec![PlannedRecord {
            cable_id: "SDI-001".into(),
            from: "RACK-01".into(),
            to: "PJ-01".into(),
            cable_type: "SDI".into(),
            length_raw: "25'".into(),
            notes: String::new(),
            sheet_row: 2,
        }],
        routes: vec![
            TracedRecord {
                route_id: "C-001".into(),
                picks: vec!["B:1A".into(), "V:2".into(), "B:2F".into()],
                cable_type: Some("SDI".into()),
                notes: "via passerelle, \"court\"".into(),
            },
            TracedRecord {
                route_id: "C-002".into(),
                picks: vec!["B:1A".into(), "B:30".into()],
                cable_type: None,
                notes: String::new(),
            },
        ],
        slack: vec![
            SlackRecord {
                family: None,
                policy: SlackPolicy {
                    id: "SLK-DEFAUT".into(),
                    name: "Mou (défaut)".into(),
                    approval: Approval::Pending,
                    ..policy(1, 1_000)
                },
            },
            SlackRecord {
                family: Some("SDI".into()),
                policy: policy(1, 1_500),
            },
        ],
    }
}

#[test]
fn a_new_project_has_an_empty_workspace_and_schema_5() {
    let dir = tmp("new").join("p.cablepath");
    let store = ProjectStore::create(&dir).unwrap();
    assert_eq!(store.schema_version().unwrap(), LATEST_SCHEMA_VERSION);
    const { assert!(LATEST_SCHEMA_VERSION >= 5) };
    assert_eq!(store.load_workspace().unwrap(), WorkspaceRecord::default());
}

#[test]
fn workspace_round_trips_after_reopen() {
    let dir = tmp("rt").join("p.cablepath");
    let mut store = ProjectStore::create(&dir).unwrap();
    store.save_workspace(&record()).unwrap();
    drop(store);
    let store = ProjectStore::open(&dir).unwrap();
    assert_eq!(store.load_workspace().unwrap(), record());
}

#[test]
fn saving_again_replaces_routes_and_appends_slack_history() {
    let dir = tmp("hist").join("p.cablepath");
    let mut store = ProjectStore::create(&dir).unwrap();
    store.save_workspace(&record()).unwrap();
    assert_eq!(store.slack_history_len().unwrap(), 2);
    // Same revisions again: nothing new in the history.
    store.save_workspace(&record()).unwrap();
    assert_eq!(store.slack_history_len().unwrap(), 2);
    // SDI revised, default removed, one route removed.
    let mut w = record();
    w.routes.pop();
    w.slack = vec![SlackRecord {
        family: Some("SDI".into()),
        policy: policy(2, 2_000),
    }];
    store.save_workspace(&w).unwrap();
    assert_eq!(store.load_workspace().unwrap(), w);
    // + SDI rev 2, + default removal.
    assert_eq!(store.slack_history_len().unwrap(), 4);
    assert_eq!(
        store.slack_revision_marks().unwrap(),
        vec![(None, 1), (Some("SDI".to_string()), 2)]
    );
}

#[test]
fn an_unknown_source_id_is_refused_and_nothing_changes() {
    let dir = tmp("fk").join("p.cablepath");
    let mut store = ProjectStore::create(&dir).unwrap();
    store.save_workspace(&record()).unwrap();
    let mut w = record();
    w.drawing_source_id = Some("SRC-000000000000".into());
    w.routes.clear();
    assert!(store.save_workspace(&w).is_err());
    assert_eq!(store.load_workspace().unwrap(), record());
}
