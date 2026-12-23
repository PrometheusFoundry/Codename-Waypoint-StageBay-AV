use cablepath_gear::{End, Gear, PowerSpec};
use cablepath_library::{gear_link, power::loads};

fn end(i: &str, p: &str) -> End {
    End {
        item: i.into(),
        port: p.into(),
    }
}
fn set(g: &mut Gear, id: &str, draw: Option<u32>, cap: Option<u32>) {
    g.items.iter_mut().find(|i| i.id == id).unwrap().power = Some(PowerSpec {
        draw_w: draw,
        capacity_w: cap,
        source: "synthetic".into(),
    });
}

/// Two cameras and a projector on a distro; the distro is fed by a UPS.
fn rig() -> Gear {
    let mut g = Gear::default();
    for (id, m) in [
        ("CAM1", "gen-sdi-camera"),
        ("CAM2", "gen-sdi-camera"),
        ("PRJ", "gen-projector"),
    ] {
        gear_link::place_device(&mut g, id, id, m, Default::default(), None).unwrap();
    }
    for id in ["DIST", "UPS"] {
        g.add_item(id, id).unwrap();
        g.add_module(
            id,
            "P",
            vec![
                cablepath_gear::Port {
                    id: "IN".into(),
                    label: "IN".into(),
                    signal: "Alimentation".into(),
                    dir: cablepath_gear::Dir::In,
                    connector: "IEC".into(),
                },
                cablepath_gear::Port {
                    id: "OUT".into(),
                    label: "OUT".into(),
                    signal: "Alimentation".into(),
                    dir: cablepath_gear::Dir::Out,
                    connector: "IEC".into(),
                },
            ],
        )
        .unwrap();
    }
    gear_link::patch(&mut g, end("UPS", "OUT"), end("DIST", "IN"), "").unwrap();
    for d in ["CAM1", "CAM2", "PRJ"] {
        gear_link::patch(&mut g, end("DIST", "OUT"), end(d, "PWR"), "").unwrap();
    }
    g
}

#[test]
fn a_known_load_is_summed_through_the_chain_and_rounded_up() {
    let mut g = rig();
    set(&mut g, "CAM1", Some(100), None);
    set(&mut g, "CAM2", Some(100), None);
    set(&mut g, "PRJ", Some(301), None);
    set(&mut g, "DIST", None, Some(1000));
    set(&mut g, "UPS", None, Some(2000));
    let l = loads(&g);
    let d = l.iter().find(|x| x.source == "DIST").unwrap();
    assert_eq!(d.total_w, Some(501));
    assert_eq!(d.permille, Some(501)); // 50.1 %
    assert!(!d.over());
    let u = l.iter().find(|x| x.source == "UPS").unwrap();
    assert_eq!(u.total_w, Some(501));
    assert_eq!(u.permille, Some(251)); // 250.5 rounded up
    assert_eq!(u.fed.len(), 4);
    // Over capacity is reported, not clipped.
    set(&mut g, "PRJ", Some(1500), None);
    assert!(
        loads(&g)
            .iter()
            .find(|x| x.source == "DIST")
            .unwrap()
            .over()
    );
}

#[test]
fn a_device_without_a_draw_makes_the_load_unknown_not_zero() {
    let mut g = rig();
    set(&mut g, "CAM1", Some(100), None);
    set(&mut g, "PRJ", Some(300), None);
    set(&mut g, "DIST", None, Some(1000));
    let d = &loads(&g)[0];
    assert_eq!(d.source, "DIST");
    assert_eq!((d.total_w, d.permille), (None, None));
    assert_eq!(d.unknown, ["CAM2"]);
}

#[test]
fn items_without_a_capacity_have_no_load_and_cycles_terminate() {
    let mut g = rig();
    assert!(loads(&g).is_empty());
    set(&mut g, "UPS", Some(0), Some(500));
    set(&mut g, "DIST", Some(0), Some(500));
    // DIST feeds back into UPS: a loop must not hang.
    gear_link::patch(&mut g, end("DIST", "OUT"), end("UPS", "IN"), "").unwrap();
    assert_eq!(loads(&g).len(), 2);
}
