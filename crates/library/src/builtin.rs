//! Generic templates authored for StageBay. They are not vendor models: the
//! source field says so, and real models are added as data with their own
//! source reference (manual, datasheet) by import or by the user.

use crate::*;

const SRC: &str = "StageBay generic template (2026-12-22)";

fn p(id: &str, label: &str, dir: Dir, family: Family, connector: Connector) -> PortSpec {
    PortSpec {
        id: id.into(),
        label: label.into(),
        dir,
        family,
        connector,
        confirmed: true,
        note: String::new(),
    }
}

fn numbered(prefix: &str, n: u32, dir: Dir, family: Family, connector: Connector) -> Vec<PortSpec> {
    (1..=n)
        .map(|i| {
            p(
                &format!("{prefix}{i}"),
                &format!("{prefix} {i}"),
                dir,
                family,
                connector,
            )
        })
        .collect()
}

fn model(id: &str, name: &str, category: Category, rack_units: Option<u8>) -> DeviceModel {
    DeviceModel {
        id: id.into(),
        manufacturer: "G\u{e9}n\u{e9}rique".into(),
        name: name.into(),
        category,
        rack_units,
        ports: vec![],
        slots: vec![],
        cards: vec![],
        lenses: vec![],
        source: SRC.into(),
        description: String::new(),
        weight_g: None,
        rack_parts: 0,
    }
}

pub fn models() -> Vec<DeviceModel> {
    let mut hdmi_src = model("gen-hdmi-source", "Source HDMI", Category::Source, None);
    hdmi_src.ports = vec![p(
        "HDMI-OUT",
        "HDMI OUT",
        Dir::Out,
        Family::Tmds,
        Connector::Hdmi,
    )];

    let mut cam = model("gen-sdi-camera", "Cam\u{e9}ra SDI", Category::Camera, None);
    cam.ports = vec![
        p("SDI-OUT", "SDI OUT", Dir::Out, Family::Sdi, Connector::Bnc),
        p(
            "GENLOCK",
            "GENLOCK IN",
            Dir::In,
            Family::Sync,
            Connector::Bnc,
        ),
        p("LAN", "LAN", Dir::Io, Family::Ethernet, Connector::Rj45),
        p("PWR", "POWER", Dir::In, Family::Power, Connector::Iec),
    ];
    cam.lenses = vec![
        Lens {
            id: "zoom".into(),
            name: "Zoom (\u{e0} d\u{e9}finir)".into(),
            note: "G\u{e9}n\u{e9}rique".into(),
        },
        Lens {
            id: "prime".into(),
            name: "Focale fixe (\u{e0} d\u{e9}finir)".into(),
            note: "G\u{e9}n\u{e9}rique".into(),
        },
    ];

    let mut sw = model(
        "gen-switcher-2slot",
        "Mixeur vid\u{e9}o 2 emplacements",
        Category::Switcher,
        Some(2),
    );
    sw.ports = vec![
        p("REF", "REF IN", Dir::In, Family::Sync, Connector::Bnc),
        p("LAN", "LAN", Dir::Io, Family::Ethernet, Connector::Rj45),
        p("PWR", "POWER", Dir::In, Family::Power, Connector::Iec),
    ];
    sw.slots = ["A", "B"]
        .iter()
        .map(|s| Slot {
            id: (*s).into(),
            label: format!("Emplacement {s}"),
            accepts: vec!["video-io".into()],
            default_card: String::new(),
        })
        .collect();
    sw.cards = vec![
        CardModel {
            id: "sdi-in4".into(),
            name: "Carte 4 entr\u{e9}es SDI".into(),
            tag: "video-io".into(),
            ports: numbered("IN", 4, Dir::In, Family::Sdi, Connector::Bnc),
        },
        CardModel {
            id: "hdmi-out4".into(),
            name: "Carte 4 sorties HDMI".into(),
            tag: "video-io".into(),
            ports: numbered("OUT", 4, Dir::Out, Family::Tmds, Connector::Hdmi),
        },
        CardModel {
            id: "sdi-out4".into(),
            name: "Carte 4 sorties SDI".into(),
            tag: "video-io".into(),
            ports: numbered("OUT", 4, Dir::Out, Family::Sdi, Connector::Bnc),
        },
    ];

    let mut srv = model(
        "gen-media-server",
        "Serveur m\u{e9}dia",
        Category::MediaServer,
        Some(4),
    );
    srv.ports = {
        let mut v = numbered(
            "DP",
            4,
            Dir::Out,
            Family::DisplayPort,
            Connector::DisplayPort,
        );
        v.push(p("LAN", "LAN", Dir::Io, Family::Ethernet, Connector::Rj45));
        v.push(p("PWR", "POWER", Dir::In, Family::Power, Connector::Iec));
        v
    };

    let mut proj = model(
        "gen-projector",
        "Vid\u{e9}oprojecteur",
        Category::Projector,
        None,
    );
    proj.ports = vec![
        p("HDMI-IN", "HDMI IN", Dir::In, Family::Tmds, Connector::Hdmi),
        p("DVI-IN", "DVI IN", Dir::In, Family::Tmds, Connector::Dvi),
        p("SDI-IN", "SDI IN", Dir::In, Family::Sdi, Connector::Bnc),
        p("LAN", "LAN", Dir::Io, Family::Ethernet, Connector::Rj45),
        p("PWR", "POWER", Dir::In, Family::Power, Connector::Iec),
    ];
    proj.lenses = vec![Lens {
        id: "std".into(),
        name: "Objectif standard (\u{e0} d\u{e9}finir)".into(),
        note: "G\u{e9}n\u{e9}rique".into(),
    }];

    let mut led = model(
        "gen-led-processor",
        "Processeur LED",
        Category::LedProcessor,
        Some(1),
    );
    led.ports = {
        let mut v = vec![
            p("HDMI-IN", "HDMI IN", Dir::In, Family::Tmds, Connector::Hdmi),
            p("SDI-IN", "SDI IN", Dir::In, Family::Sdi, Connector::Bnc),
        ];
        v.extend(numbered(
            "DATA",
            4,
            Dir::Out,
            Family::Ethernet,
            Connector::EtherCon,
        ));
        v.push(p("PWR", "POWER", Dir::In, Family::Power, Connector::Iec));
        v
    };

    let mut net = model(
        "gen-switch-8",
        "Switch r\u{e9}seau 8 ports",
        Category::Network,
        Some(1),
    );
    net.ports = {
        let mut v = numbered("P", 8, Dir::Io, Family::Ethernet, Connector::Rj45);
        v.push(p("PWR", "POWER", Dir::In, Family::Power, Connector::Iec));
        v
    };

    // Audio chain templates: what a drawing needs to show a show's sound path. Port counts are
    // typical for the kind of device, not for a vendor model; a real model is added with its
    // own source. No power draw or weight is stated: both stay unknown.
    let xlr_in =
        |prefix: &str, n| numbered(prefix, n, Dir::In, Family::AudioBalanced, Connector::Xlr3);
    let xlr_out =
        |prefix: &str, n| numbered(prefix, n, Dir::Out, Family::AudioBalanced, Connector::Xlr3);
    let iec = || p("PWR", "POWER", Dir::In, Family::Power, Connector::Iec);

    let mut console = model(
        "gen-audio-console",
        "Console audio num\u{e9}rique",
        Category::Audio,
        None,
    );
    console.ports = {
        let mut v = xlr_in("IN", 16);
        v.extend(xlr_out("OUT", 8));
        v.push(p(
            "NET",
            "R\u{c9}SEAU",
            Dir::Io,
            Family::Ethernet,
            Connector::EtherCon,
        ));
        v.push(iec());
        v
    };

    let mut stage_box = model(
        "gen-stage-box",
        "Bo\u{ee}te de sc\u{e8}ne 16/8",
        Category::Audio,
        Some(3),
    );
    stage_box.ports = {
        let mut v = xlr_in("IN", 16);
        v.extend(xlr_out("OUT", 8));
        v.push(p(
            "NET",
            "R\u{c9}SEAU",
            Dir::Io,
            Family::Ethernet,
            Connector::EtherCon,
        ));
        v.push(iec());
        v
    };

    let mut amp = model(
        "gen-amp-2ch",
        "Amplificateur 2 canaux",
        Category::Audio,
        Some(2),
    );
    amp.ports = {
        let mut v = xlr_in("IN", 2);
        v.extend(numbered(
            "OUT",
            2,
            Dir::Out,
            Family::AudioBalanced,
            Connector::Speakon,
        ));
        v.push(iec());
        v
    };

    let mut wireless = model(
        "gen-wireless-rx",
        "R\u{e9}cepteur micro HF 2 voies",
        Category::Audio,
        Some(1),
    );
    wireless.ports = {
        let mut v = xlr_out("OUT", 2);
        v.push(iec());
        v
    };

    let mut spk_passive = model(
        "gen-speaker-passive",
        "Enceinte passive",
        Category::Audio,
        None,
    );
    spk_passive.ports = vec![p(
        "IN",
        "IN",
        Dir::In,
        Family::AudioBalanced,
        Connector::Speakon,
    )];

    let mut spk_active = model(
        "gen-speaker-active",
        "Enceinte amplifi\u{e9}e",
        Category::Audio,
        None,
    );
    spk_active.ports = {
        let mut v = xlr_in("IN", 1);
        v.extend(xlr_out("THRU", 1));
        v.push(iec());
        v
    };

    vec![
        hdmi_src,
        cam,
        sw,
        srv,
        proj,
        led,
        net,
        console,
        stage_box,
        amp,
        wireless,
        spk_passive,
        spk_active,
    ]
}
