//! Identity, physical facts and standards on a device (ADR-0021 amendment). SYNTHETIC data only.
use cablepath_gear::{Gear, Identity, Physical, Standard};

fn gear() -> Gear {
    let mut g = Gear::default();
    g.add_item("A", "Processor").unwrap();
    g.add_item("B", "Switch").unwrap();
    g
}

fn id(serial: &str, asset: &str) -> Identity {
    Identity {
        serial: serial.into(),
        asset_id: asset.into(),
        ..Default::default()
    }
}

#[test]
fn identity_is_trimmed_and_an_empty_one_clears() {
    let mut g = gear();
    g.set_identity("A", id("  SN-1 ", "")).unwrap();
    assert_eq!(
        g.item("A").unwrap().identity.as_ref().unwrap().serial,
        "SN-1"
    );
    g.set_identity("A", Identity::default()).unwrap();
    assert!(g.item("A").unwrap().identity.is_none());
}

#[test]
fn two_units_cannot_share_a_serial_or_asset_id() {
    let mut g = gear();
    g.set_identity("A", id("SN-1", "T-9")).unwrap();
    assert!(g.set_identity("B", id("sn-1", "")).is_err());
    assert!(g.set_identity("B", id("", "t-9")).is_err());
    g.set_identity("B", id("SN-2", "T-10")).unwrap();
    // the same unit may be saved again with its own values
    g.set_identity("A", id("SN-1", "T-9")).unwrap();
}

#[test]
fn unknown_item_is_refused() {
    let mut g = gear();
    assert!(g.set_identity("Z", id("x", "")).is_err());
    assert!(g.set_physical("Z", Physical::default()).is_err());
    assert!(g.set_standards("Z", vec![]).is_err());
}

#[test]
fn a_zero_size_is_refused_and_empty_clears() {
    let mut g = gear();
    for bad in [
        Physical {
            weight_g: Some(0),
            ..Default::default()
        },
        Physical {
            depth_mm: Some(0),
            ..Default::default()
        },
        Physical {
            rack_u: Some(0),
            ..Default::default()
        },
    ] {
        assert!(g.set_physical("A", bad).is_err());
    }
    assert!(g.item("A").unwrap().physical.is_none());
    let p = Physical {
        weight_g: Some(4200),
        clearance_rear_mm: Some(50),
        cooling: " front to rear ".into(),
        ..Default::default()
    };
    g.set_physical("A", p).unwrap();
    let got = g.item("A").unwrap().physical.clone().unwrap();
    assert_eq!(got.cooling, "front to rear");
    assert_eq!(got.clearance_front_mm, None, "not stated stays not stated");
    g.set_physical("A", Physical::default()).unwrap();
    assert!(g.item("A").unwrap().physical.is_none());
}

#[test]
fn standards_are_sorted_unique_and_read_from_typed_text() {
    let mut g = gear();
    g.set_standards("A", vec![Standard::Ndi, Standard::Dante, Standard::Ndi])
        .unwrap();
    assert_eq!(
        g.item("A").unwrap().standards,
        vec![Standard::Dante, Standard::Ndi]
    );
    assert_eq!(Standard::from_text(" Art-Net "), Some(Standard::ArtNet));
    assert_eq!(Standard::from_text("sACN"), Some(Standard::Sacn));
    assert_eq!(Standard::from_text("Dolby"), None);
    for s in Standard::ALL {
        assert_eq!(Standard::from_text(s.code()), Some(s));
    }
}

#[test]
fn old_saved_projects_still_load_and_new_fields_round_trip() {
    let old = r#"{"items":[{"id":"A","name":"Old","modules":[]}],"patches":[]}"#;
    let g: Gear = serde_json::from_str(old).unwrap();
    assert!(g.item("A").unwrap().identity.is_none());
    assert!(g.item("A").unwrap().standards.is_empty());
    let mut g = gear();
    g.set_identity("A", id("SN-1", "")).unwrap();
    g.set_standards("A", vec![Standard::Hdcp]).unwrap();
    let back: Gear = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
    assert_eq!(back, g);
    // nothing stated is nothing written
    let s = serde_json::to_string(&gear()).unwrap();
    assert!(!s.contains("identity") && !s.contains("standards"));
}
