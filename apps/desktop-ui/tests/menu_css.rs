//! Regression guard for the real-window defect where the File menu's items
//! overlapped: a later `.menu > *` rule made the dropdown `position: relative`,
//! so it sat in the flex row and its items were squeezed to 5 px.
const CSS: &str = include_str!("../style.css");

#[test]
fn no_blanket_rule_overrides_the_dropdown_position() {
    assert!(
        !CSS.contains(".menu > *"),
        "a blanket child rule beats .menu-drop"
    );
    assert!(CSS.contains(".menu > .menu-title { position: relative"));
    let drop = CSS.lines().find(|l| l.starts_with(".menu-drop {")).unwrap();
    assert!(drop.contains("position: absolute"));
}

#[test]
fn menu_items_do_not_shrink_inside_the_column() {
    let item = CSS.lines().find(|l| l.starts_with(".menu-item {")).unwrap();
    assert!(item.contains("flex: none"));
}
