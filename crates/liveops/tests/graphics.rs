use cablepath_liveops::*;
use cablepath_showctl::graphics::{LowerThird, Still};

fn cue(id: i64, kind: &str, armed: bool, payload: String) -> CueInput {
    CueInput {
        id,
        number: id.to_string(),
        name: String::new(),
        kind: kind.into(),
        armed,
        payload,
    }
}
fn codes(c: &[Check]) -> Vec<&'static str> {
    c.iter().map(|c| c.code).collect()
}

#[test]
fn a_good_lower_third_and_still_pass_without_a_name() {
    let lt = serde_json::to_string(&LowerThird::new("Ana Roy", "Directrice")).unwrap();
    let st = serde_json::to_string(&Still::new("logo.png")).unwrap();
    let c = preflight(&[cue(1, "lower_third", true, lt), cue(2, "still", true, st)]);
    assert!(c.is_empty(), "{c:?}");
}

#[test]
fn a_lower_third_without_a_name_line_is_an_error() {
    let lt = serde_json::to_string(&LowerThird::new("", "Directrice")).unwrap();
    let c = preflight(&[cue(1, "lower_third", true, lt)]);
    assert_eq!(codes(&c), ["lower-third-problem"]);
    assert_eq!(tally(&c), (1, 0));
}

#[test]
fn a_still_that_is_not_a_png_or_unreadable_is_an_error() {
    let st = serde_json::to_string(&Still::new("logo.jpg")).unwrap();
    let c = preflight(&[cue(1, "still", true, st), cue(2, "still", true, "{".into())]);
    assert_eq!(codes(&c), ["still-problem", "still-unreadable"]);
}

#[test]
fn disarmed_graphics_are_not_checked() {
    let c = preflight(&[
        cue(1, "lower_third", false, "{".into()),
        cue(
            2,
            "still",
            true,
            serde_json::to_string(&Still::new("a.png")).unwrap(),
        ),
    ]);
    assert!(c.is_empty(), "{c:?}");
}
