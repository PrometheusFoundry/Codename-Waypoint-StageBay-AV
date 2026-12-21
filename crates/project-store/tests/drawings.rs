//! Migration 23: master plan, department layers, overlays, clashes and
//! recheck after a new original (ADR-0010 phase 5). Synthetic data only.

use cablepath_project_store::*;
use cablepath_showfile::WriteError;

fn tmp() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-draw-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn err(e: StoreError) -> WriteError {
    match e {
        StoreError::ShowFile(w) => w,
        other => panic!("expected a show file error, got {other:?}"),
    }
}

/// A project with two registered synthetic originals and three departments.
fn show() -> (std::path::PathBuf, ProjectStore, String, String) {
    let root = tmp();
    let mut s = ProjectStore::create(&root.join("p")).unwrap();
    s.seed_templates(&["audio", "video", "power"], "td")
        .unwrap();
    let a = root.join("plan-v1.dxf");
    let b = root.join("plan-v2.dxf");
    std::fs::write(&a, b"synthetic plan version 1").unwrap();
    std::fs::write(&b, b"synthetic plan version 2").unwrap();
    let ia = s.register_source(&a, SourcePolicy::Copy).unwrap().source.id;
    let ib = s.register_source(&b, SourcePolicy::Copy).unwrap().source.id;
    (root, s, ia, ib)
}

#[test]
fn master_plan_points_at_a_registered_original() {
    let (_r, mut s, a, _b) = show();
    assert_eq!(
        s.register_master_plan("plan-1", "Salle 710", &a, "td")
            .unwrap(),
        1
    );
    let p = s.get_record("plan-1").unwrap().unwrap();
    assert_eq!(
        (p.kind.as_str(), p.owner_dept),
        ("drawing_plan", None),
        "owned by Master"
    );
    assert_eq!(
        p.source_ref.as_deref(),
        Some(format!("source:{a}").as_str())
    );
    assert!(matches!(
        s.register_master_plan("plan-2", "x", "src-nope", "td")
            .unwrap_err(),
        StoreError::UnknownSource(_)
    ));
    assert_eq!(
        err(s.register_master_plan("plan-3", " ", &a, "td").unwrap_err()),
        WriteError::BlankName
    );
    assert!(s.get_record("plan-2").unwrap().is_none() && s.get_record("plan-3").unwrap().is_none());
}

#[test]
fn each_department_draws_on_its_own_layer_and_the_master_sees_all() {
    let (_r, mut s, a, _b) = show();
    s.register_master_plan("plan-1", "Salle 710", &a, "td")
        .unwrap();
    s.add_layer(
        "lay-audio",
        "plan-1",
        "dept-audio",
        "Haut-parleurs",
        "audio-head",
    )
    .unwrap();
    s.add_layer("lay-video", "plan-1", "dept-video", "Écrans", "video-head")
        .unwrap();
    s.add_layer_item(
        "spk-1",
        "lay-audio",
        1_000_000,
        2_000_000,
        "Main L",
        false,
        "audio-head",
    )
    .unwrap();
    s.add_layer_item(
        "wall-1",
        "lay-video",
        9_000_000,
        2_000_000,
        "LED wall",
        true,
        "video-head",
    )
    .unwrap();
    // an item takes its owner from the layer, not from the caller
    assert_eq!(
        s.get_record("spk-1")
            .unwrap()
            .unwrap()
            .owner_dept
            .as_deref(),
        Some("dept-audio")
    );
    let all = s.overlay("plan-1", None).unwrap();
    assert_eq!(
        all.iter().map(|i| i.item_id.as_str()).collect::<Vec<_>>(),
        ["spk-1", "wall-1"]
    );
    assert_eq!(
        (all[1].label.as_str(), all[1].shared, all[1].x_um),
        ("LED wall", true, 9_000_000)
    );
    // department view: only its own layer
    let audio = s.overlay("plan-1", Some(&["lay-audio"])).unwrap();
    assert_eq!(audio.len(), 1);
    assert_eq!(audio[0].dept.as_deref(), Some("dept-audio"));
    assert!(s.overlay("plan-1", Some(&[])).unwrap().is_empty());
    // a tombstoned item or layer leaves the overlay but not the history
    s.delete_record("spk-1", 1, "audio-head", "moved").unwrap();
    assert_eq!(s.overlay("plan-1", None).unwrap().len(), 1);
    s.delete_record("lay-video", 1, "video-head", "").unwrap();
    assert!(s.overlay("plan-1", None).unwrap().is_empty());
    assert_eq!(s.record_history("spk-1").unwrap().len(), 2);
    // bad input
    assert!(matches!(
        err(s
            .add_layer("l2", "ghost", "dept-audio", "x", "t")
            .unwrap_err()),
        WriteError::NotFound(_)
    ));
    assert!(matches!(
        err(s
            .add_layer("l3", "plan-1", "dept-ghost", "x", "t")
            .unwrap_err()),
        WriteError::UnknownDepartment(_)
    ));
    assert!(matches!(
        err(s
            .add_layer_item("i2", "ghost", 0, 0, "", false, "t")
            .unwrap_err()),
        WriteError::NotFound(_)
    ));
    assert!(
        s.add_layer_item("i3", "lay-video", 0, 0, "", false, "t")
            .is_err(),
        "deleted layer takes no items"
    );
}

#[test]
fn labels_with_quotes_and_unicode_survive() {
    let (_r, mut s, a, _b) = show();
    s.register_master_plan("plan-1", "Salle \"710\"", &a, "td")
        .unwrap();
    s.add_layer("lay", "plan-1", "dept-audio", "Câbles \\ \"test\"", "t")
        .unwrap();
    s.add_layer_item("i", "lay", 0, 0, "Régie \"A\"\nligne 2 é", false, "t")
        .unwrap();
    assert_eq!(
        s.overlay("plan-1", None).unwrap()[0].label,
        "Régie \"A\"\nligne 2 é"
    );
}

#[test]
fn a_new_original_flags_layers_for_recheck_without_touching_them() {
    let (_r, mut s, a, b) = show();
    s.register_master_plan("plan-1", "Salle 710", &a, "td")
        .unwrap();
    s.add_layer("lay-audio", "plan-1", "dept-audio", "A", "t")
        .unwrap();
    s.add_layer("lay-video", "plan-1", "dept-video", "V", "t")
        .unwrap();
    s.add_layer_item("spk-1", "lay-audio", 5, 5, "S", false, "t")
        .unwrap();
    assert!(s.layers_needing_recheck("plan-1").unwrap().is_empty());
    assert_eq!(
        s.set_plan_source("plan-1", &b, 1, "td", "plan v2").unwrap(),
        2
    );
    assert_eq!(
        s.layers_needing_recheck("plan-1").unwrap(),
        ["lay-audio", "lay-video"]
    );
    let before = s.get_record("spk-1").unwrap().unwrap();
    assert!(s.overlay("plan-1", None).unwrap()[0].layer_needs_recheck);
    // layer data is untouched
    assert_eq!(s.get_record("spk-1").unwrap().unwrap(), before);
    assert_eq!(s.get_record("lay-audio").unwrap().unwrap().revision, 1);
    // the owner confirms one layer
    s.check_layer("lay-audio", "audio-head").unwrap();
    assert_eq!(s.layers_needing_recheck("plan-1").unwrap(), ["lay-video"]);
    assert!(!s.overlay("plan-1", None).unwrap()[0].layer_needs_recheck);
    // stale base refused; a layer added now starts checked against the new original
    assert!(matches!(
        err(s.set_plan_source("plan-1", &a, 1, "td", "").unwrap_err()),
        WriteError::StaleBase { .. }
    ));
    s.add_layer("lay-power", "plan-1", "dept-power", "P", "t")
        .unwrap();
    assert_eq!(s.layers_needing_recheck("plan-1").unwrap(), ["lay-video"]);
    // going back to the first original: the layers last checked against the
    // second need a recheck; lay-video was last checked against the first
    // original itself, so it does not
    s.set_plan_source("plan-1", &a, 2, "td", "revert").unwrap();
    assert_eq!(
        s.layers_needing_recheck("plan-1").unwrap(),
        ["lay-audio", "lay-power"]
    );
    assert!(matches!(
        s.set_plan_source("plan-1", "src-nope", 3, "td", "")
            .unwrap_err(),
        StoreError::UnknownSource(_)
    ));
    assert!(matches!(
        err(s.check_layer("ghost", "t").unwrap_err()),
        WriteError::NotFound(_)
    ));
    // the plan's history shows both originals
    let h = s.record_history("plan-1").unwrap();
    assert_eq!(h.len(), 3);
    assert!(h[1].payload.contains(&b) && h[0].payload.contains(&a));
}

#[test]
fn clashes_flag_nearby_items_of_different_departments_only() {
    let (_r, mut s, a, _b) = show();
    s.register_master_plan("plan-1", "Salle 710", &a, "td")
        .unwrap();
    s.add_layer("lay-audio", "plan-1", "dept-audio", "A", "t")
        .unwrap();
    s.add_layer("lay-video", "plan-1", "dept-video", "V", "t")
        .unwrap();
    s.add_layer_item("spk-1", "lay-audio", 0, 0, "", false, "t")
        .unwrap();
    s.add_layer_item("spk-2", "lay-audio", 100, 0, "", false, "t")
        .unwrap(); // same dept: ignored
    s.add_layer_item("wall-1", "lay-video", 3_000, 4_000, "", false, "t")
        .unwrap(); // 5 mm from spk-1
    s.add_layer_item("far", "lay-video", 9_000_000, 0, "", false, "t")
        .unwrap();
    let c = s.layer_clashes("plan-1", 5_000).unwrap();
    assert_eq!(c.len(), 2, "wall-1 is within 5 mm of both audio items");
    assert_eq!(
        (c[0].a.as_str(), c[0].b.as_str(), c[0].distance_um),
        ("spk-1", "wall-1", 5_000)
    );
    assert_eq!(
        s.layer_clashes("plan-1", 4_999).unwrap().len(),
        1,
        "spk-2 is 2.9 mm away, spk-1 is 5 mm"
    );
    assert!(s.layer_clashes("plan-1", -1).unwrap().is_empty());
    assert!(matches!(
        err(s.layer_clashes("ghost", 1).unwrap_err()),
        WriteError::NotFound(_)
    ));
}

#[test]
fn layer_checks_cannot_be_rewritten() {
    let (r, mut s, a, _b) = show();
    s.register_master_plan("plan-1", "P", &a, "td").unwrap();
    s.add_layer("lay", "plan-1", "dept-audio", "A", "t")
        .unwrap();
    drop(s);
    let conn = rusqlite::Connection::open(r.join("p").join("data").join("project.sqlite")).unwrap();
    for sql in [
        "UPDATE sf_layer_check SET source_id = 'x'",
        "DELETE FROM sf_layer_check",
    ] {
        assert!(conn.execute(sql, []).is_err(), "{sql} must be refused");
    }
}
