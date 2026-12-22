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

fn grant(person: &str, role: &str, scope: &str, dept: Option<&str>) -> GrantDto {
    GrantDto {
        person: person.into(),
        role: role.into(),
        effect: "allow".into(),
        scope: scope.into(),
        dept: dept.map(String::from),
        ..Default::default()
    }
}

#[test]
fn permissions_are_enforced_in_the_app_with_french_messages_and_stay_open_until_configured() {
    let (_d, mut w) = open();
    w.sf_create_master(&info(), "dee").unwrap();
    w.sf_seed_templates(&["audio".into(), "video".into()], "dee")
        .unwrap();
    // open show: anyone may write
    w.sf_put_record(
        &rec("amp-1", "equipment", Some("dept-audio"), None),
        "anyone",
    )
    .unwrap();

    let p = w
        .sf_add_grant(&grant("dee", "technical_director", "show", None), "dee")
        .unwrap();
    assert!(!p.open && !p.cryptographic);
    w.sf_add_grant(
        &grant("amy", "department_head", "department", Some("dept-audio")),
        "dee",
    )
    .unwrap();
    w.sf_add_grant(&grant("vic", "viewer", "show", None), "dee")
        .unwrap();

    // amy writes in her department, not in video, and cannot configure
    w.sf_put_record(&rec("amp-2", "equipment", Some("dept-audio"), None), "amy")
        .unwrap();
    let e = w
        .sf_put_record(&rec("wall-1", "led_wall", Some("dept-video"), None), "amy")
        .unwrap_err()
        .to_string();
    assert!(e.contains("amy ne peut pas modifier ceci"), "{e}");
    assert!(e.contains("par l'application seulement"), "{e}");
    assert!(
        w.sf_add_department(&DepartmentDto::default(), "amy")
            .is_err()
    );
    assert!(
        w.sf_add_grant(&grant("amy", "technical_director", "show", None), "amy")
            .is_err()
    );
    // she cannot move a record into another department either
    assert!(
        w.sf_put_record(
            &rec("amp-2", "equipment", Some("dept-video"), Some(1)),
            "amy"
        )
        .is_err()
    );
    // a viewer reads but cannot write or delete
    assert!(
        w.sf_put_record(&rec("amp-3", "equipment", Some("dept-audio"), None), "vic")
            .is_err()
    );
    assert!(w.sf_delete_record("amp-1", 1, "vic", "").is_err());
    // reads are filtered per person
    assert_eq!(w.showfile_state_for("vic").unwrap().records.len(), 2);
    assert_eq!(w.showfile_state_for("amy").unwrap().records.len(), 2);
    assert_eq!(w.showfile_state_for("stranger").unwrap().records.len(), 0);
    // the director revokes; the revoked grant stays visible
    let vid = w
        .sf_permissions()
        .unwrap()
        .grants
        .iter()
        .find(|g| g.person == "vic")
        .unwrap()
        .id;
    let p = w.sf_revoke_grant(vid, "dee").unwrap();
    assert!(
        p.grants
            .iter()
            .any(|g| g.id == vid && g.revoked_by.as_deref() == Some("dee"))
    );
    assert_eq!(w.showfile_state_for("vic").unwrap().records.len(), 0);
}

#[test]
fn a_record_write_raises_notices_and_the_inbox_acknowledges_with_permissions() {
    let (_d, mut w) = open();
    w.sf_create_master(&info(), "dee").unwrap();
    let keys: Vec<String> = ["audio", "video", "lighting", "power", "staging_rigging"]
        .map(String::from)
        .into();
    w.sf_seed_templates(&keys, "dee").unwrap();
    w.sf_add_grant(&grant("dee", "technical_director", "show", None), "dee")
        .unwrap();
    w.sf_add_grant(
        &grant("vera", "department_head", "department", Some("dept-video")),
        "dee",
    )
    .unwrap();
    w.sf_add_grant(
        &grant("alan", "department_head", "department", Some("dept-audio")),
        "dee",
    )
    .unwrap();

    // the LED wall change by video flags the other four departments
    w.sf_put_record(&rec("wall-1", "led_wall", Some("dept-video"), None), "vera")
        .unwrap();
    let all = w.sf_change_inbox("dee", None, true).unwrap();
    assert_eq!(all.open_total, 4);
    assert_eq!(all.changes.len(), 1);
    assert_eq!(all.changes[0].changed_by, "vera");

    // audio's inbox shows only audio's notice; video cannot read it
    let audio = w.sf_change_inbox("alan", Some("dept-audio"), true).unwrap();
    assert_eq!(audio.changes.len(), 1);
    assert_eq!(audio.changes[0].notices.len(), 1);
    assert_eq!(audio.changes[0].notices[0].dept_id, "dept-audio");
    assert!(w.sf_change_inbox("vera", Some("dept-audio"), true).is_err());

    // video's head cannot close audio's notice; audio's head can, once
    let nid = audio.changes[0].notices[0].id;
    let e = w
        .sf_acknowledge(nid, "acknowledged", "vera", "")
        .unwrap_err()
        .to_string();
    assert!(e.contains("vera ne peut pas accuser réception"), "{e}");
    let after = w
        .sf_acknowledge(nid, "no_impact", "alan", "pas de son sur le mur")
        .unwrap();
    assert!(
        after.changes.is_empty(),
        "closed notice leaves the open inbox"
    );
    assert!(
        w.sf_acknowledge(nid, "acknowledged", "alan", "").is_err(),
        "closed once"
    );
    assert_eq!(w.sf_change_inbox("dee", None, true).unwrap().open_total, 3);
    assert!(w.sf_acknowledge(nid, "maybe", "alan", "").is_err());
    assert!(w.sf_acknowledge(9999, "acknowledged", "alan", "").is_err());
}

#[test]
fn reports_are_written_per_scope_without_replacing_files_and_need_read_rights() {
    use cablepath_app_dto::ExportFormatDto;
    let (_d, mut w) = open();
    w.sf_create_master(&info(), "dee").unwrap();
    w.sf_seed_templates(&["audio".into(), "video".into()], "dee")
        .unwrap();
    w.sf_put_record(&rec("amp-1", "equipment", Some("dept-audio"), None), "dee")
        .unwrap();
    let at = "2026-12-21T10:00:00Z";
    let a = w
        .sf_export_report("dee", None, ExportFormatDto::Xlsx, at)
        .unwrap();
    let b = w
        .sf_export_report("dee", None, ExportFormatDto::Xlsx, at)
        .unwrap();
    assert_ne!(a.path, b.path, "second file gets a free name");
    assert!(a.size_bytes > 0 && std::path::Path::new(&a.path).exists());
    let c = w
        .sf_export_report("dee", Some("dept-audio"), ExportFormatDto::Csv, at)
        .unwrap();
    assert!(c.path.contains("rapport-dept_audio"), "{}", c.path);
    let p = w
        .sf_export_report("dee", None, ExportFormatDto::Pdf, at)
        .unwrap();
    assert!(std::fs::read(&p.path).unwrap().starts_with(b"%PDF"));
    // once grants exist, a person without Read on the show cannot export it
    w.sf_add_grant(&grant("dee", "technical_director", "show", None), "dee")
        .unwrap();
    w.sf_add_grant(
        &grant("alan", "department_head", "department", Some("dept-audio")),
        "dee",
    )
    .unwrap();
    assert!(
        w.sf_export_report("alan", None, ExportFormatDto::Csv, at)
            .is_err()
    );
    assert!(
        w.sf_export_report("alan", Some("dept-audio"), ExportFormatDto::Csv, at)
            .is_ok()
    );
    assert!(
        w.sf_export_report("alan", Some("dept-video"), ExportFormatDto::Csv, at)
            .is_err()
    );
}

#[test]
fn department_packages_move_between_projects_and_import_respects_grants() {
    // The department's own copy of the show: Master + a video record.
    let (_da, mut a) = open();
    a.sf_create_master(&info(), "td").unwrap();
    a.sf_seed_templates(&["video".into()], "td").unwrap();
    a.sf_put_record(&rec("wall-1", "led_wall", Some("dept-video"), None), "td")
        .unwrap();
    let f = a
        .sf_export_package("td", "dept-video", false, "2026-12-22T01:02:03Z")
        .unwrap();
    assert!(f.path.ends_with(".stagebay-dept") && f.size_bytes > 0);
    // Never replaces an existing package.
    let f2 = a
        .sf_export_package("td", "dept-video", false, "2026-12-22T01:02:03Z")
        .unwrap();
    assert_ne!(f.path, f2.path);

    // A viewer cannot export, nor import.
    a.sf_add_grant(&grant("td", "technical_director", "show", None), "td")
        .unwrap();
    a.sf_add_grant(&grant("vera", "viewer", "show", None), "td")
        .unwrap();
    let e = a
        .sf_export_package("ghost", "dept-video", false, "2026-12-22T01:02:04Z")
        .unwrap_err();
    assert!(!e.to_string().is_empty());

    // Another project imports it: refused for a viewer, nothing written.
    let (_db, mut b) = open();
    b.sf_create_master(&info(), "td").unwrap();
    b.sf_add_grant(&grant("td", "technical_director", "show", None), "td")
        .unwrap();
    b.sf_add_grant(&grant("vera", "viewer", "show", None), "td")
        .unwrap();
    b.sf_seed_templates(&["video".into()], "td").unwrap();
    let e = b.sf_import_package("vera", &f.path).unwrap_err();
    assert!(
        e.to_string().contains("droit") || e.to_string().contains("refus"),
        "{e}"
    );
    assert!(b.showfile_state().unwrap().records.is_empty());

    // The Technical Director imports it; a second import changes nothing.
    let r = b.sf_import_package("td", &f.path).unwrap();
    assert_eq!(r.created, vec!["wall-1".to_string()]);
    assert_eq!(r.conflicts, 0);
    let r = b.sf_import_package("td", &f.path).unwrap();
    assert!(r.created.is_empty() && r.unchanged == 1);
    assert_eq!(b.showfile_state().unwrap().records.len(), 1);
}
