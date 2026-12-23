use cablepath_desktop_ui::last_project::{
    PATH_MAX, RECENT_MAX, from_text, list_to_text, recents, to_text, with_opened,
};

#[test]
fn the_saved_path_round_trips_with_spaces_and_accents() {
    let p = "C:\\Users\\m.ahmed\\Projets\\Salle 710 \u{e9}t\u{e9}.cablepath";
    assert_eq!(from_text(&to_text(p)).as_deref(), Some(p));
    assert_eq!(
        from_text(&to_text("  /tmp/a.cablepath  ")).as_deref(),
        Some("/tmp/a.cablepath")
    );
}

#[test]
fn an_empty_odd_or_oversized_file_means_nothing_to_reopen() {
    assert_eq!(from_text(""), None);
    assert_eq!(from_text("   \n"), None);
    assert_eq!(from_text("a\u{0}b"), None);
    assert_eq!(from_text(&"x".repeat(PATH_MAX + 1)), None);
    assert!(from_text(&"x".repeat(PATH_MAX)).is_some());
    // Only the first line counts; a BOM is ignored.
    assert_eq!(from_text("\u{feff}/p/a\n/p/b\n").as_deref(), Some("/p/a"));
}

#[test]
fn recent_projects_are_last_first_once_and_limited() {
    let mut list = Vec::new();
    for i in 0..RECENT_MAX + 3 {
        list = with_opened(&list, &format!("/p/{i}.cablepath"));
    }
    assert_eq!(list.len(), RECENT_MAX);
    list = with_opened(&list, "/p/5.cablepath");
    assert_eq!(list.len(), RECENT_MAX);
    assert_eq!(list.iter().filter(|p| *p == "/p/5.cablepath").count(), 1);
    // The saved list still opens the last project, and the one-path files of
    // earlier versions are read as a list of one.
    let text = list_to_text(&list);
    assert_eq!(from_text(&text).as_deref(), Some("/p/5.cablepath"));
    assert_eq!(recents(&text), list);
    assert_eq!(recents(&to_text("/p/a")), ["/p/a"]);
    assert_eq!(recents("/p/a\n\n/p/\u{0}b\n/p/a\n/p/c\n"), ["/p/a", "/p/c"]);
}
