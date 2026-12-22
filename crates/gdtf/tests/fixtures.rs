//! Reads the synthetic sample files from disk (bytes in, structs out).
//! They are invented for tests, not real products; see tests/fixtures/README.md.

use cablepath_gdtf::read_gdtf;

fn load(name: &str) -> cablepath_gdtf::FixtureType {
    let p = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    read_gdtf(&std::fs::read(p).unwrap()).unwrap()
}

#[test]
fn led_par_has_two_modes_with_hand_counted_footprints() {
    let ft = load("synthetic-led-par.gdtf");
    assert_eq!(ft.manufacturer, "Synthetic Test Co");
    assert_eq!(ft.weight_kg, Some(3.2));
    assert_eq!(ft.modes.len(), 2);
    assert_eq!(ft.modes[0].footprint_by_break.get(&1), Some(&3));
    assert_eq!(ft.modes[1].footprint_by_break.get(&1), Some(&6));
    assert_eq!(
        ft.modes[0].channels[0].attribute.as_deref(),
        Some("ColorAdd_R")
    );
    assert!(ft.warnings.is_empty(), "{:?}", ft.warnings);
}

#[test]
fn moving_head_16_bit_pan_tilt_takes_slots_1_to_4() {
    let ft = load("synthetic-moving-head.gdtf");
    let m = &ft.modes[0];
    assert_eq!(m.channels[0].offsets, vec![1, 2]);
    assert_eq!(m.channels[1].offsets, vec![3, 4]);
    assert_eq!(m.footprint_by_break.get(&1), Some(&16));
    assert_eq!(ft.weight_kg, Some(18.5));
    let power = ft
        .properties
        .iter()
        .find(|p| p.name == "PowerConsumption")
        .unwrap();
    assert_eq!(power.attrs["Value"], "650");
}
