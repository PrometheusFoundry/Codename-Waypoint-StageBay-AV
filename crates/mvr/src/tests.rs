use super::*;
use std::io::Write;

const SCENE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<GeneralSceneDescription verMajor="1" verMinor="6" provider="Synthetic" providerVersion="0.0">
 <Scene>
  <Layers>
   <Layer name="Lighting" uuid="L1">
    <ChildList>
     <Fixture name="Par 1 &amp; 2" uuid="F1">
      <Matrix>{1,0,0}{0,1,0}{0,0,1}{1000,2000,6000}</Matrix>
      <GDTFSpec>synthetic-led-par.gdtf</GDTFSpec>
      <GDTFMode>RGB 3ch</GDTFMode>
      <FixtureID>101</FixtureID><FixtureIDNumeric>101</FixtureIDNumeric><UnitNumber>1</UnitNumber>
      <Addresses><Address break="0">513</Address><Address break="1">2.10</Address></Addresses>
     </Fixture>
     <GroupObject name="Stage left" uuid="G1">
      <Matrix>{1,0,0}{0,1,0}{0,0,1}{-5000,0,0}</Matrix>
      <ChildList>
       <Fixture name="Head 1" uuid="F2">
        <Matrix>{1,0,0}{0,1,0}{0,0,1}{0,0,100}</Matrix>
        <GDTFSpec>missing.gdtf</GDTFSpec>
        <Addresses><Address break="0">0</Address></Addresses>
       </Fixture>
       <Truss name="Truss A" uuid="T1"><Matrix>{1,0,0}{0,1,0}{0,0,1}{0,0,7000}</Matrix></Truss>
      </ChildList>
     </GroupObject>
    </ChildList>
   </Layer>
   <Layer name="Video" uuid="L2">
    <ChildList>
     <VideoScreen name="LED wall" uuid="V1"><Matrix>bad</Matrix></VideoScreen>
    </ChildList>
   </Layer>
  </Layers>
 </Scene>
</GeneralSceneDescription>"#;

fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut buf = Vec::new();
    {
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
        let opts = zip::write::SimpleFileOptions::default();
        for (n, d) in entries {
            w.start_file(*n, opts).unwrap();
            w.write_all(d).unwrap();
        }
        w.finish().unwrap();
    }
    buf
}

fn rig() -> Rig {
    read_mvr(&zip_of(&[
        (SCENE_ENTRY, SCENE.as_bytes()),
        ("synthetic-led-par.gdtf", b"x"),
    ]))
    .unwrap()
}

#[test]
fn reads_header_layers_and_item_kinds() {
    let r = rig();
    assert_eq!((r.ver_major.as_str(), r.ver_minor.as_str()), ("1", "6"));
    assert_eq!(r.layers.len(), 2);
    assert_eq!(r.items.len(), 4);
    let kinds: Vec<Kind> = r.items.iter().map(|i| i.kind).collect();
    assert_eq!(
        kinds,
        [Kind::Fixture, Kind::Fixture, Kind::Truss, Kind::VideoScreen]
    );
    assert_eq!(r.items[0].layer, "Lighting");
    assert_eq!(r.items[3].layer, "Video");
}

#[test]
fn fixture_fields_matrix_and_entities() {
    let f = &rig().items[0];
    assert_eq!(f.name, "Par 1 & 2");
    assert_eq!(f.gdtf_mode, "RGB 3ch");
    assert_eq!(f.fixture_id_numeric, Some(101));
    let m = f.matrix.unwrap();
    assert_eq!(m.origin, [1000.0, 2000.0, 6000.0]);
    assert_eq!(f.raw_matrix, "{1,0,0}{0,1,0}{0,0,1}{1000,2000,6000}");
    assert_eq!(f.gdtf_in_archive, Some(true));
}

#[test]
fn addresses_split_universe_and_slot_by_hand_counted_values() {
    let f = &rig().items[0];
    // 513 is slot 1 of universe 2; "2.10" is universe 2 slot 10.
    assert_eq!(
        (f.addresses[0].universe, f.addresses[0].slot),
        (Some(2), Some(1))
    );
    assert_eq!(f.addresses[0].dmx_break, 0);
    assert_eq!(
        (f.addresses[1].universe, f.addresses[1].slot),
        (Some(2), Some(10))
    );
    assert_eq!(f.addresses[1].dmx_break, 1);
}

#[test]
fn groups_are_recorded_not_composed() {
    let r = rig();
    let head = &r.items[1];
    assert_eq!(head.groups.len(), 1);
    assert_eq!(head.groups[0].name, "Stage left");
    assert_eq!(
        head.groups[0].raw_matrix,
        "{1,0,0}{0,1,0}{0,0,1}{-5000,0,0}"
    );
    // Local matrix stays local: no group offset added.
    assert_eq!(head.matrix.unwrap().origin, [0.0, 0.0, 100.0]);
}

#[test]
fn bad_values_warn_and_are_not_guessed() {
    let r = rig();
    assert_eq!(r.items[1].addresses[0].universe, None); // address "0" is not valid
    assert_eq!(r.items[1].gdtf_in_archive, Some(false));
    assert_eq!(r.items[3].matrix, None);
    assert_eq!(r.items[3].raw_matrix, "bad");
    assert_eq!(r.warnings.len(), 2, "{:?}", r.warnings);
}

#[test]
fn refuses_missing_scene_and_scene_less_xml() {
    assert_eq!(
        read_mvr(&zip_of(&[("a.txt", b"x")])),
        Err(MvrError::MissingScene)
    );
    let r = read_mvr(&zip_of(&[(SCENE_ENTRY, b"<GeneralSceneDescription/>")]));
    assert_eq!(r, Err(MvrError::NoScene));
    assert!(matches!(
        read_mvr(b"nope"),
        Err(MvrError::Container(GdtfError::NotAZip(_)))
    ));
}

#[test]
fn doctype_is_refused_like_gdtf() {
    let x = br#"<!DOCTYPE x [<!ENTITY a "b">]><GeneralSceneDescription><Scene/></GeneralSceneDescription>"#;
    assert_eq!(
        read_mvr(&zip_of(&[(SCENE_ENTRY, x)])),
        Err(MvrError::Container(GdtfError::DoctypeNotAllowed))
    );
}

#[test]
fn text_entities_are_resolved() {
    let x = br#"<GeneralSceneDescription><Scene><Layers><Layer name="L"><ChildList>
      <Fixture name="F"><GDTFSpec>a &amp; b.gdtf</GDTFSpec></Fixture>
    </ChildList></Layer></Layers></Scene></GeneralSceneDescription>"#;
    let r = read_mvr(&zip_of(&[(SCENE_ENTRY, x)])).unwrap();
    assert_eq!(r.items[0].gdtf_spec, "a & b.gdtf");
}
