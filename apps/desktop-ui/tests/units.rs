//! Imperial display (decision 2026-11-18: feet-inches to 1/16 in, rounded up).
//! Hand-calculated expectations; the engine value stays exact in micrometres.
#![recursion_limit = "512"]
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
        "131' 2 13/16\"\u{2191}"
    );
    assert_eq!(
        format_length(40_000_000, UnitMode::FeetInchesAndMetres),
        "131' 2 13/16\"\u{2191} (40.000 m)"
    );
    assert_eq!(UnitMode::FeetInches.label(), "ft-in");
    assert_eq!(UnitMode::FeetInchesAndMetres.label(), "ft-in + m");
    // Imperial is the default, and the menu lists it first.
    assert_eq!(UnitMode::default(), UnitMode::FeetInches);
    assert_eq!(UnitMode::of(UnitMode::VIEWS[0]), UnitMode::FeetInches);
    assert_eq!(
        UnitMode::of(UnitMode::VIEWS[1]),
        UnitMode::FeetInchesAndMetres
    );
}

#[test]
fn exact_imperial_values_carry_no_rounding_marker() {
    // 50 ft = 15 240 000 um exactly; 1/16 in = 1 587.5 um, so 3 175 um = 1/8 in.
    assert_eq!(format_length(15_240_000, UnitMode::FeetInches), "50' 0\"");
    assert_eq!(format_length(3_175, UnitMode::FeetInches), "0' 0 1/8\"");
    assert_eq!(
        format_length(3_176, UnitMode::FeetInches),
        "0' 0 3/16\"\u{2191}"
    );
}

#[test]
fn compact_mode_never_mixes_systems() {
    assert_eq!(UnitMode::Both.compact(), UnitMode::Metres);
    assert_eq!(
        UnitMode::FeetInchesAndMetres.compact(),
        UnitMode::FeetInches
    );
    assert_eq!(UnitMode::FeetInches.compact(), UnitMode::FeetInches);
    assert_eq!(UnitMode::Micrometres.compact(), UnitMode::Micrometres);
}

#[test]
fn project_formats_drive_every_view() {
    use cablepath_app_dto::units::measure::{
        LengthFormat, LengthStyle, MeasurementSettings, Rounding,
    };
    use cablepath_desktop_ui::format::UnitView;
    // 24.6 m: exact values are 80' 8.5" = 80' 8 1/2" (ADR-0004).
    let um = 24_600_000;
    let mut s = MeasurementSettings::IMPERIAL;
    s.imperial = LengthFormat {
        fraction_den: 8,
        ..LengthFormat::FEET_INCHES_16
    };
    let m = UnitMode::FeetInches.with_settings(s);
    assert_eq!(format_length(um, m), "80' 8 5/8\"\u{2191}");
    s.imperial.rounding = Rounding::Down;
    assert_eq!(format_length(um, m.with_settings(s)), "80' 8 1/2\"\u{2193}");
    s.metric = LengthFormat {
        style: LengthStyle::Millimetres,
        decimals: 0,
        ..LengthFormat::METRES_MM
    };
    assert_eq!(
        format_length(um, UnitMode::Metres.with_settings(s)),
        "24600 mm"
    );
    // A metric project opens on the metric view, keeping its formats.
    let p = UnitMode::primary(MeasurementSettings::METRIC);
    assert_eq!(p.view, UnitView::Metres);
    assert_eq!(format_length(um, p), "24.600 m");
    // Compact keeps the settings and the system.
    assert_eq!(m.with_view(UnitView::FeetInchesAndMetres).compact(), m);
}

#[test]
fn view_labels_follow_the_project_styles() {
    use cablepath_app_dto::units::measure::{LengthStyle, MeasurementSettings};
    let mut s = MeasurementSettings::METRIC;
    s.metric.style = LengthStyle::Millimetres;
    s.imperial.style = LengthStyle::DecimalFeet;
    assert_eq!(UnitMode::Metres.with_settings(s).label(), "mm");
    assert_eq!(
        UnitMode::FeetInchesAndMetres.with_settings(s).label(),
        "ft + mm"
    );
    assert_eq!(UnitMode::FeetInches.label(), "ft-in");
}
