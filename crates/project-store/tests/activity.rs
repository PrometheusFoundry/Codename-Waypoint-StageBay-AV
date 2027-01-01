//! Activity timeline (ideas phase 4, S3). Synthetic data only.

use cablepath_project_store::*;

fn show() -> ProjectStore {
    let dir = std::env::temp_dir().join(format!(
        "cpav-act-{}-{}",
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

fn kinds(e: &[ActivityEvent]) -> Vec<&str> {
    let mut k: Vec<&str> = e.iter().map(|x| x.kind.as_str()).collect();
    k.sort();
    k.dedup();
    k
}

#[test]
fn the_timeline_merges_revisions_changes_acknowledgements_and_documents() {
    let mut s = show();
    assert!(
        s.activity_timeline(&ActivityFilter::default())
            .unwrap()
            .is_empty()
    );
    s.put_record(&SfWrite {
        id: "wall-1",
        kind: "led_wall",
        owner_dept: Some("dept-video"),
        source_ref: None,
        payload: r#"{"cols":10}"#,
        base_revision: None,
        actor: "video-head",
        note: "first layout",
    })
    .unwrap();
    s.raise_pending_changes("td").unwrap();
    let id = s.list_changes(None, false).unwrap()[0].notifications[0].id;
    s.acknowledge(id, Outcome::Acknowledged, "audio-head", "ok")
        .unwrap();
    s.record_doc_generation("documentation", "src", "2027-01-01T10:00:00Z", "", 0)
        .unwrap();
    let all = s.activity_timeline(&ActivityFilter::default()).unwrap();
    assert_eq!(
        kinds(&all),
        ["acknowledged", "change", "document", "revision"]
    );
    let rev = all.iter().find(|e| e.kind == "revision").unwrap();
    assert_eq!(
        (
            rev.actor.as_str(),
            rev.subject.as_str(),
            rev.detail.as_str()
        ),
        ("video-head", "wall-1", "first layout (rev 1)")
    );
    // Filters: by actor, by kind, and the limit.
    let by_actor = s
        .activity_timeline(&ActivityFilter {
            actor: Some("audio-head".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(by_actor.len(), 1);
    assert!(by_actor[0].detail.starts_with("acknowledged"));
    let docs = s
        .activity_timeline(&ActivityFilter {
            kind: Some("document".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(docs.len(), 1);
    let one = s
        .activity_timeline(&ActivityFilter {
            limit: Some(1),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(one.len(), 1);
    // Newest first: the document stamp (fixed 2027 date) is after the rows stamped "now".
    assert!(all.windows(2).all(|w| w[0].at >= w[1].at));
}
