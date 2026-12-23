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
    use cablepath_app_core::avoffice_import::{apply_extra, preview_extra};
    use cablepath_avoffice::parse;
    use cablepath_ipplan::IpPlan;
    use cablepath_rack::Racks;

    const SYNTH: &str = r#"{"version":1,
     "nodes":[{"id":"a","data":{"libraryId":"srv-x","label":"S","section":"VIDEO","ports":{}}}],
     "edges":[],
     "racks":[{"id":"r1","name":"FOH rack","units":12,"slots":[{"nodeId":"a","row":3}]},
              {"id":"r2","name":"Too tall","units":99,"slots":[]}],
     "networks":[{"id":"n1","name":"Control","prefix":"10.0.1"},
                 {"id":"n2","name":"Media","prefix":"10.0.2.0/23"},
                 {"id":"n3","name":"Odd","prefix":"banana"}],
     "screens":[{"id":"s1","name":"Main","tileId":"led-x","cols":8,"rows":4,"off":[1,2],"data":{}}]}"#;

    #[test]
    fn racks_and_networks_stage_without_inventing_and_screens_are_only_reported() {
        let p = parse(SYNTH.as_bytes()).unwrap();
        let pv = preview_extra(&p, &Racks::default(), &IpPlan::default());
        assert_eq!(pv.new_racks.len(), 1);
        assert_eq!(pv.new_racks[0].id, "avo-rack-r1");
        assert_eq!(pv.new_racks[0].units, 12);
        assert!(pv.new_racks[0].placements.is_empty(), "nothing is placed");
        assert!(pv.new_racks[0].notes.contains("avo-a (rang 3)"));
        assert_eq!(pv.slots_not_placed, 1);
        assert_eq!(pv.racks_rejected.len(), 1);
        assert_eq!(pv.racks_rejected[0].0, "r2");
        assert_eq!(pv.new_networks.len(), 2);
        assert_eq!(pv.new_networks[0].cidr, "10.0.1.0/24");
        assert_eq!(pv.new_networks[1].cidr, "10.0.2.0/23");
        assert_eq!(pv.networks_assumed_24, vec!["avo-net-n1".to_string()]);
        assert_eq!(pv.networks_rejected.len(), 1);
        assert_eq!(pv.screens.len(), 1);
        assert_eq!(
            (
                pv.screens[0].cols,
                pv.screens[0].rows,
                pv.screens[0].removed_tiles
            ),
            (8, 4, 2)
        );
    }

    #[test]
    fn apply_honours_skip_and_is_repeatable() {
        let p = parse(SYNTH.as_bytes()).unwrap();
        let (mut racks, mut plan) = (Racks::default(), IpPlan::default());
        let pv = preview_extra(&p, &racks, &plan);
        apply_extra(&pv, &["avo-net-n2".to_string()], &mut racks, &mut plan);
        assert_eq!((racks.racks.len(), plan.networks.len()), (1, 1));
        // Second pass: the skipped network arrives, nothing is doubled.
        let pv = preview_extra(&p, &racks, &plan);
        assert_eq!(pv.racks_present.len(), 1);
        apply_extra(&pv, &[], &mut racks, &mut plan);
        apply_extra(&pv, &[], &mut racks, &mut plan);
        assert_eq!((racks.racks.len(), plan.networks.len()), (1, 2));
    }
}

mod workspace_extra {
    use cablepath_app_core::ProjectWorkspace;

    const FILE: &str = r#"{"version":1,"nodes":[],"edges":[],
     "racks":[{"id":"r1","name":"FOH rack","units":12,"slots":[]}],
     "networks":[{"id":"n1","name":"Control","prefix":"10.0.1"}],
     "screens":[{"id":"s1","name":"Main","tileId":"led-x","cols":8,"rows":4,"off":[],"data":{}}]}"#;

    #[test]
    fn racks_and_networks_reach_their_documents_and_screens_stay_reported() {
        let dir = std::env::temp_dir().join(format!("cpav-avo-x-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("x.avoffice");
        std::fs::write(&file, FILE).unwrap();
        let mut ws = ProjectWorkspace::create(&dir.join("p.cablepath")).unwrap();
        let pv = ws.avoffice_preview(&file).unwrap();
        assert_eq!(
            (pv.racks.len(), pv.networks.len(), pv.screens.len()),
            (1, 1, 1)
        );
        assert_eq!(pv.networks_assumed_24, vec!["avo-net-n1".to_string()]);
        assert_eq!(ws.state().unwrap().racks, None, "preview writes nothing");
        let st = ws.avoffice_apply(&file, &[]).unwrap();
        assert!(st.racks.unwrap().contains("avo-rack-r1"));
        assert!(st.ip_plan.unwrap().contains("10.0.1.0/24"));
        let pv = ws.avoffice_preview(&file).unwrap();
        assert!(pv.racks.is_empty() && pv.networks.is_empty());
        assert_eq!(pv.extra_present.len(), 2);
    }
}
