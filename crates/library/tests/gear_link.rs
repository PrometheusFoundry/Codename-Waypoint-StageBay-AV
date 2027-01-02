use cablepath_gear::{End, Gear};
use cablepath_library::Diagram;
use cablepath_library::diagram::all_sub_diagrams;
use cablepath_library::gear_link::*;

fn end(i: &str, p: &str) -> End {
    End {
        item: i.into(),
        port: p.into(),
    }
}

fn rig() -> Gear {
    let mut g = Gear::default();
    let cards = [
        ("A".to_string(), "sdi-in4".to_string()),
        ("B".to_string(), "hdmi-out4".to_string()),
    ];
    place_device(
        &mut g,
        "CAM1",
        "Cam 1",
        "gen-sdi-camera",
        Default::default(),
        Some("zoom".into()),
    )
    .unwrap();
    place_device(
        &mut g,
        "SW",
        "Switcher",
        "gen-switcher-2slot",
        cards.into(),
        None,
    )
    .unwrap();
    place_device(
        &mut g,
        "PJ",
        "Projo",
        "gen-projector",
        Default::default(),
        None,
    )
    .unwrap();
    g
}

#[test]
fn placing_builds_modules_and_survives_json() {
    let g = rig();
    let sw = g.item("SW").unwrap();
    assert_eq!(sw.modules.len(), 3);
    assert!(sw.port("A/IN1").is_some() && sw.port("B/OUT4").is_some());
    assert_eq!(sw.library.as_ref().unwrap().model, "gen-switcher-2slot");
    let back: Gear = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
    assert_eq!(back, g);
}

#[test]
fn bad_model_card_or_duplicate_id_is_refused() {
    let mut g = rig();
    assert!(place_device(&mut g, "X", "x", "nope", Default::default(), None).is_err());
    let bad = [("A".to_string(), "nope".to_string())];
    assert!(place_device(&mut g, "X", "x", "gen-switcher-2slot", bad.into(), None).is_err());
    assert!(g.item("X").is_none(), "nothing half-placed");
    assert!(
        place_device(
            &mut g,
            "SW",
            "again",
            "gen-switcher-2slot",
            Default::default(),
            None
        )
        .is_err()
    );
}

#[test]
fn patch_direct_adapter_and_refusal() {
    let mut g = rig();
    assert_eq!(
        patch(&mut g, end("CAM1", "SDI-OUT"), end("SW", "A/IN1"), "C1").unwrap(),
        None
    );
    // HDMI out to the projector's DVI input needs an adapter
    let a = patch(&mut g, end("SW", "B/OUT1"), end("PJ", "DVI-IN"), "C2").unwrap();
    assert!(a.unwrap().contains("DVI"));
    assert_eq!(adapters(&g).values().sum::<u32>(), 1);
    // SDI into an HDMI input: refused, nothing added
    let n = g.patches.len();
    assert!(patch(&mut g, end("CAM1", "SDI-OUT"), end("PJ", "HDMI-IN"), "").is_err());
    assert_eq!(g.patches.len(), n);
    // an input is not a source
    assert!(patch(&mut g, end("PJ", "HDMI-IN"), end("SW", "A/IN2"), "").is_err());
}

#[test]
fn patches_become_sub_diagrams() {
    let mut g = rig();
    patch(&mut g, end("CAM1", "SDI-OUT"), end("SW", "A/IN1"), "C1").unwrap();
    patch(&mut g, end("CAM1", "SDI-OUT"), end("SW", "A/IN2"), "C3").unwrap();
    patch(&mut g, end("SW", "B/OUT1"), end("PJ", "HDMI-IN"), "C2").unwrap();
    let w = wires(&g);
    assert_eq!(w.len(), 3);
    let subs = all_sub_diagrams(&w);
    assert_eq!(subs.len(), 1);
    assert_eq!(subs[0].diagram, Diagram::Video);
    assert_eq!(subs[0].groups.len(), 2);
    assert_eq!(subs[0].groups.iter().map(|g| g.wires.len()).max(), Some(2));
}

#[test]
fn the_audio_templates_patch_from_stage_box_to_speaker_without_adapters() {
    let mut g = Gear::default();
    for (id, model) in [
        ("SB", "gen-stage-box"),
        ("CON", "gen-audio-console"),
        ("AMP", "gen-amp-2ch"),
        ("SPK", "gen-speaker-passive"),
        ("ASPK", "gen-speaker-active"),
    ] {
        place_device(&mut g, id, id, model, Default::default(), None).unwrap();
    }
    // Stage box output to console input is XLR to XLR, the amp drives a passive speaker over
    // speakON, and a console output can feed the active speaker. No adapter is needed.
    let pairs = [
        (("SB", "OUT1"), ("CON", "IN1")),
        (("CON", "OUT1"), ("AMP", "IN1")),
        (("AMP", "OUT1"), ("SPK", "IN")),
        (("CON", "OUT2"), ("ASPK", "IN1")),
    ];
    for (i, (a, b)) in pairs.iter().enumerate() {
        let cable = format!("A-{i}");
        assert_eq!(
            patch(&mut g, end(a.0, a.1), end(b.0, b.1), &cable),
            Ok(None)
        );
    }
    let r = patch(&mut g, end("AMP", "OUT2"), end("CON", "IN2"), "A-9");
    assert!(r.is_err_and(|e| e.contains("speakON")), "no known adapter");
    assert_eq!(g.patches.len(), 4);
}
