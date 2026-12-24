//! A media cue whose file is missing is flagged, like QLab's "missing video file".

use cablepath_app_core::showcontrol::problems;
use cablepath_app_dto::showcontrol::media_payload;
use cablepath_app_dto::{CueDto, CueListDto};
use cablepath_showctl::media::{MediaCue, MediaKind};

fn list_with(file: &str) -> CueListDto {
    CueListDto {
        cues: vec![CueDto {
            id: 1,
            number: "1".into(),
            kind: "media".into(),
            payload: media_payload(&MediaCue::new(MediaKind::Audio, file)),
            ..CueDto::default()
        }],
        ..CueListDto::default()
    }
}

#[test]
fn a_missing_file_is_flagged_and_an_existing_one_is_not() {
    let gone = std::env::temp_dir().join("stagebay-test-no-such-file.m4a");
    let _ = std::fs::remove_file(&gone);
    let p = problems(&list_with(&gone.to_string_lossy()));
    assert_eq!(p.len(), 1);
    assert!(p[0].text.contains("introuvable"), "{}", p[0].text);

    let here = std::env::temp_dir().join(format!("stagebay-test-{}.m4a", std::process::id()));
    std::fs::write(&here, b"x").unwrap();
    let ok = problems(&list_with(&here.to_string_lossy()));
    std::fs::remove_file(&here).unwrap();
    assert!(ok.is_empty(), "{ok:?}");
}
