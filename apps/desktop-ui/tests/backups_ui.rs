//! Réglages "Sauvegardes du projet" card (spec §13). SSR.
use cablepath_app_dto::BackupDto;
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

fn render(open: bool, list: Vec<BackupDto>, err: Option<&str>) -> String {
    view! {
        <BackupsCard open=Signal::stored(open) backups=RwSignal::new(list)
            error=RwSignal::new(err.map(str::to_string)) busy=RwSignal::new(false)
            on_backup=Callback::new(|_| {}) />
    }
    .to_html()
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
    assert!(html.contains("La restauration n'est pas encore disponible"));
}
