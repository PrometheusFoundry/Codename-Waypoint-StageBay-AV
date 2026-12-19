//! Réglages "Sauvegardes du projet" card (spec §13). SSR.
use cablepath_app_dto::{ArchiveDto, BackupDto, RestoreDto};
use cablepath_desktop_ui::backups_ui::{BackupsCard, newest_first, size_label};
use leptos::prelude::*;

fn b(name: &str, ok: bool, problem: Option<&str>) -> BackupDto {
    BackupDto {
        file_name: name.into(),
        path: format!("C:\\P\\backups\\{name}"),
        bytes: 1_234_567,
        schema_version: ok.then_some(13),
        ok,
        problem: problem.map(str::to_string),
    }
}

fn render_full(
    open: bool,
    list: Vec<BackupDto>,
    err: Option<&str>,
    chosen: Option<&str>,
    done: Option<RestoreDto>,
) -> String {
    render_all(open, list, err, chosen, done, None)
}

fn render_all(
    open: bool,
    list: Vec<BackupDto>,
    err: Option<&str>,
    chosen: Option<&str>,
    done: Option<RestoreDto>,
    arch: Option<ArchiveDto>,
) -> String {
    view! {
        <BackupsCard open=Signal::stored(open) backups=RwSignal::new(list)
            error=RwSignal::new(err.map(str::to_string)) busy=RwSignal::new(false)
            on_backup=Callback::new(|_| {})
            restore=RwSignal::new(chosen.map(str::to_string)) dest=RwSignal::new(String::new())
            restored=RwSignal::new(done) on_restore=Callback::new(|_| {})
            archive_dest=RwSignal::new(String::new()) archived=RwSignal::new(arch)
            on_archive=Callback::new(|_| {}) />
    }
    .to_html()
}

fn render(open: bool, list: Vec<BackupDto>, err: Option<&str>) -> String {
    render_full(open, list, err, None, None)
}

#[test]
fn sizes_read_like_the_file_manager() {
    assert_eq!(size_label(512), "512 o");
    assert_eq!(size_label(48_200), "48 ko");
    assert_eq!(size_label(1_234_567), "1,2 Mo");
}

#[test]
fn newest_stamp_comes_first() {
    let l = newest_first(vec![
        b("P-20261201-1.cpbak", true, None),
        b("P-20261213-1.cpbak", true, None),
    ]);
    assert_eq!(l[0].file_name, "P-20261213-1.cpbak");
}

#[test]
fn closed_empty_listed_and_damaged_states() {
    let html = render(false, vec![], None);
    assert!(html.contains("data-testid=\"backups-closed\""));
    assert!(
        html.contains("disabled"),
        "button disabled without a project"
    );
    let html = render(true, vec![], None);
    assert!(html.contains("data-testid=\"backups-empty\"") && !html.contains("backups-closed"));
    let html = render(
        true,
        vec![
            b("P-20261213-100000.cpbak", true, None),
            b(
                "P-20261201-100000.cpbak",
                false,
                Some("int\u{e9}grit\u{e9} : mauvaise page"),
            ),
        ],
        Some("disque plein"),
    );
    assert_eq!(html.matches("data-testid=\"backup-row\"").count(), 2);
    assert!(html.contains("v\u{e9}rifi\u{e9}e") && html.contains("mauvaise page"));
    assert!(html.contains("data-ok=\"false\"") && html.contains("disque plein"));
    assert!(html.find("20261213").unwrap() < html.find("20261201").unwrap());
    // Only a verified backup can be restored.
    assert_eq!(html.matches("data-testid=\"backup-restore\"").count(), 1);
    assert!(!html.contains("backup-restore-form"));
}

#[test]
fn the_restore_form_and_result_say_what_will_happen() {
    let list = vec![b("P-20261213-100000.cpbak", true, None)];
    let html = render_full(
        true,
        list.clone(),
        None,
        Some("P-20261213-100000.cpbak"),
        None,
    );
    assert!(html.contains("data-testid=\"backup-restore-form\""));
    assert!(html.contains("le projet ouvert ne change pas"));
    assert!(html.contains("data-testid=\"backup-dest\""));
    // Empty destination: the button is disabled.
    let go = html.split("backup-restore-go").nth(1).unwrap();
    assert!(go[..go.find('>').unwrap()].contains("disabled"));
    let done = RestoreDto {
        path: "C:\\P\\R.cablepath".into(),
        copied_files: 2,
        bad_copies: 0,
    };
    let html = render_full(true, list.clone(), None, None, Some(done));
    assert!(
        html.contains("data-testid=\"backup-restored\"")
            && html.contains("2 copie(s) d'original reprise(s)")
    );
    assert!(html.contains("Ouvrez-le depuis Projets"));
    let bad = RestoreDto {
        path: "C:\\P\\R.cablepath".into(),
        copied_files: 0,
        bad_copies: 1,
    };
    let html = render_full(true, list, None, None, Some(bad));
    assert!(html.contains("1 copie(s) d'original manquante(s) ou modifi"));
}

#[test]
fn the_archive_row_is_disabled_without_a_project_and_reports_the_result() {
    let html = render(false, vec![], None);
    let btn = html.split("archive-create").nth(1).unwrap();
    assert!(btn[..btn.find('>').unwrap()].contains("disabled"));
    assert!(html.contains("data-testid=\"archive-dest\""));
    let done = ArchiveDto {
        path: "C:\\L\\P.zip".into(),
        files: 7,
        bytes: 48_200,
    };
    let html = render_all(true, vec![], None, None, None, Some(done));
    assert!(html.contains("data-testid=\"archive-done\""));
    assert!(
        html.contains("Archive v\u{e9}rifi\u{e9}e") && html.contains("7") && html.contains("48 ko")
    );
}
