#![cfg(feature = "serde")]
use cablepath_domain::Length;
use cablepath_ledwall::LedProject;
use cablepath_ledwall::screen::Screen;

#[test]
fn custom_screens_survive_a_save_and_an_older_file_without_them_still_loads() {
    let mut p = LedProject::default();
    let mm = |v| Length::from_mm(v).expect("fits");
    p.screens
        .push(Screen::new("Main", mm(6000), mm(3375), 1920, 1080).expect("screen"));
    let json = serde_json::to_string(&p).expect("save");
    let back: LedProject = serde_json::from_str(&json).expect("load");
    assert_eq!(back.screens, p.screens);

    // A project saved before screens existed has no `screens` key.
    let mut value: serde_json::Value = serde_json::from_str(&json).expect("json");
    value.as_object_mut().expect("object").remove("screens");
    let old: LedProject = serde_json::from_value(value).expect("old file loads");
    assert!(old.screens.is_empty());
}
