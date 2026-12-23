//! The rigging document is validated, stored, reloaded and analysed. Synthetic data only.

use cablepath_app_core::ProjectWorkspace;
use cablepath_domain::Length;
use cablepath_rigging::load::{Distribution, Group, Hoist, LoadItem};
use cablepath_rigging::project::{ProjectorSetup, RiggingProject};
use cablepath_rigging::projector::{Aspect, Lens};
use std::path::PathBuf;

fn project_path(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-rig-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("synthetic.cablepath")
}

fn mm(v: i64) -> Length {
    Length::from_mm(v).unwrap()
}

fn doc() -> RiggingProject {
    RiggingProject {
        projectors: vec![ProjectorSetup {
            label: "FOH projector".into(),
            lens: Lens {
                name: "Synthetic 1.5-2.0".into(),
                throw_min_milli: 1500,
                throw_max_milli: 2000,
                shift_up_milli: Some(500),
                shift_down_milli: None,
                shift_side_milli: None,
                source: "synthetic".into(),
            },
            aspect: Aspect::SIXTEEN_NINE,
            distance: mm(7500),
            wanted_width: mm(4000),
            offset_up_um: 1_000_000,
            offset_side_um: 0,
        }],
        groups: vec![Group {
            label: "Truss A".into(),
            items: vec![LoadItem {
                label: "Fixture".into(),
                weight_g: Some(100_000),
                quantity: 1,
                position: mm(1000),
                source: "synthetic".into(),
            }],
            hoists: vec![
                Hoist {
                    label: "H1".into(),
                    position: mm(0),
                    wll_g: Some(250_000),
                },
                Hoist {
                    label: "H2".into(),
                    position: mm(4000),
                    wll_g: Some(60_000),
                },
            ],
            factor_milli: 1000,
            distribution: Distribution::Statics,
        }],
        ..Default::default()
    }
}

#[test]
fn rigging_is_validated_stored_reloaded_and_analysed() {
    let path = project_path("roundtrip");
    let mut ws = ProjectWorkspace::create(&path).unwrap();
    assert_eq!(ws.state().unwrap().rigging, None);
    assert!(ws.rigging_report().unwrap().loads.is_empty());

    assert!(ws.set_rigging(Some("not json")).is_err());
    assert!(ws.set_rigging(Some("{\"format\":99}")).is_err());
    assert_eq!(ws.state().unwrap().rigging, None);

    let json = serde_json::to_string(&doc()).unwrap();
    let st = ws.set_rigging(Some(&json)).unwrap();
    assert_eq!(st.rigging.as_deref(), Some(json.as_str()));
    drop(ws);

    let ws = ProjectWorkspace::open(&path).unwrap();
    assert_eq!(ws.state().unwrap().rigging.as_deref(), Some(json.as_str()));
    let r = ws.rigging_report().unwrap();
    assert_eq!(
        r.projectors[0].fit.as_ref().unwrap().required_throw_milli,
        1875
    );
    assert!(r.loads[0].unresolved.is_empty());
    assert_eq!(r.loads[0].reactions[0].static_g, 75_000);
    assert!(r.loads[0].notice_en.contains("engineer"));
    assert_eq!(r.engine_version, cablepath_rigging::ENGINE_VERSION);
    // 1.0 m above the axis is within 50% of a 2.25 m image.
    assert!(matches!(
        r.projectors[0].shift,
        cablepath_rigging::projector::ShiftCheck::Within { .. }
    ));

    let mut ws = ws;
    assert_eq!(ws.set_rigging(None).unwrap().rigging, None);
}
