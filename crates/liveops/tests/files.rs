use cablepath_liveops::*;
use cablepath_showctl::media::MediaCue;

fn media(id: i64, file: &str, armed: bool) -> CueInput {
    let m = MediaCue {
        file: file.into(),
        output: "main".into(),
        ..MediaCue::default()
    };
    CueInput {
        id,
        number: id.to_string(),
        name: String::new(),
        kind: "media".into(),
        armed,
        payload: serde_json::to_string(&m).unwrap(),
    }
}

#[test]
fn only_armed_media_with_a_file_is_listed() {
    let cues = [
        media(1, "a.mp4", true),
        media(2, "b.mp4", false),
        media(3, "  ", true),
    ];
    assert_eq!(media_files(&cues), vec![(1, "a.mp4".to_string())]);
}

#[test]
fn missing_files_are_errors_for_their_cue() {
    let cues = [media(1, "a.mp4", true), media(2, "b.mp4", true)];
    let c = missing_checks(&cues, &[(1, true), (2, false)]);
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].code, "media-missing");
    assert_eq!(c[0].cue_id, Some(2));
    assert_eq!(c[0].level, Level::Error);
}

#[test]
fn unchecked_or_unknown_cues_are_not_reported() {
    let cues = [media(1, "a.mp4", true)];
    assert!(missing_checks(&cues, &[]).is_empty());
    assert!(missing_checks(&cues, &[(9, false)]).is_empty());
}
