//! Stage 6b: the pick list editing behind route editing (insertion cursor,
//! insert, delete, move, snap on drop). Pure list operations.
#![recursion_limit = "512"]

use cablepath_desktop_ui::pick_edit::*;

fn ids(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn picks_go_in_at_the_cursor_which_then_moves_past_them() {
    let mut p = ids(&["a", "b"]);
    // No cursor: append, cursor stays at the end.
    assert_eq!(insert(&mut p, None, "c".into()), None);
    assert_eq!(p, ids(&["a", "b", "c"]));
    // Cursor after "a": two inserts land in order between "a" and "b".
    let c = insert(&mut p, Some(1), "x".into());
    assert_eq!(c, Some(2));
    let c = insert(&mut p, c, "y".into());
    assert_eq!(c, Some(3));
    assert_eq!(p, ids(&["a", "x", "y", "b", "c"]));
    // A stale cursor past the end appends.
    let mut q = ids(&["a"]);
    assert_eq!(insert(&mut q, Some(9), "b".into()), None);
    assert_eq!(q, ids(&["a", "b"]));
}

#[test]
fn backspace_removes_the_pick_before_the_cursor() {
    let mut p = ids(&["a", "b", "c"]);
    assert_eq!(remove_before(&mut p, Some(2)), Some(1));
    assert_eq!(p, ids(&["a", "c"]));
    assert_eq!(remove_before(&mut p, None), None);
    assert_eq!(p, ids(&["a"]));
    // Cursor at the start: nothing before it.
    let mut p = ids(&["a", "b"]);
    assert_eq!(remove_before(&mut p, Some(0)), Some(0));
    assert_eq!(p, ids(&["a", "b"]));
    let mut empty: Vec<String> = Vec::new();
    assert_eq!(remove_before(&mut empty, None), None);
}

#[test]
fn alt_click_removes_a_pick_and_keeps_the_cursor_on_its_neighbours() {
    let mut p = ids(&["a", "b", "c", "d"]);
    // Cursor between "c" and "d"; removing "a" shifts it left.
    assert_eq!(remove_at(&mut p, Some(3), 0), Some(2));
    assert_eq!(p, ids(&["b", "c", "d"]));
    // Removing after the cursor leaves it.
    assert_eq!(remove_at(&mut p, Some(1), 2), Some(1));
    assert_eq!(p, ids(&["b", "c"]));
    assert_eq!(remove_at(&mut p, None, 5), None);
    assert_eq!(p, ids(&["b", "c"]));
}

#[test]
fn a_drag_replaces_one_pick_and_a_click_toggles_insert_after() {
    let mut p = ids(&["a", "b", "c"]);
    assert!(replace_at(&mut p, 1, "p:1,2".into()));
    assert_eq!(p, ids(&["a", "p:1,2", "c"]));
    assert!(!replace_at(&mut p, 1, "p:1,2".into()));
    assert!(!replace_at(&mut p, 7, "z".into()));
    assert_eq!(toggle_after(3, None, 0), Some(1));
    assert_eq!(toggle_after(3, Some(1), 0), None);
    // Insert after the last pick is the end.
    assert_eq!(toggle_after(3, None, 2), None);
    assert_eq!(insertion_index(3, None), 3);
    assert_eq!(insertion_index(3, Some(9)), 3);
}

#[test]
fn a_drop_snaps_to_the_nearest_point_within_tolerance() {
    let pts = [("s1", [0.0, 0.0]), ("s2", [10.0, 0.0]), ("s3", [4.0, 0.0])];
    assert_eq!(nearest(pts, [5.0, 0.0], 2.0), Some("s3"));
    assert_eq!(nearest(pts, [9.0, 0.5], 2.0), Some("s2"));
    assert_eq!(nearest(pts, [20.0, 0.0], 2.0), None);
}

#[test]
fn a_shared_run_is_located_at_its_far_end_and_inserted_the_right_way_round() {
    use cablepath_app_dto::SharedRunDto;
    let runs = vec![SharedRunDto {
        run_id: "PC-01".into(),
        name: "FOH".into(),
        picks: vec!["a".into(), "b".into()],
        points: vec![[0.0, 0.0], [10.0, 0.0], [10.0, 5.0]],
        measured_um: Some(15_000),
        used_by: vec![],
    }];
    assert_eq!(locate("s:PC-01", &[], &runs), Some([10.0, 5.0]));
    assert_eq!(locate("s:PC-01:r", &[], &runs), Some([0.0, 0.0]));
    assert_eq!(locate("s:PC-09", &[], &runs), None);
    assert_eq!(locate("p:1,2", &[], &runs), Some([1.0, 2.0]));
    assert_eq!(
        run_points("s:PC-01:r", &runs).unwrap(),
        [[10.0, 5.0], [10.0, 0.0], [0.0, 0.0]]
    );
    // From near the far end: walk it backwards. No previous point: forwards.
    assert!(reversed_for(Some([11.0, 6.0]), &runs[0].points));
    assert!(!reversed_for(Some([-1.0, 0.0]), &runs[0].points));
    assert!(!reversed_for(None, &runs[0].points));
}

#[test]
fn a_near_miss_means_the_equipment_before_the_tray_vertex_under_it() {
    use cablepath_desktop_ui::pick_edit::near_miss;
    let pts = [("v1", [0.0, 0.0], false), ("b1", [3.0, 0.0], true)];
    assert_eq!(near_miss(pts, [1.0, 0.0], 5.0), Some("b1"));
    assert_eq!(near_miss(pts, [-4.0, 0.0], 5.0), Some("v1"));
    assert_eq!(near_miss(pts, [20.0, 0.0], 5.0), None);
}
