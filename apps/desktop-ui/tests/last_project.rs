use cablepath_desktop_ui::last_project::{PATH_MAX, from_text, to_text};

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
