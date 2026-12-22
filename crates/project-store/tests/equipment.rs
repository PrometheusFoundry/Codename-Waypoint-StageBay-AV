//! Migration 27: staged equipment imports. Synthetic data only (the invented GDTF files
//! in crates/gdtf/tests/fixtures).

use cablepath_equipment::{Op, diff, from_gdtf};
use cablepath_gdtf::read_gdtf;
use cablepath_project_store::*;

fn tmp() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-eq-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn load(name: &str) -> cablepath_equipment::EquipmentType {
    let p = format!(
        "{}/../gdtf/tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    from_gdtf(&read_gdtf(&std::fs::read(p).unwrap()).unwrap())
}

/// Stage `incoming` against what the store holds now, the way the app will.
fn stage(
    store: &mut ProjectStore,
    batch_id: &str,
    incoming: &[cablepath_equipment::EquipmentType],
) -> Result<(), EquipmentError> {
    let stored: Vec<cablepath_equipment::EquipmentType> = store
        .list_equipment()
        .unwrap()
        .iter()
        .map(|r| serde_json::from_str(&r.data_json).unwrap())
        .collect();
    let revs: std::collections::BTreeMap<String, i64> = store
        .list_equipment()
        .unwrap()
        .into_iter()
        .map(|r| (r.id, r.revision))
        .collect();
    let rows: Vec<StagedRow> = diff(&stored, incoming)
        .into_iter()
        .enumerate()
        .map(|(i, c)| StagedRow {
            position: i as i64,
            op: match c.op {
                Op::Add => "add",
                Op::Changed => "changed",
                Op::Unchanged => "unchanged",
            }
            .into(),
            type_id: c.incoming.id.clone(),
            manufacturer: c.incoming.manufacturer.clone(),
            name: c.incoming.name.clone(),
            fixture_type_id: c.incoming.fixture_type_id.clone(),
            source_sha256: c.incoming.source_sha256.clone(),
            base_revision: revs.get(&c.incoming.id).copied(),
            payload_json: serde_json::to_string(&c.incoming).unwrap(),
            diff_json: serde_json::to_string(&c.fields).unwrap(),
            decision: "pending".into(),
        })
        .collect();
    store.stage_equipment_import(
        &ImportBatch {
            id: batch_id.into(),
            kind: "gdtf".into(),
            source_name: "synthetic".into(),
            source_sha256: "abc".into(),
            created_at: "2026-12-22T12:00:00Z".into(),
        },
        &rows,
    )
}

#[test]
fn staging_changes_nothing_until_rows_are_accepted_and_applied() {
    let dir = tmp().join("p");
    let mut s = ProjectStore::create(&dir).unwrap();
    let par = load("synthetic-led-par.gdtf");
    let head = load("synthetic-moving-head.gdtf");
    stage(&mut s, "b1", &[par.clone(), head.clone()]).unwrap();
    assert!(
        s.list_equipment().unwrap().is_empty(),
        "staging must not write"
    );
    assert!(matches!(
        s.apply_staged_equipment_import("b1", "t"),
        Err(EquipmentError::Undecided(2))
    ));
    s.decide_staged_equipment_row("b1", 0, true).unwrap();
    s.decide_staged_equipment_row("b1", 1, false).unwrap();
    let sum = s
        .apply_staged_equipment_import("b1", "2026-12-22T12:05:00Z")
        .unwrap();
    assert_eq!((sum.added, sum.revised, sum.skipped), (1, 0, 1));
    let lib = s.list_equipment().unwrap();
    assert_eq!(lib.len(), 1);
    assert_eq!(lib[0].id, par.id);
    assert_eq!(lib[0].revision, 1);
    assert_eq!(lib[0].source_kind, "gdtf");
    // The batch is closed: a second apply is refused.
    assert!(matches!(
        s.apply_staged_equipment_import("b1", "t"),
        Err(EquipmentError::NotStaged(_))
    ));
}

#[test]
fn same_file_again_is_unchanged_and_writes_no_revision() {
    let dir = tmp().join("p");
    let mut s = ProjectStore::create(&dir).unwrap();
    let par = load("synthetic-led-par.gdtf");
    stage(&mut s, "b1", std::slice::from_ref(&par)).unwrap();
    s.decide_staged_equipment_row("b1", 0, true).unwrap();
    s.apply_staged_equipment_import("b1", "t1").unwrap();
    stage(&mut s, "b2", std::slice::from_ref(&par)).unwrap();
    let (_, _, rows) = s.staged_equipment_import("b2").unwrap();
    assert_eq!(rows[0].op, "unchanged");
    assert_eq!(rows[0].decision, "skip");
    assert!(matches!(
        s.decide_staged_equipment_row("b2", 0, true),
        Err(EquipmentError::NothingToAccept(0))
    ));
    let sum = s.apply_staged_equipment_import("b2", "t2").unwrap();
    assert_eq!((sum.added, sum.revised, sum.skipped), (0, 0, 1));
    assert_eq!(s.equipment_history(&par.id).unwrap().len(), 1);
}

#[test]
fn a_change_adds_a_revision_and_keeps_the_old_one() {
    let dir = tmp().join("p");
    let mut s = ProjectStore::create(&dir).unwrap();
    let par = load("synthetic-led-par.gdtf");
    stage(&mut s, "b1", std::slice::from_ref(&par)).unwrap();
    s.decide_staged_equipment_row("b1", 0, true).unwrap();
    s.apply_staged_equipment_import("b1", "t1").unwrap();

    let mut heavier = par.clone();
    heavier.weight_g = Some(4000);
    stage(&mut s, "b2", &[heavier]).unwrap();
    let (_, _, rows) = s.staged_equipment_import("b2").unwrap();
    assert_eq!(rows[0].op, "changed");
    assert_eq!(rows[0].base_revision, Some(1));
    assert_eq!(rows[0].diff_json, r#"["weight_g"]"#);
    s.decide_staged_equipment_row("b2", 0, true).unwrap();
    let sum = s.apply_staged_equipment_import("b2", "t2").unwrap();
    assert_eq!((sum.added, sum.revised), (0, 1));

    let h = s.equipment_history(&par.id).unwrap();
    assert_eq!(h.len(), 2);
    assert!(
        h[0].data_json.contains("3200"),
        "revision 1 keeps the old weight"
    );
    assert!(h[1].data_json.contains("4000"));
    assert_eq!(s.list_equipment().unwrap()[0].revision, 2);
}

#[test]
fn a_stale_stage_is_refused_and_writes_nothing() {
    let dir = tmp().join("p");
    let mut s = ProjectStore::create(&dir).unwrap();
    let par = load("synthetic-led-par.gdtf");
    stage(&mut s, "b1", std::slice::from_ref(&par)).unwrap();
    s.decide_staged_equipment_row("b1", 0, true).unwrap();
    s.apply_staged_equipment_import("b1", "t1").unwrap();

    let mut a = par.clone();
    a.weight_g = Some(1);
    let mut b = par.clone();
    b.weight_g = Some(2);
    stage(&mut s, "ba", &[a]).unwrap();
    stage(&mut s, "bb", &[b]).unwrap();
    for id in ["ba", "bb"] {
        s.decide_staged_equipment_row(id, 0, true).unwrap();
    }
    s.apply_staged_equipment_import("ba", "t2").unwrap();
    let err = s.apply_staged_equipment_import("bb", "t3").unwrap_err();
    assert!(matches!(err, EquipmentError::Stale { .. }), "{err}");
    assert_eq!(s.equipment_history(&par.id).unwrap().len(), 2);
    // The refused batch is still waiting, not lost.
    let (_, status, _) = s.staged_equipment_import("bb").unwrap();
    assert_eq!(status, StagedStatus::Staged);
}

#[test]
fn discard_writes_nothing_and_ids_cannot_repeat() {
    let dir = tmp().join("p");
    let mut s = ProjectStore::create(&dir).unwrap();
    let par = load("synthetic-led-par.gdtf");
    stage(&mut s, "b1", std::slice::from_ref(&par)).unwrap();
    s.discard_staged_equipment_import("b1", "t").unwrap();
    assert!(s.list_equipment().unwrap().is_empty());
    assert!(matches!(
        stage(&mut s, "b1", &[par]),
        Err(EquipmentError::BatchExists(_))
    ));
}

#[test]
fn revisions_are_append_only_and_survive_reopen() {
    let dir = tmp().join("p");
    {
        let mut s = ProjectStore::create(&dir).unwrap();
        let par = load("synthetic-led-par.gdtf");
        stage(&mut s, "b1", &[par]).unwrap();
        s.decide_staged_equipment_row("b1", 0, true).unwrap();
        s.apply_staged_equipment_import("b1", "t1").unwrap();
    }
    let s = ProjectStore::open(&dir).unwrap();
    assert_eq!(s.list_equipment().unwrap().len(), 1);
    drop(s);
    let db = dir.join("data").join("project.sqlite");
    let conn = rusqlite::Connection::open(db).unwrap();
    let upd = conn.execute("UPDATE equipment_type_revisions SET source_kind = 'x'", []);
    assert!(upd.unwrap_err().to_string().contains("append-only"));
    let del = conn.execute("DELETE FROM equipment_type_revisions", []);
    assert!(del.unwrap_err().to_string().contains("append-only"));
}
