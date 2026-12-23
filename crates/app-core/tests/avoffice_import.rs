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
