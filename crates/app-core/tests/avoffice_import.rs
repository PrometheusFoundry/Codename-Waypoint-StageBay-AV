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
