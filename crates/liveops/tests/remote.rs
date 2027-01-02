use cablepath_liveops::remote::*;

fn slides() -> Vec<SlideRef> {
    [(1, "A", "hello"), (2, "B", "bye"), (3, "C", "")]
        .into_iter()
        .map(|(id, name, notes)| SlideRef {
            id,
            name: name.into(),
            notes: notes.into(),
            file: if id == 3 { "C:\\deck\\c.txt".into() } else { format!("C:\\deck\\{name}.png") },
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

#[test]
fn the_phone_learns_of_a_next_picture_but_never_its_path() {
    let state = slide_state(&slides(), Some(1));
    assert_eq!(state.next_file, "C:\\deck\\B.png");
    let r = respond("GET", "/state", Some("CODE"), "CODE", &state);
    assert_eq!(r.status, 200);
    assert!(r.body.contains("\"next_picture\":true"));
    assert!(!r.body.contains("deck"), "no path on the wire: {}", r.body);
    // Slide 3's file is not a picture type: no preview is offered.
    let last = slide_state(&slides(), Some(2));
    let r = respond("GET", "/state", Some("CODE"), "CODE", &last);
    assert!(r.body.contains("\"next_picture\":false"));
}

#[test]
fn the_picture_needs_the_code_and_is_only_read_by_get() {
    let state = slide_state(&slides(), Some(1));
    let no = respond("GET", "/next-picture", None, "CODE", &state);
    assert_eq!((no.status, no.picture, no.refused_code), (403, false, true));
    let ok = respond("GET", "/next-picture", Some("code"), "CODE", &state);
    assert_eq!((ok.status, ok.picture), (200, true));
    assert_eq!(respond("POST", "/next-picture", Some("CODE"), "CODE", &state).status, 404);
}

#[test]
fn picture_types_are_a_short_list() {
    assert_eq!(picture_type("x/a.JPG"), Some("image/jpeg"));
    assert_eq!(picture_type("a.webp"), Some("image/webp"));
    assert_eq!(picture_type("a.svg"), None);
    assert_eq!(picture_type("a.html"), None);
    assert_eq!(picture_type("noextension"), None);
}

#[test]
fn a_device_is_named_from_its_browser_and_nothing_else() {
    assert_eq!(device_label("Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) Safari"), "iPhone");
    assert_eq!(device_label("Mozilla/5.0 (Linux; Android 14; Pixel 8) Mobile Safari"), "Android phone");
    assert_eq!(device_label("Mozilla/5.0 (Linux; Android 14; Tab) Safari"), "Android tablet");
    assert_eq!(device_label("Mozilla/5.0 (Windows NT 10.0) Chrome"), "Windows computer");
    assert_eq!(device_label(""), "Unknown device");
    assert_eq!(device_label("curl/8"), "Unknown device");
}

#[test]
fn the_page_keeps_a_hidden_picture_hidden() {
    // `display:block` on the picture would otherwise beat the `hidden` attribute
    // and show a broken-image box when there is no preview.
    assert!(PAGE.contains("#nextpic[hidden]{display:none}"));
}
