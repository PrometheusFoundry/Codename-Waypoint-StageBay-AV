use cablepath_avoffice::*;

const GOOD: &str = r#"{
 "version": 1,
 "info": {"name":"SYNTH","department":"VIDEO","date":"","venue":"","client":"","version":"V1","author":""},
 "sections": ["RACK A","CABLES"],
 "nodes": [
  {"id":"n1","position":{"x":10.5,"y":20},"data":{"libraryId":"srv-x","label":"SERVER 1","section":"RACK A",
    "ports":{"eth1":{"ip":"10.0.0.1","name":"NET"},"dp1":{"resolution":"3840x2160p60"}}}},
  {"id":"n2","position":{"x":0,"y":0},"data":{"libraryId":"proc-y","label":"PROC","section":"RACK A"}}],
 "edges": [{"id":"e1","source":"n1","sourceHandle":"dp1","target":"n2","targetHandle":"in1"}],
 "racks": [{"id":"r1","name":"RACK 1","units":28,"section":"RACK A","slots":[{"nodeId":"n1","row":13}]}],
 "networks": [{"id":"w1","name":"NET","prefix":"10.0.0"}],
 "screens": [{"id":"s1","name":"COL 1","tileId":"t","cols":8,"rows":3,"off":[[0,0]],"data":{"0,0":{}}}],
 "cads": [{"id":"c1","objects":[1,2,3]}],
 "futureThing": 1
}"#;

#[test]
fn reads_a_synthetic_project() {
    let p = parse(GOOD.as_bytes()).unwrap();
    assert_eq!(p.version, Some(1));
    assert_eq!(p.info.name, "SYNTH");
    assert_eq!(p.nodes.len(), 2);
    assert_eq!(p.nodes[0].library_id, "srv-x");
    assert_eq!(p.nodes[0].x, 10.5);
    let eth = p.nodes[0].ports.iter().find(|x| x.port == "eth1").unwrap();
    assert_eq!(eth.ip.as_deref(), Some("10.0.0.1"));
    assert_eq!(p.edges[0].source_port, "dp1");
    assert_eq!(p.racks[0].slots[0].row, 13);
    assert_eq!(p.screens[0].removed_tiles, 1);
    assert_eq!(p.cad_count, 1);
    assert_eq!(p.unread_keys, vec!["futureThing".to_string()]);
    assert_eq!(p.warnings, vec![Warning::UnreadKeys(1)]);
}

#[test]
fn dangling_references_are_warnings_not_guesses() {
    let t = r#"{"version":1,"nodes":[{"id":"a","data":{}}],
      "edges":[{"id":"e","source":"a","sourceHandle":"o","target":"zz","targetHandle":"i"}],
      "racks":[{"id":"r","name":"R","units":4,"slots":[{"nodeId":"q","row":1}]}]}"#;
    let p = parse(t.as_bytes()).unwrap();
    assert!(p.warnings.contains(&Warning::DanglingEdge {
        edge: "e".into(),
        node: "zz".into()
    }));
    assert!(p.warnings.contains(&Warning::DanglingRackSlot {
        rack: "R".into(),
        node: "q".into()
    }));
}

#[test]
fn version_and_bad_input() {
    let p = parse(br#"{"version":2}"#).unwrap();
    assert_eq!(p.warnings, vec![Warning::UnsupportedVersion(Some(2))]);
    assert!(matches!(parse(b"[1]"), Err(AvOfficeError::NotAnObject)));
    assert!(matches!(parse(b"not json"), Err(AvOfficeError::NotJson(_))));
    assert!(matches!(
        parse(&[0xff, 0xfe]),
        Err(AvOfficeError::NotJson(_))
    ));
}

#[test]
fn bom_duplicates_and_missing_ids() {
    let t = "\u{feff}{\"version\":1,\"nodes\":[{\"id\":\"a\"},{\"id\":\"a\"},{}],\"edges\":[{}]}";
    let p = parse(t.as_bytes()).unwrap();
    assert!(p.warnings.contains(&Warning::DuplicateNodeId("a".into())));
    assert_eq!(
        p.warnings
            .iter()
            .filter(|w| matches!(w, Warning::SkippedEntry(_)))
            .count(),
        2
    );
}
