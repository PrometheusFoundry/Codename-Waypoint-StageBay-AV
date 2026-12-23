//! Migration 29: staged stock catalogue import. Synthetic items only.
use cablepath_project_store::*;

fn tmp() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-stk-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn batch(id: &str) -> ImportBatch {
    ImportBatch {
        id: id.into(),
        kind: "inventory-csv".into(),
        source_name: "synthetic.csv".into(),
        source_sha256: "abc".into(),
        created_at: "2026-12-22T12:00:00Z".into(),
    }
}

fn row(pos: i64, op: &str, id: &str, base: Option<i64>, owned: i64) -> StagedRow {
    StagedRow {
        position: pos,
        op: op.into(),
        type_id: format!("inv-{id}"),
        manufacturer: String::new(),
        name: format!("Item {id}"),
        fixture_type_id: id.into(),
        source_sha256: "abc".into(),
        base_revision: base,
        payload_json: format!("{{\"owned\":{owned}}}"),
        diff_json: "[]".into(),
        decision: "pending".into(),
    }
}

#[test]
fn staging_writes_nothing_and_apply_is_all_or_nothing() {
    let mut s = ProjectStore::create(&tmp().join("p")).unwrap();
    s.stage_stock_import(
        &batch("b1"),
        &[row(0, "add", "1", None, 3), row(1, "add", "2", None, 0)],
    )
    .unwrap();
    assert!(s.list_stock().unwrap().is_empty());
    assert!(matches!(
        s.apply_staged_stock_import("b1", "t"),
        Err(EquipmentError::Undecided(2))
    ));
    s.decide_staged_equipment_row("b1", 0, true).unwrap();
    s.decide_staged_equipment_row("b1", 1, false).unwrap();
    let sum = s
        .apply_staged_stock_import("b1", "2026-12-22T12:05:00Z")
        .unwrap();
    assert_eq!((sum.added, sum.revised, sum.skipped), (1, 0, 1));
    let l = s.list_stock().unwrap();
    assert_eq!(l.len(), 1);
    assert_eq!((l[0].product_id.as_str(), l[0].revision), ("1", 1));
    // The equipment library and its pending lookup are untouched by a stock batch.
    assert!(s.list_equipment().unwrap().is_empty());
    assert!(s.pending_equipment_batch().unwrap().is_none());
}

#[test]
fn a_change_adds_a_revision_and_a_moved_item_is_stale() {
    let mut s = ProjectStore::create(&tmp().join("p")).unwrap();
    s.stage_stock_import(&batch("b1"), &[row(0, "add", "1", None, 3)])
        .unwrap();
    s.decide_staged_equipment_row("b1", 0, true).unwrap();
    s.apply_staged_stock_import("b1", "t1").unwrap();

    s.stage_stock_import(&batch("b2"), &[row(0, "changed", "1", Some(1), 5)])
        .unwrap();
    // A second batch staged against the same revision goes stale once the first applies.
    s.stage_stock_import(&batch("b3"), &[row(0, "changed", "1", Some(1), 9)])
        .unwrap();
    s.decide_staged_equipment_row("b2", 0, true).unwrap();
    s.apply_staged_stock_import("b2", "t2").unwrap();
    s.decide_staged_equipment_row("b3", 0, true).unwrap();
    assert!(matches!(
        s.apply_staged_stock_import("b3", "t3"),
        Err(EquipmentError::Stale { .. })
    ));
    let h = s.stock_history("inv-1").unwrap();
    assert_eq!(h.len(), 2);
    assert!(h[1].data_json.contains('5'));
    // Staging a change against a wrong revision is refused up front.
    assert!(matches!(
        s.stage_stock_import(&batch("b4"), &[row(0, "changed", "1", Some(1), 1)]),
        Err(EquipmentError::Stale { .. })
    ));
}
