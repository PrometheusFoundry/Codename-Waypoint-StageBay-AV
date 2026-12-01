//! Migration 13: reviewer acceptance of validation warnings, with an
//! append-only history. Synthetic data only.

use cablepath_project_store::*;

fn tmp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-vd-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn acceptances_are_saved_replaced_withdrawn_and_the_history_is_append_only() {
    let p = tmp("disp").join("V.cablepath");
    let mut s = ProjectStore::create(&p).unwrap();
    assert!(s.load_dispositions().unwrap().is_empty());
    s.accept_issue("W:C-1", "W", "msg 1", "Revue A", "raison 1")
        .unwrap();
    s.accept_issue("W:C-1", "W", "msg 1", "Revue B", "raison 2")
        .unwrap();
    let d = s.load_dispositions().unwrap();
    assert_eq!(d.len(), 1, "one current acceptance per issue");
    assert_eq!(
        (d[0].reviewer.as_str(), d[0].reason.as_str()),
        ("Revue B", "raison 2")
    );
    assert!(d[0].accepted_at.ends_with('Z'));

    // Blank reviewer or reason: refused by the table, nothing written.
    assert!(s.accept_issue("W:C-2", "W", "m", " ", "r").is_err());
    assert!(s.accept_issue("W:C-2", "W", "m", "R", "").is_err());
    assert_eq!(s.disposition_history().unwrap().len(), 2);

    assert!(s.withdraw_issue("W:C-1", "Revue C").unwrap());
    assert!(!s.withdraw_issue("W:C-1", "Revue C").unwrap());
    assert!(s.load_dispositions().unwrap().is_empty());
    drop(s);

    let s = ProjectStore::open(&p).unwrap();
    let h = s.disposition_history().unwrap();
    let rows: Vec<(&str, &str, &str)> = h
        .iter()
        .map(|r| (r.action.as_str(), r.reviewer.as_str(), r.reason.as_str()))
        .collect();
    assert_eq!(
        rows,
        vec![
            ("accepted", "Revue A", "raison 1"),
            ("accepted", "Revue B", "raison 2"),
            ("withdrawn", "Revue C", "raison 2"),
        ]
    );
    drop(s);
    let conn = rusqlite::Connection::open(p.join("data").join("project.sqlite")).unwrap();
    for sql in [
        "UPDATE validation_disposition_history SET reviewer = 'X'",
        "DELETE FROM validation_disposition_history",
    ] {
        let e = conn.execute(sql, []).unwrap_err();
        assert!(e.to_string().contains("append-only"), "{e}");
    }
}
