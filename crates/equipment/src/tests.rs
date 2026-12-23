use super::*;
use cablepath_gdtf::{DmxChannel, DmxMode, Model, RawElement};

fn ft(name: &str, weight: Option<f64>) -> FixtureType {
    FixtureType {
        data_version: "1.2".into(),
        name: name.into(),
        short_name: "S".into(),
        long_name: "L".into(),
        manufacturer: "Maker".into(),
        description: String::new(),
        fixture_type_id: "ID-1".into(),
        ref_ft: String::new(),
        weight_kg: weight,
        leg_height_m: None,
        properties: vec![RawElement {
            name: "PowerConsumption".into(),
            attrs: [("Value".to_string(), "450".to_string())].into(),
        }],
        models: vec![Model {
            name: "Body".into(),
            length_m: 0.3,
            width_m: 0.25,
            height_m: 0.45,
        }],
        modes: vec![DmxMode {
            name: "Std".into(),
            geometry: "Body".into(),
            channels: vec![
                DmxChannel {
                    attribute: Some("Dimmer".into()),
                    geometry: "Body".into(),
                    raw_break: "1".into(),
                    dmx_break: Some(1),
                    raw_offset: "1".into(),
                    offsets: vec![1],
                    raw_default: String::new(),
                    raw_highlight: String::new(),
                };
                3
            ],
            footprint_by_break: [(1, 3)].into(),
        }],
        source_sha256: "aa".into(),
        warnings: vec![],
    }
}

#[test]
fn conversions_round_to_nearest_and_refuse_nonsense() {
    assert_eq!(kg_to_g(12.5), Some(12_500));
    assert_eq!(kg_to_g(0.0004), Some(0));
    assert_eq!(kg_to_g(0.0006), Some(1));
    assert_eq!(m_to_mm(0.3), Some(300));
    assert_eq!(m_to_mm(0.2504), Some(250));
    for bad in [f64::NAN, f64::INFINITY, -1.0, 1.0e12] {
        assert_eq!(kg_to_g(bad), None);
        assert_eq!(m_to_mm(bad), None);
    }
}

#[test]
fn from_gdtf_converts_units_and_keeps_raw_properties() {
    let e = from_gdtf(&ft("Spot", Some(12.5)));
    assert_eq!(e.weight_g, Some(12_500));
    assert_eq!(e.bodies[0].height_mm, 450);
    assert_eq!(e.modes[0].channel_count, 3);
    assert_eq!(e.modes[0].footprint_by_break.get(&1), Some(&3));
    // Three channels claim slot 1: the first names it, the unclaimed slots are Ch2 and Ch3.
    assert_eq!(e.modes[0].slot_names, ["Dimmer", "Ch2", "Ch3"]);
    assert_eq!(e.raw_properties[0].1["Value"], "450");
    assert!(e.id.starts_with("eq-") && e.id.len() == 19);
}

#[test]
fn unusable_weight_is_left_unset_with_a_warning() {
    let e = from_gdtf(&ft("Spot", Some(-3.0)));
    assert_eq!(e.weight_g, None);
    assert!(e.warnings.iter().any(|w| w.contains("weight")));
}

#[test]
fn id_is_stable_and_depends_on_identity_only() {
    let a = from_gdtf(&ft("Spot", Some(1.0)));
    let b = from_gdtf(&ft("Spot", Some(2.0)));
    let c = from_gdtf(&ft("Wash", Some(1.0)));
    assert_eq!(a.id, b.id);
    assert_ne!(a.id, c.id);
}

#[test]
fn diff_marks_add_unchanged_changed_and_never_deletes() {
    let stored = vec![
        from_gdtf(&ft("Spot", Some(12.5))),
        from_gdtf(&ft("Gone", Some(1.0))),
    ];
    let mut same = from_gdtf(&ft("Spot", Some(12.5)));
    same.source_sha256 = "different file hash".into(); // evidence only, not a change
    let heavier = from_gdtf(&ft("Gone", Some(2.0)));
    let new = from_gdtf(&ft("Fresh", Some(3.0)));
    let ch = diff(&stored, &[same, heavier, new]);
    assert_eq!(
        ch.iter().map(|c| c.op).collect::<Vec<_>>(),
        [Op::Unchanged, Op::Changed, Op::Add]
    );
    assert_eq!(ch[1].fields, vec!["weight_g".to_string()]);
    assert_eq!(ch.len(), 3); // stored types missing from the import are not mentioned
}

#[test]
fn duplicate_ids_in_one_import_stage_once() {
    let a = from_gdtf(&ft("Spot", Some(1.0)));
    let inc = vec![a.clone(), a.clone()];
    assert_eq!(diff(&[], &inc).len(), 1);
    assert_eq!(duplicates(&inc), vec![a.id]);
}

#[test]
fn a_type_stored_before_slot_names_still_reads_and_shows_up_as_changed() {
    let now = from_gdtf(&ft("Spot", Some(12.5)));
    let mut old = serde_json::to_value(&now).unwrap();
    for m in old["modes"].as_array_mut().unwrap() {
        m.as_object_mut().unwrap().remove("slot_names");
    }
    let stored: EquipmentType = serde_json::from_value(old).unwrap();
    assert!(stored.modes[0].slot_names.is_empty());
    let d = diff(&[stored], &[now]);
    assert_eq!(d[0].op, Op::Changed);
    assert!(
        d[0].fields.iter().any(|f| f == "modes"),
        "{:?}",
        d[0].fields
    );
}
