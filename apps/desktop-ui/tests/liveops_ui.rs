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
