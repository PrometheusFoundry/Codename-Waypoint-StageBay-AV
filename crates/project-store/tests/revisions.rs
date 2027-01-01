//! Compare and revert (ideas phase 4, S4). Synthetic data only.

use cablepath_project_store::*;

fn show() -> ProjectStore {
    let dir = std::env::temp_dir().join(format!(
        "cpav-rev-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = ProjectStore::create(&dir.join("p")).unwrap();
    let keys: Vec<&str> = cablepath_showfile::templates()
        .iter()
        .map(|t| t.key)
        .collect();
    s.seed_templates(&keys, "td").unwrap();
    s.seed_rule_templates("td").unwrap();
    s
}

fn put(s: &mut ProjectStore, payload: &str, base: Option<i64>) -> i64 {
    s.put_record(&SfWrite {
        id: "wall-1",
        kind: "led_wall",
        owner_dept: Some("dept-video"),
        source_ref: None,
        payload,
        base_revision: base,
        actor: "video-head",
        note: "",
    })
    .unwrap()
}

#[test]
fn compare_preview_and_revert_never_remove_history() {
    let mut s = show();
    put(&mut s, r#"{"cols":10,"rows":4}"#, None);
    put(&mut s, r#"{"cols":10,"rows":5}"#, Some(1));
    put(&mut s, r#"{"cols":12,"rows":5}"#, Some(2));

    let d = s.diff_revisions("wall-1", 1, 3).unwrap();
    assert_eq!(
        d.iter()
            .map(|x| (x.field.as_str(), x.from.as_deref(), x.to.as_deref()))
            .collect::<Vec<_>>(),
        [
            ("cols", Some("10"), Some("12")),
            ("rows", Some("4"), Some("5"))
        ]
    );

    let p = s.preview_revert("wall-1", 1).unwrap();
    assert_eq!((p.current_revision, p.new_revision), (3, 4));
    assert_eq!(p.label, "Version 4, restored from version 1");
    assert_eq!(p.diffs.len(), 2);
    assert!(
        !p.impact.departments.is_empty(),
        "video LED change may affect other departments"
    );
    // The preview wrote nothing.
    assert_eq!(s.record_history("wall-1").unwrap().len(), 3);

    let new = s
        .revert_record("wall-1", 1, "td", "client changed their mind")
        .unwrap();
    assert_eq!(new, 4);
    let hist = s.record_history("wall-1").unwrap();
    assert_eq!(hist.len(), 4, "history only grows");
    assert_eq!(hist[3].payload, hist[0].payload);
    assert_eq!(
        hist[3].note,
        "restored from version 1: client changed their mind"
    );
    assert_eq!(
        hist[2].payload, r#"{"cols":12,"rows":5}"#,
        "old revisions untouched"
    );
    assert_eq!(hist[3].owner_dept.as_deref(), Some("dept-video"));
}

#[test]
fn bad_targets_are_refused() {
    let mut s = show();
    put(&mut s, r#"{"cols":10}"#, None);
    put(&mut s, r#"{"cols":11}"#, Some(1));
    assert!(s.preview_revert("wall-1", 2).is_err(), "already current");
    assert!(s.preview_revert("wall-1", 9).is_err(), "no such revision");
    assert!(s.preview_revert("nope", 1).is_err(), "no such record");
    s.delete_record("wall-1", 2, "td", "gone").unwrap();
    assert!(
        s.preview_revert("wall-1", 3).is_err(),
        "a deletion is not a state to restore"
    );
    // A deleted record can be brought back to a live revision.
    let n = s.revert_record("wall-1", 1, "td", "").unwrap();
    assert_eq!(n, 4);
    assert!(!s.get_record("wall-1").unwrap().unwrap().deleted);
}
