//! Keyboard navigation of the menu bar: the pure reducer in `menu_nav`.
use cablepath_desktop_ui::menu_nav::{Key, Pos, navigate};

/// Menu 0: three entries; menu 1: the middle one disabled; menu 2: empty;
/// menu 3: all disabled.
fn bar() -> Vec<Vec<bool>> {
    vec![
        vec![true, true, true],
        vec![true, false, true],
        vec![],
        vec![false, false],
    ]
}

#[test]
fn parse_maps_only_menu_keys() {
    assert_eq!(Key::parse("ArrowDown"), Some(Key::Down));
    assert_eq!(Key::parse(" "), Some(Key::Space));
    assert_eq!(Key::parse("Escape"), Some(Key::Escape));
    assert_eq!(Key::parse("a"), None);
    assert_eq!(Key::parse("F2"), None);
}

#[test]
fn down_from_a_title_opens_and_focuses_the_first_enabled_entry() {
    let s = navigate(Key::Down, Pos::Title(1), None, &bar());
    assert_eq!(s.open, Some(1));
    assert_eq!(s.focus, Some(Pos::Item(1, 0)));
    assert!(s.consumed);
    let s = navigate(Key::Up, Pos::Title(1), None, &bar());
    assert_eq!(s.focus, Some(Pos::Item(1, 2)));
}

#[test]
fn arrows_wrap_and_skip_disabled_entries() {
    let b = bar();
    let s = navigate(Key::Down, Pos::Item(1, 0), Some(1), &b);
    assert_eq!(s.focus, Some(Pos::Item(1, 2)), "skips the disabled middle");
    let s = navigate(Key::Down, Pos::Item(1, 2), Some(1), &b);
    assert_eq!(s.focus, Some(Pos::Item(1, 0)), "wraps to the top");
    let s = navigate(Key::Up, Pos::Item(1, 0), Some(1), &b);
    assert_eq!(s.focus, Some(Pos::Item(1, 2)), "wraps to the bottom");
    let s = navigate(Key::Up, Pos::Item(0, 1), Some(0), &b);
    assert_eq!(s.focus, Some(Pos::Item(0, 0)));
}

#[test]
fn home_and_end_jump_to_the_first_and_last_enabled_entry() {
    let b = bar();
    assert_eq!(
        navigate(Key::Home, Pos::Item(1, 2), Some(1), &b).focus,
        Some(Pos::Item(1, 0))
    );
    assert_eq!(
        navigate(Key::End, Pos::Item(0, 0), Some(0), &b).focus,
        Some(Pos::Item(0, 2))
    );
}

#[test]
fn a_menu_without_enabled_entries_keeps_the_focus_on_its_title() {
    let b = bar();
    for m in [2, 3] {
        let s = navigate(Key::Down, Pos::Title(m), None, &b);
        assert_eq!(s.open, Some(m));
        assert_eq!(s.focus, Some(Pos::Title(m)));
    }
    // A lone enabled entry stays put on Down.
    let one = vec![vec![false, true]];
    let s = navigate(Key::Down, Pos::Item(0, 1), Some(0), &one);
    assert_eq!(s.focus, Some(Pos::Item(0, 1)));
}

#[test]
fn left_and_right_wrap_between_menus_and_keep_an_open_menu_open() {
    let b = bar();
    // Closed bar: only the focus moves.
    let s = navigate(Key::Right, Pos::Title(3), None, &b);
    assert_eq!((s.open, s.focus), (None, Some(Pos::Title(0))));
    let s = navigate(Key::Left, Pos::Title(0), None, &b);
    assert_eq!((s.open, s.focus), (None, Some(Pos::Title(3))));
    // Open menu: the neighbour opens on its first enabled entry.
    let s = navigate(Key::Right, Pos::Item(0, 1), Some(0), &b);
    assert_eq!((s.open, s.focus), (Some(1), Some(Pos::Item(1, 0))));
    let s = navigate(Key::Left, Pos::Item(0, 1), Some(0), &b);
    assert_eq!((s.open, s.focus), (Some(3), Some(Pos::Title(3))));
    // Title of an open menu: same.
    let s = navigate(Key::Right, Pos::Title(0), Some(0), &b);
    assert_eq!((s.open, s.focus), (Some(1), Some(Pos::Item(1, 0))));
}

#[test]
fn home_and_end_on_a_title_go_to_the_first_and_last_menu() {
    let b = bar();
    assert_eq!(
        navigate(Key::Home, Pos::Title(2), None, &b).focus,
        Some(Pos::Title(0))
    );
    assert_eq!(
        navigate(Key::End, Pos::Title(0), None, &b).focus,
        Some(Pos::Title(3))
    );
}

#[test]
fn enter_and_space_toggle_a_menu_from_its_title() {
    let b = bar();
    for k in [Key::Enter, Key::Space] {
        let s = navigate(k, Pos::Title(0), None, &b);
        assert_eq!((s.open, s.focus), (Some(0), Some(Pos::Item(0, 0))));
        let s = navigate(k, Pos::Title(0), Some(0), &b);
        assert_eq!((s.open, s.focus), (None, Some(Pos::Title(0))));
    }
}

#[test]
fn enter_on_an_entry_is_left_to_its_click() {
    let s = navigate(Key::Enter, Pos::Item(0, 1), Some(0), &bar());
    assert_eq!(s.open, Some(0));
    assert_eq!(s.focus, None);
    assert!(!s.consumed, "the browser's click must still happen");
}

#[test]
fn escape_closes_and_returns_the_focus_to_the_title() {
    let b = bar();
    let s = navigate(Key::Escape, Pos::Item(1, 2), Some(1), &b);
    assert_eq!(
        (s.open, s.focus, s.consumed),
        (None, Some(Pos::Title(1)), true)
    );
    // From the title of an open menu.
    let s = navigate(Key::Escape, Pos::Title(1), Some(1), &b);
    assert_eq!((s.open, s.focus), (None, Some(Pos::Title(1))));
    // Nothing open and focus on a title: not ours (the page's Escape runs).
    let s = navigate(Key::Escape, Pos::Title(1), None, &b);
    assert!(!s.consumed);
    assert_eq!(s.focus, None);
}

#[test]
fn tab_closes_the_menu_without_taking_the_key() {
    let s = navigate(Key::Tab, Pos::Item(0, 0), Some(0), &bar());
    assert_eq!(s.open, None);
    assert_eq!(s.focus, None);
    assert!(!s.consumed);
}

#[test]
fn an_empty_bar_does_nothing() {
    let s = navigate(Key::Down, Pos::Title(0), None, &[]);
    assert_eq!((s.open, s.focus, s.consumed), (None, None, false));
}
