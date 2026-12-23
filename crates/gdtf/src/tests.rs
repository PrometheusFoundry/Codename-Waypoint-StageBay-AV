use super::*;
use std::io::Write;

const DESC: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<GDTF DataVersion="1.2">
 <FixtureType Name="Synth Spot" ShortName="SSpot" LongName="Synthetic Spot 100" Manufacturer="Test Maker" Description="Made up for tests" FixtureTypeID="00000000-0000-0000-0000-000000000001" RefFT="">
  <PhysicalDescriptions>
   <Properties>
    <OperatingTemperature Low="0" High="40"/>
    <Weight Value="12.5"/>
    <LegHeight Value="0.1"/>
    <PowerConsumption Value="450"/>
   </Properties>
  </PhysicalDescriptions>
  <Models>
   <Model Name="Body" Length="0.3" Width="0.25" Height="0.5"/>
   <Model Name="Yoke" Length="0.2"/>
  </Models>
  <DMXModes>
   <DMXMode Name="Standard" Geometry="Body">
    <DMXChannels>
     <DMXChannel DMXBreak="1" Offset="1,2" Default="0/2" Highlight="32768/2" Geometry="Body">
      <LogicalChannel Attribute="Pan"/>
     </DMXChannel>
     <DMXChannel DMXBreak="1" Offset="3" Default="0/1" Geometry="Body">
      <LogicalChannel Attribute="Dimmer"/>
     </DMXChannel>
     <DMXChannel DMXBreak="2" Offset="1" Geometry="Body"><LogicalChannel Attribute="Zoom"/></DMXChannel>
     <DMXChannel Offset="None" Geometry="Body"><LogicalChannel Attribute="Virtual"/></DMXChannel>
    </DMXChannels>
   </DMXMode>
   <DMXMode Name="Empty" Geometry="Body"><DMXChannels/></DMXMode>
  </DMXModes>
 </FixtureType>
</GDTF>"#;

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

#[test]
fn reads_identity_physical_models_and_modes() {
    let ft = read_gdtf(&zip_of(&[("description.xml", DESC.as_bytes())])).unwrap();
    assert_eq!(ft.data_version, "1.2");
    assert_eq!(ft.name, "Synth Spot");
    assert_eq!(ft.manufacturer, "Test Maker");
    assert_eq!(ft.weight_kg, Some(12.5));
    assert_eq!(ft.leg_height_m, Some(0.1));
    // Power is not typed; it is kept verbatim.
    let p = ft
        .properties
        .iter()
        .find(|p| p.name == "PowerConsumption")
        .unwrap();
    assert_eq!(p.attrs.get("Value").unwrap(), "450");
    assert_eq!(ft.models.len(), 2);
    assert_eq!(ft.models[0].height_m, 0.5);
    assert_eq!(ft.models[1].width_m, 0.0); // missing means 0, not invented
    assert_eq!(ft.modes.len(), 2);
    assert!(ft.warnings.is_empty(), "{:?}", ft.warnings);
}

#[test]
fn footprint_counts_highest_slot_per_break() {
    let ft = read_gdtf(&zip_of(&[("description.xml", DESC.as_bytes())])).unwrap();
    let m = &ft.modes[0];
    assert_eq!(m.footprint_by_break.get(&1), Some(&3));
    assert_eq!(m.footprint_by_break.get(&2), Some(&1));
    assert_eq!(m.channels[0].offsets, vec![1, 2]);
    assert_eq!(m.channels[0].attribute.as_deref(), Some("Pan"));
    assert_eq!(m.channels[0].raw_default, "0/2");
    // "None" offset gives no slots and does not count.
    assert!(m.channels[3].offsets.is_empty());
    assert!(ft.modes[1].footprint_by_break.is_empty());
}

#[test]
fn hash_is_of_the_file_and_stable() {
    let z = zip_of(&[("description.xml", DESC.as_bytes())]);
    let a = read_gdtf(&z).unwrap();
    let b = read_gdtf(&z).unwrap();
    assert_eq!(a.source_sha256, b.source_sha256);
    assert_eq!(a.source_sha256.len(), 64);
    let z2 = zip_of(&[("description.xml", DESC.replace("12.5", "12.6").as_bytes())]);
    assert_ne!(read_gdtf(&z2).unwrap().source_sha256, a.source_sha256);
}

#[test]
fn bad_offset_and_break_warn_instead_of_guessing() {
    let xml = r#"<GDTF DataVersion="1.2"><FixtureType Name="X"><DMXModes><DMXMode Name="M"><DMXChannels>
      <DMXChannel DMXBreak="Overwrite" Offset="1"/>
      <DMXChannel Offset="600"/>
      <DMXChannel Offset="2"/>
    </DMXChannels></DMXMode></DMXModes></FixtureType></GDTF>"#;
    let ft = read_gdtf(&zip_of(&[("description.xml", xml.as_bytes())])).unwrap();
    assert_eq!(ft.warnings.len(), 2, "{:?}", ft.warnings);
    let m = &ft.modes[0];
    assert_eq!(m.channels[0].dmx_break, None);
    assert!(m.channels[1].offsets.is_empty());
    assert_eq!(m.footprint_by_break.get(&1), Some(&2)); // only the clean channel counts
}

#[test]
fn refuses_non_zip_missing_description_and_doctype() {
    assert!(matches!(
        read_gdtf(b"not a zip"),
        Err(GdtfError::NotAZip(_))
    ));
    assert_eq!(
        read_gdtf(&zip_of(&[("other.xml", b"<a/>")])),
        Err(GdtfError::MissingDescription)
    );
    let dt = br#"<!DOCTYPE x [<!ENTITY a "b">]><GDTF><FixtureType Name="X"/></GDTF>"#;
    assert_eq!(
        read_gdtf(&zip_of(&[("description.xml", dt)])),
        Err(GdtfError::DoctypeNotAllowed)
    );
    assert_eq!(
        read_gdtf(&zip_of(&[("description.xml", b"<GDTF/>")])),
        Err(GdtfError::NoFixtureType)
    );
}

#[test]
fn xml_depth_and_description_size_are_limited() {
    let mut deep = String::new();
    for _ in 0..(MAX_XML_DEPTH + 5) {
        deep.push_str("<a>");
    }
    for _ in 0..(MAX_XML_DEPTH + 5) {
        deep.push_str("</a>");
    }
    assert_eq!(
        read_gdtf(&zip_of(&[("description.xml", deep.as_bytes())])),
        Err(GdtfError::TooDeep)
    );
    let big = vec![b' '; MAX_DESCRIPTION_BYTES as usize + 10];
    assert_eq!(
        read_gdtf(&zip_of(&[("description.xml", &big)])),
        Err(GdtfError::DescriptionTooLarge)
    );
}

#[test]
fn unsafe_entry_names_warn_and_are_never_extracted() {
    let z = zip_of(&[("description.xml", DESC.as_bytes()), ("../evil.txt", b"x")]);
    let ft = read_gdtf(&z).unwrap();
    assert!(ft.warnings.iter().any(|w| w.contains("../evil.txt")));
}

#[test]
fn trailing_nul_is_tolerated() {
    let mut d = DESC.as_bytes().to_vec();
    d.push(0);
    assert!(read_gdtf(&zip_of(&[("description.xml", &d)])).is_ok());
}

#[test]
fn unknown_entities_are_refused_and_known_ones_resolve() {
    let bad = br#"<GDTF><FixtureType Name="X"><Note>&xxe;</Note></FixtureType></GDTF>"#;
    assert!(matches!(
        read_gdtf(&zip_of(&[("description.xml", bad)])),
        Err(GdtfError::Xml(_))
    ));
    let n = parse_xml(b"<a>x &amp; &#65; &lt;</a>").unwrap();
    assert_eq!(n.text, "x & A <");
}

#[test]
fn slot_names_follow_the_offsets_of_the_first_break() {
    let ft = read_gdtf(&zip_of(&[("description.xml", DESC.as_bytes())])).unwrap();
    // Pan takes slots 1 and 2 (16 bit), Dimmer slot 3; break 2 and the virtual channel are not slots.
    assert_eq!(slot_names(&ft.modes[0]), ["Pan", "PanFine", "Dimmer"]);
    assert!(slot_names(&ft.modes[1]).is_empty());
}

#[test]
fn slot_names_are_patch_safe_unique_and_fill_gaps_with_ch() {
    let xml = r#"<GDTF DataVersion="1.2"><FixtureType Name="N" Manufacturer="M" FixtureTypeID="1"><DMXModes>
      <DMXMode Name="m" Geometry="B"><DMXChannels>
       <DMXChannel DMXBreak="1" Offset="1" Geometry="A"><LogicalChannel Attribute="Color Add.R"/></DMXChannel>
       <DMXChannel DMXBreak="1" Offset="2" Geometry="B"><LogicalChannel Attribute="Color Add.R"/></DMXChannel>
       <DMXChannel DMXBreak="1" Offset="4" Geometry="B"><LogicalChannel Attribute="Dimmer"/></DMXChannel>
      </DMXChannels></DMXMode></DMXModes></FixtureType></GDTF>"#;
    let ft = parse_description(xml.as_bytes(), "x".into()).unwrap();
    assert_eq!(
        slot_names(&ft.modes[0]),
        ["Color-Add-R", "Color-Add-R2", "Ch3", "Dimmer"]
    );
}

#[test]
fn a_binary_entry_keeps_its_trailing_zero_bytes_only_when_read_raw() {
    let z = zip_of(&[("inner.gdtf", &[1, 2, 0, 0])]);
    assert_eq!(
        read_zip_entry_raw(&z, "inner.gdtf", 100).unwrap().data,
        [1, 2, 0, 0]
    );
    assert_eq!(read_zip_entry(&z, "inner.gdtf", 100).unwrap().data, [1, 2]);
}
