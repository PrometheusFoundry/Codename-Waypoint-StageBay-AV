//! Run-of-show timing at its edges (SYNTHETIC). Hand-calculated.

use cablepath_timing::*;

fn cue(n: &str, d: i64) -> Cue {
    Cue {
        name: n.into(),
        duration_ms: d,
    }
}

#[test]
fn no_cues_means_no_slots_and_nothing_running() {
    let slots = schedule(5, &[]);
    assert!(slots.is_empty());
    assert_eq!(running(&slots, 5), None);
}

#[test]
fn a_show_that_crosses_midnight_keeps_counting_and_displays_wrapped() {
    // 23:30:00 start, two 45-minute cues: second one ends at 01:00:00.
    let start = parse_time_of_day("23:30").unwrap();
    let slots = schedule(start, &[cue("A", 45 * 60_000), cue("B", 45 * 60_000)]);
    assert_eq!(slots[1].start_ms, start + 45 * 60_000);
    assert_eq!(format_hms(slots[0].end_ms), "00:15:00");
    assert_eq!(format_hms(slots[1].end_ms), "01:00:00");
    // The running lookup uses the unwrapped timeline.
    let now = start + 50 * 60_000;
    let (s, left) = running(&slots, now).unwrap();
    assert_eq!((s.name.as_str(), left), ("B", 40 * 60_000));
}

#[test]
fn consecutive_markers_and_zero_length_cues_never_run() {
    let slots = schedule(0, &[cue("m1", 0), cue("m2", 0), cue("A", 1)]);
    assert_eq!(running(&slots, 0).unwrap().0.name, "A");
    assert_eq!(running(&slots, 1), None);
    // Every slot of a back-to-back schedule starts where the last ended.
    assert!(slots.windows(2).all(|w| w[0].end_ms == w[1].start_ms));
}

#[test]
fn the_start_is_inclusive_and_the_end_exclusive() {
    let slots = schedule(100, &[cue("A", 50), cue("B", 50)]);
    assert_eq!(running(&slots, 149).unwrap().0.name, "A");
    assert_eq!(running(&slots, 150).unwrap().0.name, "B");
    assert_eq!(running(&slots, 199).unwrap().1, 1);
    assert_eq!(running(&slots, 200), None);
}

#[test]
fn formatting_a_time_before_midnight_wraps_back_to_the_previous_day() {
    assert_eq!(format_hms(-1_000), "23:59:59");
    assert_eq!(format_hms(-3_600_000), "23:00:00");
    assert_eq!(format_hms(0), "00:00:00");
    // Sub-second parts are dropped, never rounded up.
    assert_eq!(format_hms(1_999), "00:00:01");
}

#[test]
fn lengths_never_print_negative_and_roll_over_to_hours() {
    assert_eq!(format_length(-5_000), "0:00");
    assert_eq!(format_length(59_999), "0:59");
    assert_eq!(format_length(3_599_000), "59:59");
    assert_eq!(format_length(3_600_000), "1:00:00");
    assert_eq!(format_length(36_000_000 + 61_000), "10:01:01");
}

#[test]
fn duration_text_boundaries() {
    assert_eq!(parse_duration(" 5 "), Some(300_000));
    assert_eq!(parse_duration("0:59"), Some(59_000));
    assert_eq!(
        parse_duration("90"),
        Some(5_400_000),
        "plain minutes may exceed 59"
    );
    assert_eq!(parse_duration("0:00:00"), Some(0));
    assert_eq!(parse_duration("999999"), Some(999_999 * 60_000));
    for bad in [
        "1000000", "1:2:60", "1::2", ":", "1:", ":30", "1.5", "1,5", "٣",
    ] {
        assert_eq!(parse_duration(bad), None, "{bad:?}");
    }
}

#[test]
fn time_of_day_boundaries() {
    assert_eq!(parse_time_of_day("0:00"), Some(0));
    assert_eq!(parse_time_of_day("23:59:59"), Some(86_399_000));
    assert_eq!(parse_time_of_day(" 7:05 "), Some(25_500_000));
    for bad in [
        "24:00:00", "23:60", "23:59:60", "7:5:", ":", "07-05", "7h05",
    ] {
        assert_eq!(parse_time_of_day(bad), None, "{bad:?}");
    }
}

#[test]
fn names_keep_accents_and_digits_but_drop_everything_else() {
    assert_eq!(
        normalize_name("  Présentation #2 — OUVERTURE!! "),
        "présentation 2 ouverture"
    );
    assert_ne!(
        normalize_name("Présentation"),
        normalize_name("Presentation")
    );
    assert_eq!(normalize_name("A_B"), normalize_name("a b"));
}
