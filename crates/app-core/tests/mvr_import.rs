//! MVR scene to patch rows: the GDTF inside the archive gives the channels (synthetic files only).

use cablepath_app_core::mvr_import::preview_from_bytes;
use std::io::Write;

const GDTF: &[u8] = include_bytes!("../../gdtf/tests/fixtures/synthetic-led-par.gdtf");

const SCENE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<GeneralSceneDescription verMajor="1" verMinor="6" provider="Synthetic" providerVersion="0.0">
 <Scene><Layers><Layer name="Lighting" uuid="L1"><ChildList>
  <Fixture name="Par 1" uuid="F1"><GDTFSpec>par.gdtf</GDTFSpec><GDTFMode>RGB 3ch</GDTFMode>
    <Addresses><Address break="0">2.10</Address></Addresses></Fixture>
  <Fixture name="Par 2" uuid="F2"><GDTFSpec>par.gdtf</GDTFSpec><GDTFMode>Extended 6ch</GDTFMode>
    <Addresses><Address break="0">1.1</Address><Address break="1">1.200</Address></Addresses></Fixture>
  <Fixture name="No file" uuid="F3"><GDTFSpec>gone.gdtf</GDTFSpec><GDTFMode>X</GDTFMode>
    <Addresses><Address break="0">1.50</Address></Addresses></Fixture>
  <Fixture name="Bad mode" uuid="F4"><GDTFSpec>par.gdtf</GDTFSpec><GDTFMode>Nope</GDTFMode>
    <Addresses><Address break="0">0</Address></Addresses></Fixture>
  <Truss name="T" uuid="T1"/>
 </ChildList></Layer></Layers></Scene>
</GeneralSceneDescription>"#;

fn mvr() -> Vec<u8> {
    let mut buf = Vec::new();
    {
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
        let o = zip::write::SimpleFileOptions::default();
        w.start_file("GeneralSceneDescription.xml", o).unwrap();
        w.write_all(SCENE.as_bytes()).unwrap();
        w.start_file("par.gdtf", o).unwrap();
        w.write_all(GDTF).unwrap();
        w.finish().unwrap();
    }
    buf
}

#[test]
fn rows_take_address_and_channel_names_from_the_archive() {
    let p = preview_from_bytes(&mvr(), "rig.mvr").unwrap();
    assert_eq!((p.rows.len(), p.other_items), (4, 1));
    let r = &p.rows[0];
    assert_eq!((r.universe, r.slot), (Some(2), Some(10)));
    assert_eq!(r.slot_names, ["ColorAdd_R", "ColorAdd_G", "ColorAdd_B"]);
    // Two addresses: the first is used and the note says so.
    let r = &p.rows[1];
    assert_eq!((r.universe, r.slot), (Some(1), Some(1)));
    assert_eq!(r.slot_names.len(), 6);
    assert_eq!(r.slot_names[5], "Dimmer2");
    assert!(
        r.notes.iter().any(|n| n.contains("2 adresses")),
        "{:?}",
        r.notes
    );
}

#[test]
fn a_fixture_without_its_gdtf_or_mode_gets_no_channels() {
    let p = preview_from_bytes(&mvr(), "rig.mvr").unwrap();
    assert!(p.rows[2].slot_names.is_empty());
    assert!(p.rows[2].notes.iter().any(|n| n.contains("gone.gdtf")));
    assert!(p.rows[3].slot_names.is_empty());
    assert!(p.rows[3].notes.iter().any(|n| n.contains("Nope")));
    assert_eq!(p.rows[3].universe, None);
}

#[test]
fn junk_is_refused_in_french() {
    let e = preview_from_bytes(b"not a zip", "x.mvr")
        .unwrap_err()
        .to_string();
    assert!(e.contains("refusé"), "{e}");
}
