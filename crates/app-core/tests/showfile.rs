//! The show file through the app layer (ADR-0010 phases 1-2): create the
//! Master, seed and customise departments, write records, see French errors.
//! Synthetic data only.

use cablepath_app_core::ProjectWorkspace;
use cablepath_app_dto::showfile::*;
use std::path::PathBuf;

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-sfa-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn open() -> (PathBuf, ProjectWorkspace) {
    let dir = tmp("p").join("show.cablepath");
    let w = ProjectWorkspace::create(&dir).unwrap();
    (dir, w)
}

fn info() -> ShowInfoDto {
    ShowInfoDto {
        name: "Gala synthétique".into(),
        project_number: "P-1".into(),
        client: "Client".into(),
        venue: "Salle 710".into(),
        status: "planning".into(),
        revision: 0,
    }
}

fn rec(id: &str, kind: &str, owner: Option<&str>, base: Option<i64>) -> ShowRecordWriteDto {
    ShowRecordWriteDto {
        id: id.into(),
        kind: kind.into(),
        owner_dept: owner.map(String::from),
        payload: "{\"cols\":10}".into(),
        base_revision: base,
        ..Default::default()
    }
}

#[test]
fn an_unused_project_has_no_master_and_nothing_is_created() {
    let (_d, w) = open();
    let s = w.showfile_state().unwrap();
    assert!(!s.has_master && s.info.is_none());
    assert!(s.departments.is_empty() && s.records.is_empty());
    assert_eq!(s.templates.len(), 9, "templates are offered, not created");
}

#[test]
fn master_departments_and_records_flow_through_the_app_layer() {
    let (dir, mut w) = open();
    let s = w.sf_create_master(&info(), "td").unwrap();
    assert!(s.has_master);
    assert_eq!(s.info.as_ref().unwrap().revision, 1);
    let s = w
        .sf_seed_templates(&["video".into(), "lighting".into()], "td")
        .unwrap();
    assert_eq!(s.departments.len(), 2);
    let mut custom = DepartmentDto {
        id: "d-pyro".into(),
        key: "pyro".into(),
        name_fr: "Pyrotechnie".into(),
        name_en: "Pyrotechnics".into(),
        modules: vec!["effect".into()],
        ..Default::default()
    };
    let s = w.sf_add_department(&custom, "td").unwrap();
    assert_eq!(s.departments.len(), 3);
    custom = s
        .departments
        .iter()
        .find(|d| d.id == "d-pyro")
        .unwrap()
        .clone();
    custom.lead = "Alex".into();
    let s = w.sf_update_department(&custom, "td", "lead").unwrap();
    assert_eq!(s.departments[2].revision, 2);
    let s = w
        .sf_put_record(
            &rec("wall-1", "led_wall", Some("dept-video"), None),
            "video-head",
        )
        .unwrap();
    assert_eq!(s.records.len(), 1);
    assert_eq!(s.records[0].revision, 1);
    assert_eq!(s.summary.live_records, 1);
    assert_eq!(
        s.summary.by_department[0].key.as_deref(),
        Some("dept-video")
    );
    let s = w.sf_delete_record("wall-1", 1, "td", "oops").unwrap();
    assert!(s.records.is_empty());
    assert_eq!(s.summary.deleted_records, 1);
    let s = w
        .sf_set_department_archived("d-pyro", true, 2, "td", "")
        .unwrap();
    assert!(s.departments[2].archived);
    // survives a reopen
    drop(w);
    let w = ProjectWorkspace::open(&dir).unwrap();
    let s = w.showfile_state().unwrap();
    assert_eq!(s.departments.len(), 3);
    assert_eq!(s.info.unwrap().name, "Gala synthétique");
}

#[test]
fn refusals_are_french_and_change_nothing() {
    let (_d, mut w) = open();
    w.sf_create_master(&info(), "td").unwrap();
    w.sf_put_record(&rec("r1", "task", None, None), "td")
        .unwrap();
    w.sf_put_record(&rec("r1", "task", None, Some(1)), "td")
        .unwrap();
    let e = w
        .sf_put_record(&rec("r1", "task", None, Some(1)), "pm")
        .unwrap_err();
    let text = e.to_string();
    assert!(
        text.contains("conflit") && text.contains("révision 2"),
        "{text}"
    );
    assert_eq!(w.showfile_state().unwrap().records[0].revision, 2);
    let e = w.sf_create_master(&info(), "td").unwrap_err();
    assert!(
        e.to_string().contains("déjà un fichier de production"),
        "{e}"
    );
    let mut bad = info();
    bad.status = "nope".into();
    assert!(
        w.sf_update_info(&bad, "td", "")
            .unwrap_err()
            .to_string()
            .contains("statut")
    );
    let e = w
        .sf_put_record(&rec("r2", "Task", None, None), "td")
        .unwrap_err();
    assert!(e.to_string().contains("type invalide"), "{e}");
    let e = w
        .sf_put_record(&rec("r3", "task", Some("ghost"), None), "td")
        .unwrap_err();
    assert!(e.to_string().contains("département inconnu"), "{e}");
    assert_eq!(w.showfile_state().unwrap().records.len(), 1);
}
