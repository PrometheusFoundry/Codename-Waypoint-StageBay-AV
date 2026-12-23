use cablepath_app_core::avoffice_import::{apply, preview};
use cablepath_avoffice::parse;
use cablepath_gear::{Dir, Gear};

const SYNTH: &str = r#"{"version":1,
 "nodes":[
  {"id":"a","data":{"libraryId":"srv-x","label":"SERVER","section":"VIDEO","ports":{"eth1":{"ip":"10.0.0.1","name":"NET"},"dp1":{}}}},
  {"id":"b","data":{"libraryId":"proc-y","label":"","section":"VIDEO","ports":{"in1":{}}}}],
 "edges":[{"id":"e1","source":"a","sourceHandle":"dp1","target":"b","targetHandle":"in1"},
          {"id":"e2","source":"a","sourceHandle":"dp1","target":"b","targetHandle":"in1"}]}"#;

#[test]
fn preview_stages_items_ports_and_patch_without_inventing_signals() {
    let p = parse(SYNTH.as_bytes()).unwrap();
    let pv = preview(&p, &Gear::default());
    assert_eq!(pv.new_items.len(), 2);
    let a = &pv.new_items[0];
    assert_eq!(a.id, "avo-a");
    assert_eq!(a.ip, "10.0.0.1");
    assert!(a.notes.contains("srv-x"));
    let dp = a.port("dp1").unwrap().1;
    assert_eq!(dp.dir, Dir::Out);
    assert_eq!(dp.signal, "");
    assert_eq!(pv.new_items[1].name, "proc-y");
    assert_eq!(pv.patches.len(), 1);
    // second identical cable: input already fed
    assert_eq!(pv.rejected.len(), 1);
    assert_eq!(pv.rejected[0].0, "e2");
    assert_eq!(pv.ports_without_signal, 3);
}

#[test]
fn import_is_repeatable_and_preview_changes_nothing() {
    let p = parse(SYNTH.as_bytes()).unwrap();
    let mut g = Gear::default();
    let pv = preview(&p, &g);
    assert!(g.items.is_empty());
    apply(&pv, &mut g);
    assert_eq!((g.items.len(), g.patches.len()), (2, 1));
    let again = preview(&p, &g);
    assert!(again.new_items.is_empty());
    assert_eq!(again.already_present.len(), 2);
    apply(&again, &mut g);
    assert_eq!((g.items.len(), g.patches.len()), (2, 1));
}

mod workspace {
    use super::SYNTH;
    use cablepath_app_core::ProjectWorkspace;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "cpav-avo-{}-{}-{name}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn preview_writes_nothing_apply_skips_chosen_devices_and_repeats_safely() {
        let dir = scratch("flow");
        let file = dir.join("synthetic.avoffice");
        std::fs::write(&file, SYNTH).unwrap();
        let mut ws = ProjectWorkspace::create(&dir.join("p.cablepath")).unwrap();

        let pv = ws.avoffice_preview(&file).unwrap();
        assert_eq!((pv.new_items.len(), pv.patches.len()), (2, 1));
        assert_eq!(ws.state().unwrap().gear, None, "preview must not write");

        // Skipping a device leaves out its cables too.
        let st = ws.avoffice_apply(&file, &["avo-b".to_string()]).unwrap();
        let g: cablepath_gear::Gear = serde_json::from_str(st.gear.as_deref().unwrap()).unwrap();
        assert_eq!((g.items.len(), g.patches.len()), (1, 0));

        // Importing again adds the skipped device and its cable; nothing is duplicated.
        let st = ws.avoffice_apply(&file, &[]).unwrap();
        let g: cablepath_gear::Gear = serde_json::from_str(st.gear.as_deref().unwrap()).unwrap();
        assert_eq!((g.items.len(), g.patches.len()), (2, 1));
        let st = ws.avoffice_apply(&file, &[]).unwrap();
        let g2: cablepath_gear::Gear = serde_json::from_str(st.gear.as_deref().unwrap()).unwrap();
        assert_eq!(g, g2);
        assert_eq!(ws.avoffice_preview(&file).unwrap().already_present.len(), 2);
    }

    #[test]
    fn unreadable_file_is_refused_without_touching_the_project() {
        let dir = scratch("bad");
        let file = dir.join("bad.avoffice");
        std::fs::write(&file, "not json").unwrap();
        let mut ws = ProjectWorkspace::create(&dir.join("p.cablepath")).unwrap();
        assert!(ws.avoffice_preview(&file).is_err());
        assert!(ws.avoffice_apply(&file, &[]).is_err());
        assert!(ws.avoffice_preview(&dir.join("missing.avoffice")).is_err());
        assert_eq!(ws.state().unwrap().gear, None);
    }
}

mod extra {
    use cablepath_app_core::avoffice_import::{apply, apply_extra, preview, preview_extra};
    use cablepath_avoffice::parse;
    use cablepath_gear::Gear;
    use cablepath_ipplan::IpPlan;
    use cablepath_ledwall::LedProject;
    use cablepath_rack::{Content, Racks};

    // Rack of 12 U: server (4 U) at row 0 = top; half-width matrix (1 U) on the left of
    // row 5; a drawer accessory (3 U) at row 9; an unknown model; a side bay.
    const SYNTH: &str = r#"{"version":1,
     "nodes":[{"id":"a","data":{"libraryId":"srv-a6000","label":"S","section":"VIDEO","ports":{}}},
              {"id":"b","data":{"libraryId":"bm-vh-10","label":"M","section":"VIDEO","ports":{}}},
              {"id":"c","data":{"libraryId":"no-such-model","label":"?","section":"VIDEO","ports":{}}},
              {"id":"d","data":{"libraryId":"bm-vh-10","label":"M2","section":"VIDEO","ports":{}}}],
     "edges":[],
     "racks":[{"id":"r1","name":"FOH rack","units":12,"slots":[
                {"nodeId":"a","row":0},
                {"nodeId":"b","row":5,"half":"left"},
                {"libraryId":"acc-drawer3","row":9},
                {"nodeId":"c","row":7},
                {"nodeId":"d","row":6,"bay":1}]},
              {"id":"r2","name":"Too tall","units":99,"slots":[]}],
     "networks":[{"id":"n1","name":"Control","prefix":"10.0.1"},
                 {"id":"n2","name":"Media","prefix":"10.0.2.0/23"},
                 {"id":"n3","name":"Odd","prefix":"banana"}],
     "screens":[{"id":"s1","name":"Main","tileId":"led-desay-hb29d","cols":8,"rows":4,"off":["1,2"],"data":{}},
                {"id":"s2","name":"Mystery","tileId":"led-nope","cols":2,"rows":2,"off":[],"data":{}}]}"#;

    fn staged() -> (cablepath_avoffice::Project, Gear) {
        let p = parse(SYNTH.as_bytes()).unwrap();
        let mut g = Gear::default();
        let pv = preview(&p, &g);
        apply(&pv, &mut g);
        (p, g)
    }

    #[test]
    fn racks_place_devices_from_the_top_and_report_what_stays_unplaced() {
        let (p, g) = staged();
        let pv = preview_extra(
            &p,
            &Racks::default(),
            &IpPlan::default(),
            &g,
            &LedProject::default(),
        );
        assert_eq!(pv.new_racks.len(), 1);
        let r = &pv.new_racks[0];
        assert_eq!((r.id.as_str(), r.units), ("avo-rack-r1", 12));
        // server: row 0, 4 U in a 12 U rack -> U9..U12
        let srv = r
            .placements
            .iter()
            .find(|x| x.content == Content::Device("avo-a".into()))
            .unwrap();
        assert_eq!((srv.ru, srv.height, srv.parts, srv.slot), (9, 4, 1, 0));
        // half-width, left, 1 U at row 5 -> U7
        let mx = r
            .placements
            .iter()
            .find(|x| x.content == Content::Device("avo-b".into()))
            .unwrap();
        assert_eq!((mx.ru, mx.height, mx.parts, mx.slot), (7, 1, 2, 0));
        // accessory 3 U at row 9 -> U1..U3
        let acc = r
            .placements
            .iter()
            .find(|x| matches!(x.content, Content::Accessory(_)))
            .unwrap();
        assert_eq!((acc.ru, acc.height), (1, 3));
        assert_eq!(pv.slots_placed, 3);
        assert_eq!(pv.slots_unplaced.len(), 2, "{:?}", pv.slots_unplaced);
        assert!(
            pv.slots_unplaced
                .iter()
                .any(|t| t.contains("no-such-model"))
        );
        assert!(pv.slots_unplaced.iter().any(|t| t.contains("lat")));
        assert_eq!(pv.racks_rejected.len(), 1);
    }

    #[test]
    fn a_device_missing_from_gear_is_not_placed() {
        let p = parse(SYNTH.as_bytes()).unwrap();
        let pv = preview_extra(
            &p,
            &Racks::default(),
            &IpPlan::default(),
            &Gear::default(),
            &LedProject::default(),
        );
        assert_eq!(pv.slots_placed, 1, "only the accessory needs no device");
        assert_eq!(pv.slots_unplaced.len(), 4);
    }

    #[test]
    fn screens_become_walls_with_a_catalog_panel_and_unknown_tiles_are_refused() {
        let (p, g) = staged();
        let mut led = LedProject::default();
        let pv = preview_extra(&p, &Racks::default(), &IpPlan::default(), &g, &led);
        assert_eq!(pv.new_walls.len(), 1);
        let w = &pv.new_walls[0];
        assert_eq!(
            (w.id.as_str(), w.wall.cols, w.wall.rows),
            ("avo-screen-s1", 8, 4)
        );
        assert_eq!(w.removed_tiles_not_applied, 1);
        assert_eq!((w.panel.px_w, w.panel.px_h), (168, 336));
        assert_eq!(w.panel.verified, Some(false));
        assert_eq!(pv.screens_rejected.len(), 1);
        assert_eq!(pv.screens_rejected[0].0, "Mystery");
        let (mut racks, mut plan) = (Racks::default(), IpPlan::default());
        apply_extra(&pv, &[], &mut racks, &mut plan, &mut led);
        apply_extra(&pv, &[], &mut racks, &mut plan, &mut led);
        assert_eq!((led.walls.len(), led.panel_types.len()), (1, 1));
        assert_eq!(led.walls[0].panel_type, 0);
        let again = preview_extra(&p, &racks, &plan, &g, &led);
        assert!(again.new_walls.is_empty());
        assert_eq!(again.walls_present, vec!["avo-screen-s1".to_string()]);
    }

    #[test]
    fn networks_and_skip_and_repeat() {
        let (p, g) = staged();
        let (mut racks, mut plan, mut led) =
            (Racks::default(), IpPlan::default(), LedProject::default());
        let pv = preview_extra(&p, &racks, &plan, &g, &led);
        assert_eq!(pv.new_networks.len(), 2);
        assert_eq!(pv.new_networks[0].cidr, "10.0.1.0/24");
        assert_eq!(pv.new_networks[1].cidr, "10.0.2.0/23");
        assert_eq!(pv.networks_assumed_24, vec!["avo-net-n1".to_string()]);
        assert_eq!(pv.networks_rejected.len(), 1);
        let skip = ["avo-net-n2".to_string(), "avo-screen-s1".to_string()];
        apply_extra(&pv, &skip, &mut racks, &mut plan, &mut led);
        assert_eq!(
            (racks.racks.len(), plan.networks.len(), led.walls.len()),
            (1, 1, 0)
        );
        let pv = preview_extra(&p, &racks, &plan, &g, &led);
        assert_eq!(pv.racks_present.len(), 1);
        apply_extra(&pv, &[], &mut racks, &mut plan, &mut led);
        apply_extra(&pv, &[], &mut racks, &mut plan, &mut led);
        assert_eq!(
            (racks.racks.len(), plan.networks.len(), led.walls.len()),
            (1, 2, 1)
        );
    }
}

mod workspace_extra {
    use cablepath_app_core::ProjectWorkspace;

    const FILE: &str = r#"{"version":1,
     "nodes":[{"id":"a","data":{"libraryId":"srv-a6000","label":"S","section":"VIDEO","ports":{}}}],
     "edges":[],
     "racks":[{"id":"r1","name":"FOH rack","units":12,"slots":[{"nodeId":"a","row":0}]}],
     "networks":[{"id":"n1","name":"Control","prefix":"10.0.1"}],
     "screens":[{"id":"s1","name":"Main","tileId":"led-desay-hb29d","cols":8,"rows":4,"off":[],"data":{}}]}"#;

    #[test]
    fn racks_networks_and_walls_reach_their_documents() {
        let dir = std::env::temp_dir().join(format!("cpav-avo-x-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("x.avoffice");
        std::fs::write(&file, FILE).unwrap();
        let mut ws = ProjectWorkspace::create(&dir.join("p.cablepath")).unwrap();
        let pv = ws.avoffice_preview(&file).unwrap();
        assert_eq!(
            (
                pv.racks.len(),
                pv.networks.len(),
                pv.walls.len(),
                pv.slots_placed
            ),
            (1, 1, 1, 1)
        );
        assert_eq!(pv.networks_assumed_24, vec!["avo-net-n1".to_string()]);
        assert_eq!(ws.state().unwrap().racks, None, "preview writes nothing");
        assert_eq!(
            ws.state().unwrap().led_project,
            None,
            "preview writes nothing"
        );
        let st = ws.avoffice_apply(&file, &[]).unwrap();
        let racks = st.racks.unwrap();
        assert!(racks.contains("avo-rack-r1") && racks.contains("avo-a"));
        assert!(st.ip_plan.unwrap().contains("10.0.1.0/24"));
        assert!(st.led_project.unwrap().contains("Main"));
        let pv = ws.avoffice_preview(&file).unwrap();
        assert!(pv.racks.is_empty() && pv.networks.is_empty() && pv.walls.is_empty());
        assert_eq!(pv.extra_present.len(), 3);
    }
}
