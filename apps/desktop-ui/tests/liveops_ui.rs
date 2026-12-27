//! Live Operations overview (ADR-0018 phase 1): the page's view of the cue list.
use cablepath_app_dto::{CueDto, CueListDto};
use cablepath_desktop_ui::liveops_ui::checks_of;
use cablepath_liveops::Level;

fn cue(id: i64, number: &str, kind: &str, armed: bool, payload: &str) -> CueDto {
    CueDto {
        id,
        number: number.into(),
        name: format!("c{id}"),
        kind: kind.into(),
        armed,
        payload: payload.into(),
        ..CueDto::default()
    }
}

#[test]
fn empty_cue_list_is_one_error() {
    let c = checks_of(&CueListDto::default());
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].level, Level::Error);
}

#[test]
fn clean_list_has_no_findings() {
    let list = CueListDto {
        cues: vec![cue(1, "1", "lights", true, "")],
        ..CueListDto::default()
    };
    assert!(checks_of(&list).is_empty());
}

#[test]
fn media_cue_without_file_is_reported_with_its_id() {
    let list = CueListDto {
        cues: vec![cue(7, "2", "media", true, r#"{"output":"main"}"#)],
        ..CueListDto::default()
    };
    let c = checks_of(&list);
    assert_eq!(c.len(), 1, "{c:?}");
    assert_eq!(c[0].code, "media-no-file");
    assert_eq!(c[0].cue_id, Some(7));
}

#[test]
fn messages_have_english() {
    for c in checks_of(&CueListDto::default()) {
        let en = cablepath_desktop_ui::i18n_msg::to_english(&c.text);
        assert_ne!(en, c.text, "no English for {}", c.text);
    }
}

#[test]
fn missing_file_answers_become_errors() {
    use cablepath_desktop_ui::liveops_ui::{checks_with_files, files_to_check};
    let list = CueListDto {
        cues: vec![cue(
            4,
            "1",
            "media",
            true,
            r#"{"file":"a.mp4","output":"main"}"#,
        )],
        ..CueListDto::default()
    };
    assert_eq!(files_to_check(&list), vec![(4, "a.mp4".to_string())]);
    assert!(checks_with_files(&list, &[(4, true)]).is_empty());
    let c = checks_with_files(&list, &[(4, false)]);
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].code, "media-missing");
    let en = cablepath_desktop_ui::i18n_msg::to_english(&c[0].text);
    assert_ne!(en, c[0].text);
}

#[test]
fn screens_list_custom_screens_and_ignores_bad_input() {
    use cablepath_desktop_ui::liveops_ui::screens_of;
    assert!(screens_of(None).is_empty());
    assert!(screens_of(Some("not json")).is_empty());
    let mut p = cablepath_ledwall::LedProject::default();
    let mm = |v| cablepath_domain::Length::from_mm(v).expect("fits");
    p.screens.push(
        cablepath_ledwall::screen::Screen::new("Projo", mm(4000), mm(2250), 1920, 1080).unwrap(),
    );
    let rows = screens_of(Some(&serde_json::to_string(&p).unwrap()));
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (rows[0].kind, rows[0].width_px, rows[0].height_px),
        ("screen", 1920, 1080)
    );
}
