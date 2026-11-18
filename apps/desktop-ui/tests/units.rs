//! Imperial display (decision 2026-11-18: feet-inches to 1/16 in, rounded up).
//! Hand-calculated expectations; the engine value stays exact in micrometres.
use cablepath_desktop_ui::format::{UnitMode, format_feet_inches, format_length};

#[test]
fn exact_imperial_values_print_without_rounding() {
    assert_eq!(format_feet_inches(304_800), "1' 0\""); // 1 ft
    assert_eq!(format_feet_inches(25_400), "0' 1\""); // 1 in
    assert_eq!(format_feet_inches(15_240_000), "50' 0\""); // 50 ft stock length
    assert_eq!(format_feet_inches(12_700), "0' 0 1/2\""); // 1/2 in
    assert_eq!(format_feet_inches(0), "0' 0\"");
}

#[test]
fn metric_values_round_up_to_the_next_sixteenth() {
    // 40 m = 131.2336 ft = 131' 2.8031" -> 2 13/16" (0.8125 >= 0.8031).
    assert_eq!(format_feet_inches(40_000_000), "131' 2 13/16\"");
    // 7 m = 22.9659 ft = 22' 11.5906" -> 11 5/8" (0.625 >= 0.5906).
    assert_eq!(format_feet_inches(7_000_000), "22' 11 5/8\"");
    // 1 um is still printed as a full sixteenth, never as zero.
    assert_eq!(format_feet_inches(1), "0' 0 1/16\"");
    // 1/16 in = 1 587.5 um: 1 587 um rounds up to 1/16, 1 588 um to 2/16.
    assert_eq!(format_feet_inches(1_587), "0' 0 1/16\"");
    assert_eq!(format_feet_inches(1_588), "0' 0 1/8\"");
}

#[test]
fn twelve_inches_carry_into_a_foot() {
    // 11 15/16" + 1 um -> 12" -> 1' 0".
    assert_eq!(format_feet_inches(303_213), "1' 0\"");
}

#[test]
fn unit_modes_include_imperial() {
    assert_eq!(
        format_length(40_000_000, UnitMode::FeetInches),
        "131' 2 13/16\""
    );
    assert_eq!(
        format_length(40_000_000, UnitMode::MetresAndFeet),
        "40.000 m (131' 2 13/16\")"
    );
    assert_eq!(UnitMode::FeetInches.label(), "ft-in");
}
