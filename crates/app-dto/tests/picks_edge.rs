//! Pick ids (free points and shared runs) at their edges. Synthetic.

use cablepath_app_dto::picks::*;

#[test]
fn free_points_never_print_negative_zero_or_exponents() {
    assert_eq!(free_pick_id(-0.0, -0.0004).unwrap(), "p:0,0");
    assert_eq!(free_pick_id(0.0005, -0.0005).unwrap(), "p:0.001,-0.001");
    assert_eq!(free_pick_id(1.5, 2.0).unwrap(), "p:1.5,2");
    // Large drawings (1e9 units) keep every digit and parse back.
    let id = free_pick_id(1.0e9, -2.5e9).unwrap();
    assert_eq!(id, "p:1000000000,-2500000000");
    assert_eq!(parse_free_pick(&id), Some([1.0e9, -2.5e9]));
    assert!(free_pick_id(f64::INFINITY, 0.0).is_none());
    assert!(free_pick_id(0.0, f64::NEG_INFINITY).is_none());
}

#[test]
fn free_point_parsing_is_strict_about_shape() {
    for bad in ["p:1,2,3", "p:,2", "p:1,", "p:1 2", "", "p", "v:1,2"] {
        assert_eq!(parse_free_pick(bad), None, "{bad:?}");
        assert!(!is_free_pick(bad));
    }
    assert!(is_free_pick("p:-3.25,4"));
    // The id is a fixed point of the formatter once rounded.
    let id = free_pick_id(12.3456, 7.0).unwrap();
    let [x, y] = parse_free_pick(&id).unwrap();
    assert_eq!(free_pick_id(x, y).unwrap(), id);
}

#[test]
fn run_pick_ids_round_trip_and_reject_odd_shapes() {
    for rev in [false, true] {
        let id = run_pick_id("PC-01", rev);
        assert_eq!(parse_run_pick(&id), Some(("PC-01", rev)));
    }
    for bad in ["s:PC-01:r:r", "s:PC:01", "S:PC-01", "s:", "s::r", "PC-01"] {
        assert_eq!(parse_run_pick(bad), None, "{bad:?}");
    }
}

#[test]
fn expanding_keeps_free_points_and_snaps_and_reverses_each_use() {
    let a: Vec<String> = vec!["v:1:0".into(), "p:1,1".into()];
    let lookup = |id: &str| (id == "A").then_some(a.as_slice());
    let picks: Vec<String> = vec![
        "b:9".into(),
        run_pick_id("A", false),
        run_pick_id("A", true),
        "p:5,5".into(),
    ];
    assert_eq!(
        expand_runs(&picks, lookup).unwrap(),
        ["b:9", "v:1:0", "p:1,1", "p:1,1", "v:1:0", "p:5,5"]
    );
    // No runs: the list is returned as is, even when empty.
    assert_eq!(expand_runs(&[], lookup).unwrap(), Vec::<String>::new());
    // A malformed run pick is an error naming it, not a plain snap id.
    assert_eq!(
        expand_runs(&["s:A:x:y".to_string()], lookup),
        Err("s:A:x:y".into())
    );
}

#[test]
fn runs_used_lists_each_run_once_in_first_use_order_ignoring_direction() {
    let picks: Vec<String> = ["s:B:r", "s:A", "p:1,1", "s:B", "s:A:r"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(runs_used(&picks), ["B", "A"]);
    assert!(runs_used(&[]).is_empty());
}
