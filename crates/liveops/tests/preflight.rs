use cablepath_liveops::*;
use cablepath_showctl::media::MediaCue;

fn cue(id: i64, number: &str, kind: &str, armed: bool, payload: String) -> CueInput {
    CueInput {
        id,
        number: number.into(),
        name: format!("c{id}"),
        kind: kind.into(),
        armed,
        payload,
    }
}
fn media(file: &str, output: &str) -> String {
    let m = MediaCue {
        file: file.into(),
        output: output.into(),
        ..MediaCue::default()
    };
    serde_json::to_string(&m).unwrap()
}
fn codes(c: &[Check]) -> Vec<&'static str> {
    c.iter().map(|c| c.code).collect()
}

#[test]
fn empty_list_is_an_error() {
    let c = preflight(&[]);
    assert_eq!(codes(&c), ["no-cues"]);
    assert_eq!(tally(&c), (1, 0));
}

#[test]
fn nothing_armed_is_an_error() {
    let c = preflight(&[cue(1, "1", "lights", false, String::new())]);
    assert_eq!(codes(&c), ["none-armed"]);
}

#[test]
fn clean_list_has_no_findings() {
    let c = preflight(&[
        cue(1, "1", "lights", true, String::new()),
        cue(2, "2", "media", true, media("a.mp4", "main")),
    ]);
    assert!(c.is_empty(), "{c:?}");
}

#[test]
fn duplicate_numbers_warn() {
    let c = preflight(&[
        cue(1, "5", "lights", true, String::new()),
        cue(2, " 5 ", "lights", true, String::new()),
        cue(3, "", "lights", true, String::new()),
        cue(4, "", "lights", true, String::new()),
    ]);
    assert_eq!(codes(&c), ["duplicate-number"]);
    assert_eq!(c[0].cue_id, Some(1));
}

#[test]
fn media_without_file_or_output() {
    let c = preflight(&[
        cue(1, "1", "media", true, media("", "main")),
        cue(2, "2", "media", true, media("b.mp4", "")),
    ]);
    // Errors sort before warnings.
    assert_eq!(codes(&c), ["media-no-file", "media-no-output"]);
    assert_eq!(tally(&c), (1, 1));
}

#[test]
fn unreadable_media_payload_is_an_error() {
    let c = preflight(&[cue(1, "1", "media", true, "not json".into())]);
    assert_eq!(codes(&c), ["media-unreadable"]);
}

#[test]
fn disarmed_media_is_not_checked() {
    let c = preflight(&[
        cue(1, "1", "lights", true, String::new()),
        cue(2, "2", "media", false, media("", "")),
    ]);
    assert!(c.is_empty());
}
