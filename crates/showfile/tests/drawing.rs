//! Integer geometry for layer clash flags. Pure.
use cablepath_showfile::drawing::*;

fn p(x: i64, y: i64) -> Pt {
    Pt { x_um: x, y_um: y }
}

#[test]
fn distance_is_exact_integer_maths() {
    assert_eq!(distance_um(p(0, 0), p(3_000, 4_000)), 5_000);
    assert_eq!(distance_um(p(0, 0), p(1, 1)), 1, "rounded down");
    assert_eq!(distance_um(p(-5, -5), p(-5, -5)), 0);
    // huge coordinates do not overflow
    assert_eq!(
        distance_um(p(i64::MIN / 2, 0), p(i64::MAX / 2, 0)),
        i64::MAX
    );
}

#[test]
fn clash_is_inclusive_and_symmetric() {
    assert!(is_clash(p(0, 0), p(3_000, 4_000), 5_000));
    assert!(!is_clash(p(0, 0), p(3_000, 4_000), 4_999));
    assert!(is_clash(p(3_000, 4_000), p(0, 0), 5_000));
    assert!(is_clash(p(0, 0), p(0, 0), 0), "same spot always clashes");
    assert!(!is_clash(p(i64::MIN, 0), p(i64::MAX, 0), i64::MAX));
    assert!(
        !is_clash(p(0, 0), p(0, 0), -1),
        "negative tolerance never matches"
    );
}
