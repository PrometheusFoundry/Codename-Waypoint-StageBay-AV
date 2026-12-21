//! Consolidated reports (ADR-0010 phase 7). Synthetic data only.

use cablepath_project_store::*;
use cablepath_showfile::ProjectStatus;
use cablepath_showfile::report::{Lang, to_csv};

const NOW: &str = "2026-12-21T10:00:00Z";

fn show() -> ProjectStore {
    let dir = std::env::temp_dir()
        .join(format!(
            "cpav-rep-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
        .join("p");
    std::fs::create_dir_all(dir.parent().unwrap()).unwrap();
    let mut s = ProjectStore::create(&dir).unwrap();
    s.create_master(
        &ShowInfo {
            name: "Gala synthétique".into(),
            project_number: "P-001".into(),
            client: "Client X".into(),
            venue: "Salle A".into(),
            status: ProjectStatus::Prep,
        },
        "td",
    )
    .unwrap();
    let keys: Vec<&str> = cablepath_showfile::templates()
        .iter()
        .map(|t| t.key)
        .collect();
    s.seed_templates(&keys, "td").unwrap();
    s.seed_rule_templates("td").unwrap();
    s
}

fn w<'a>(id: &'a str, kind: &'a str, owner: &'a str, payload: &'a str) -> SfWrite<'a> {
    SfWrite {
        id,
        kind,
        owner_dept: Some(owner),
        source_ref: None,
        payload,
        base_revision: None,
        actor: "head",
        note: "",
    }
}

fn table<'a>(
    r: &'a cablepath_showfile::report::Report,
    prefix: &str,
) -> &'a cablepath_showfile::report::Table {
    r.tables
        .iter()
        .find(|t| t.title.starts_with(prefix))
        .unwrap_or_else(|| panic!("no table {prefix}"))
}

#[test]
fn master_report_lists_every_department_record_and_open_change() {
    let mut s = show();
    s.put_record(&w(
        "wall-1",
        "led_wall",
        "dept-video",
        r#"{"name":"Mur principal","cols":10,"rows":4}"#,
    ))
    .unwrap();
    s.put_record(&w(
        "amp-1",
        "equipment",
        "dept-audio",
        r#"{"name":"Ampli"}"#,
    ))
    .unwrap();
    s.raise_pending_changes("td").unwrap();
    let r = s.master_report(Lang::Fr, NOW).unwrap();
    assert_eq!(r.generated_at, NOW);
    assert!(r.scope.contains("Gala synthétique"));

    let recs = table(&r, "Enregistrements");
    assert_eq!(recs.rows.len(), 2);
    let wall = recs.rows.iter().find(|x| x[2] == "wall-1").unwrap();
    assert_eq!(wall[1], "led_wall");
    assert_eq!(wall[3], "Mur principal");
    assert_eq!(wall[4], "cols=10; name=Mur principal; rows=4");

    let depts = table(&r, "Départements");
    // Master row plus the 9 seeded departments
    assert_eq!(depts.rows.len(), 10);
    let audio = depts.rows.iter().find(|x| x[0] == "Audio").unwrap();
    assert_eq!((audio[4].as_str(), audio[5].as_str()), ("1", "1"));

    // 4 notifications from the wall change (audio, lighting, power, staging)
    let ch = table(&r, "Journal");
    let wall_rows = ch.rows.iter().filter(|x| x[1] == "wall-1").count();
    assert_eq!(wall_rows, 4);
    assert!(ch.rows.iter().all(|x| x[8] == "open"));
    // one report row per notification: it matches what the store says
    assert_eq!(
        ch.rows.len() as i64,
        s.coordination_summary().unwrap().open_total
    );
}

#[test]
fn acknowledged_changes_show_who_closed_them_and_the_history_stays() {
    let mut s = show();
    s.put_record(&w("wall-1", "led_wall", "dept-video", r#"{"rows":4}"#))
        .unwrap();
    s.raise_pending_changes("td").unwrap();
    let id = s.list_changes(None, false).unwrap()[0]
        .notifications
        .iter()
        .find(|n| n.dept_id == "dept-audio")
        .unwrap()
        .id;
    s.acknowledge(id, Outcome::Acknowledged, "audio-head", "ok pour le son")
        .unwrap_or_else(|_| panic!("ack"));
    let r = s.master_report(Lang::En, NOW).unwrap();
    let ch = table(&r, "Change log");
    assert_eq!(ch.rows.len(), 4);
    let audio = ch.rows.iter().find(|x| x[7] == "Audio").unwrap();
    assert_eq!(audio[8], "acknowledged");
    assert_eq!(audio[9], "audio-head");
    assert_eq!(audio[10], "ok pour le son");
}

#[test]
fn department_report_holds_only_that_departments_view() {
    let mut s = show();
    s.put_record(&w("wall-1", "led_wall", "dept-video", r#"{"rows":4}"#))
        .unwrap();
    s.put_record(&w(
        "amp-1",
        "equipment",
        "dept-audio",
        r#"{"name":"Ampli"}"#,
    ))
    .unwrap();
    s.raise_pending_changes("td").unwrap();
    let r = s.department_report("dept-audio", Lang::Fr, NOW).unwrap();
    let recs = table(&r, "Enregistrements");
    assert_eq!(recs.rows.len(), 1);
    assert_eq!(recs.rows[0][2], "amp-1");
    // audio is notified of the wall change; lighting's notices are not shown
    let ch = table(&r, "Journal");
    assert_eq!(ch.rows.len(), 1);
    assert_eq!(ch.rows[0][7], "Audio");
    assert!(
        s.department_report("dept-nope", Lang::Fr, NOW).is_err(),
        "unknown department refused"
    );
}

#[test]
fn dependencies_and_broken_references_are_reported() {
    let mut s = show();
    s.put_record(&w("wall-1", "led_wall", "dept-video", r#"{"rows":4}"#))
        .unwrap();
    s.put_record(&w("circuit-1", "circuit", "dept-power", r#"{"amps":30}"#))
        .unwrap();
    s.add_ref("circuit-1", "wall-1", "feeds", "td").unwrap();
    let r = s.master_report(Lang::Fr, NOW).unwrap();
    let deps = table(&r, "Dépendances");
    assert_eq!(deps.rows.len(), 1);
    assert_eq!(deps.rows[0][5], "ok");
    let shared = table(&r, "Ressources");
    assert_eq!(shared.rows.len(), 1);
    // deleting the target is shown, not hidden
    s.delete_record("wall-1", 1, "td", "retiré").unwrap();
    let r = s.master_report(Lang::Fr, NOW).unwrap();
    assert_eq!(table(&r, "Dépendances").rows[0][5], "target_deleted");
}

#[test]
fn csv_has_bom_crlf_and_guards_formulas() {
    let mut s = show();
    s.put_record(&w(
        "x-1",
        "equipment",
        "dept-audio",
        r#"{"name":"=HYPERLINK(\"http://x\")"}"#,
    ))
    .unwrap();
    let csv = String::from_utf8(to_csv(&s.master_report(Lang::Fr, NOW).unwrap())).unwrap();
    assert!(csv.starts_with('\u{feff}'));
    assert!(csv.contains("\r\n"));
    assert!(csv.contains("'=HYPERLINK"), "formula guarded");
    assert!(!csv.contains(",=HYPERLINK"));
}

#[test]
fn reports_without_a_master_are_refused() {
    let dir = std::env::temp_dir().join(format!("cpav-rep-nm-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let s = ProjectStore::create(&dir.join("p")).unwrap();
    assert!(s.master_report(Lang::Fr, NOW).is_err());
}
