//! A saved LED project must come back identical, and a negative length must be refused.
#![cfg(feature = "serde")]

use cablepath_ledwall::catalog::{panel_named, processor_named};
use cablepath_ledwall::*;

fn project() -> LedProject {
    let mut wall = Wall::new("Main Wall", 0, 16, 8);
    wall.processor = Some(1);
    wall.disabled.insert(Cell::new(2, 3));
    let mut p = LedProject {
        name: "synthetic".into(),
        panel_types: vec![panel_named("Unilumin UPAD IV 2.6").unwrap()],
        walls: vec![wall],
        processors: vec![Processor {
            id: 1,
            name: "Processor 1".into(),
            number: "1".into(),
            spec: processor_named("Tessera SX40").unwrap(),
            input_w: 4096,
            input_h: 2160,
            distros: 2,
            auto_distros: false,
            backup: false,
            port_pixels_override: 0,
            receiving_card: String::new(),
            use_fiber: false,
            fiber_backup: false,
            source: None,
            source_output: 0,
        }],
        ..Default::default()
    };
    p.cable_overrides
        .insert("d:0:0".into(), cablepath_domain::Length::from_um(6_096_000));
    p.label_templates.push(labels::cable_flag());
    p
}

#[test]
fn project_round_trips_through_json() {
    let p = project();
    let json = serde_json::to_string(&p).unwrap();
    let back: LedProject = serde_json::from_str(&json).unwrap();
    assert_eq!(back, p);
    // The report is a pure function of the project, so it round-trips too.
    assert_eq!(analyze(&back).totals, analyze(&p).totals);
}

#[test]
fn a_negative_length_is_refused() {
    let r: Result<cablepath_domain::Length, _> = serde_json::from_str("-5");
    assert!(r.is_err());
}
