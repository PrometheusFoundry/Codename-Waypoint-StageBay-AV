//! Category and department reading (ADR-0015 §4 and §5). SYNTHETIC data only.

use cablepath_needs::{Category, Department, department_key};

#[test]
fn a_type_name_gives_the_physical_cable() {
    for (name, want) in [
        ("SDI", Category::Sdi),
        ("SDI 12G", Category::Sdi),
        ("HD-SDI", Category::Sdi),
        ("12G SDI", Category::Sdi),
        ("Cat", Category::Network),
        ("XLR DMX", Category::Dmx),
        ("XLR 5 broches DMX", Category::Dmx),
        ("Bobine SDI", Category::Sdi),
        ("HDMI fibre", Category::Hdmi),
        ("DVI", Category::Dvi),
        ("Bobine fibre MM", Category::Fibre),
        ("Cat 6", Category::Network),
        ("CAT6A blindé", Category::Network),
        ("Ethercon", Category::Network),
        ("XLR3", Category::Audio),
        ("câble xlr", Category::Audio),
        ("XLR 3pin", Category::Audio),
        ("XLR 5m", Category::Audio),
        ("Speakon 4", Category::Speaker),
        ("DMX-5", Category::Dmx),
        ("DMX-3", Category::Dmx),
        ("Socapex 2K", Category::Socapex),
        ("UG (Edison)", Category::Power),
        ("TL3", Category::Power),
        ("Truecon", Category::Power),
    ] {
        assert_eq!(Category::from_name(name), Some(want), "{name}");
    }
}

#[test]
fn a_name_the_table_does_not_know_is_never_forced_into_a_category() {
    for name in [
        "P4", "337", "XLR5", "XLR 5", "XLR 4", "XLR 5pin", "XLR-5P", "XLR 5pts", "", "SDIX",
        "catering",
    ] {
        assert_eq!(Category::from_name(name), None, "{name}");
    }
}

#[test]
fn a_port_is_read_from_its_connector_then_its_signal() {
    for (connector, signal, want) in [
        ("BNC", "SDI", Category::Sdi),
        ("BNC", "Audio numérique", Category::Sdi),
        ("Mini HDMI", "HDMI/DVI", Category::Hdmi),
        ("DVI-D", "HDMI/DVI", Category::Dvi),
        ("etherCON", "Dante", Category::Network),
        ("RJ45", "Données LED", Category::Network),
        ("XLR 3", "Audio symétrique", Category::Audio),
        ("XLR 3", "Contrôle", Category::Dmx),
        ("XLR", "DMX", Category::Dmx),
        ("XLR 5", "DMX", Category::Dmx),
        ("XLR 5", "Intercom", Category::Other("XLR 5".into())),
        ("opticalCON", "Fibre", Category::Fibre),
        ("SFP", "Fibre monomode", Category::Fibre),
        ("powerCON", "Alimentation", Category::Power),
        ("USB-C", "USB", Category::Usb),
        ("", "SDI", Category::Sdi),
        ("", "Dante", Category::Network),
        ("4 PIN", "Données LED", Category::Other("4 PIN".into())),
        ("", "Intercom", Category::Other("Intercom".into())),
        ("", "", Category::Unknown),
    ] {
        assert_eq!(
            Category::from_port(connector, signal),
            want,
            "{connector} / {signal}"
        );
    }
}

fn known() -> Vec<Department> {
    [
        ("electrical", "Électricité", "Electrical"),
        ("audio", "Audio", "Audio"),
        ("video", "Vidéo", "Video"),
        ("lighting", "Éclairage", "Lighting"),
        ("effets_speciaux", "Effets spéciaux", "Effets spéciaux"),
    ]
    .map(|(k, f, e)| Department {
        key: k.into(),
        name_fr: f.into(),
        name_en: e.into(),
    })
    .to_vec()
}

#[test]
fn a_department_is_read_from_its_key_name_or_usual_words() {
    let k = known();
    for (text, want) in [
        ("audio", "audio"),
        (" VIDÉO ", "video"),
        ("video", "video"),
        ("Sound", "audio"),
        ("Son", "audio"),
        ("LX", "lighting"),
        ("eclairage", "lighting"),
        ("Electricity", "electrical"),
        ("Power", "electrical"),
        ("Effets speciaux", "effets_speciaux"),
    ] {
        assert_eq!(department_key(text, &k).as_deref(), Some(want), "{text}");
    }
    for text in ["", "FOH", "Audio FOH"] {
        assert_eq!(department_key(text, &k), None, "{text}");
    }
    // A usual word never names a department the project does not have.
    assert_eq!(department_key("Sound", &k[..1]), None);
}
