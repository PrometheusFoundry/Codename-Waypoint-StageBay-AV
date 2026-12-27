use cablepath_liveops::remote::*;

fn slides() -> Vec<SlideRef> {
    [(1, "A", "hello"), (2, "B", "bye"), (3, "C", "")]
        .into_iter()
        .map(|(id, name, notes)| SlideRef {
            id,
            name: name.into(),
            notes: notes.into(),
        })
        .collect()
}

#[test]
fn state_shows_current_and_next_notes() {
    let s = slide_state(&slides(), None);
    assert_eq!((s.current, s.total, s.next_name.as_str()), (0, 3, "A"));
    let s = slide_state(&slides(), Some(1));
    assert_eq!(
        (s.current, s.notes.as_str(), s.next_notes.as_str()),
        (1, "hello", "bye")
    );
    let s = slide_state(&slides(), Some(3));
    assert_eq!((s.current, s.next_name.as_str()), (3, ""));
    assert_eq!(slide_state(&slides(), Some(99)).current, 0);
}

#[test]
fn steps_stop_at_both_ends() {
    let ids = [1, 2, 3];
    assert_eq!(step_target(&ids, None, true), Some(1));
    assert_eq!(step_target(&ids, None, false), None);
    assert_eq!(step_target(&ids, Some(2), true), Some(3));
    assert_eq!(step_target(&ids, Some(2), false), Some(1));
    assert_eq!(step_target(&ids, Some(3), true), None);
    assert_eq!(step_target(&ids, Some(1), false), None);
    assert_eq!(step_target(&[], None, true), None);
}

#[test]
fn only_the_page_is_public() {
    let st = slide_state(&slides(), Some(1));
    let page = respond("GET", "/", None, "SECRET22", &st);
    assert_eq!(page.status, 200);
    assert!(!page.body.contains("hello") && !page.body.contains("SECRET22"));
    for (m, p) in [("GET", "/state"), ("POST", "/next"), ("POST", "/previous")] {
        for code in [None, Some(""), Some("SECRET23"), Some("SECRET2")] {
            let r = respond(m, p, code, "SECRET22", &st);
            assert_eq!(r.status, 403, "{m} {p} {code:?}");
            assert!(r.refused_code && r.press.is_none() && !r.body.contains("hello"));
        }
    }
}

#[test]
fn the_right_code_reads_and_presses() {
    let st = slide_state(&slides(), Some(1));
    let r = respond("GET", "/state", Some("secret22"), "SECRET22", &st);
    assert!(r.status == 200 && r.body.contains("hello"));
    let r = respond("POST", "/next", Some("SECRET22"), "SECRET22", &st);
    assert_eq!(r.press, Some(Press::Next));
    // A press is a POST only, and nothing else exists.
    assert_eq!(
        respond("GET", "/next", Some("SECRET22"), "SECRET22", &st).status,
        404
    );
    assert_eq!(
        respond("POST", "/go", Some("SECRET22"), "SECRET22", &st).status,
        404
    );
}
