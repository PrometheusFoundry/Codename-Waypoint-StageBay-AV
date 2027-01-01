//! Checked-out-by notes (ideas phase 4, S5). Synthetic data only.

use cablepath_project_store::*;

fn show() -> ProjectStore {
    let dir = std::env::temp_dir().join(format!(
        "cpav-co-{}-{}",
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
    s.put_record(&SfWrite {
        id: "wall-1",
        kind: "led_wall",
        owner_dept: Some("dept-video"),
        source_ref: None,
        payload: "{}",
        base_revision: None,
        actor: "video-head",
        note: "",
    })
    .unwrap();
    s
}

#[test]
fn a_checkout_is_advisory_logged_and_only_the_holder_gives_it_back() {
    let mut s = show();
    assert!(s.checkout_of("wall-1").unwrap().is_none());
    s.check_out("wall-1", "anna", "reworking rows").unwrap();
    s.check_out("wall-1", "anna", "").unwrap(); // again: fine
    let c = s.checkout_of("wall-1").unwrap().unwrap();
    assert_eq!(
        (c.person.as_str(), c.note.as_str()),
        ("anna", "reworking rows")
    );
    let e = s.check_out("wall-1", "ben", "").unwrap_err().to_string();
    assert!(e.contains("anna"), "{e}");
    assert!(s.check_in("wall-1", "ben").is_err());
    // Advisory: the record can still be written by someone else.
    s.put_record(&SfWrite {
        id: "wall-1",
        kind: "led_wall",
        owner_dept: Some("dept-video"),
        source_ref: None,
        payload: r#"{"rows":1}"#,
        base_revision: Some(1),
        actor: "ben",
        note: "",
    })
    .unwrap();
    assert_eq!(s.list_checkouts().unwrap().len(), 1);
    s.check_in("wall-1", "anna").unwrap();
    assert!(s.checkout_of("wall-1").unwrap().is_none());
    assert!(s.list_checkouts().unwrap().is_empty());
}

#[test]
fn taking_over_needs_a_reason_and_the_log_keeps_everyone() {
    let mut s = show();
    s.check_out("wall-1", "anna", "").unwrap();
    assert!(s.take_over("wall-1", "ben", "  ").is_err());
    s.take_over("wall-1", "ben", "anna is away").unwrap();
    assert_eq!(s.checkout_of("wall-1").unwrap().unwrap().person, "ben");
    assert!(s.check_out("nope", "ben", "").is_err(), "unknown record");
    let log = s
        .activity_timeline(&ActivityFilter {
            kind: Some("checkout".into()),
            ..Default::default()
        })
        .unwrap();
    let who: Vec<_> = log
        .iter()
        .map(|e| (e.actor.as_str(), e.detail.as_str()))
        .collect();
    assert!(who.contains(&("anna", "out")));
    assert!(who.contains(&("ben", "taken: anna is away")));
}
