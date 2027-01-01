//! SYNTHETIC data only: invented shows, generic product names.
use cablepath_intake::{
    Department, FileKind, Identity, Kind, ListOptions, ModelMatch, detect, feet_size, identify,
    match_model, products, read_list, throw_range,
};

const PDF: &[u8] = include_bytes!("fixtures/synthetic-equipment.pdf");
const LINES: &[u8] = include_bytes!("fixtures/synthetic-equipment-lines.pdf");
const CABLES: &[u8] = include_bytes!("../../pullsheet/tests/fixtures/synthetic-pull.pdf");

fn kind(name: &str) -> Kind {
    identify(name, None).kind
}

// --- what a file is

#[test]
fn files_are_recognised_by_name_and_content() {
    assert_eq!(detect("plan.dwg", b"AC1032"), FileKind::Drawing);
    assert_eq!(detect("Plan.DXF", b"0\nSECTION"), FileKind::Drawing);
    assert_eq!(detect("a.pdf", PDF), FileKind::EquipmentList);
    assert_eq!(detect("a.pdf", LINES), FileKind::EquipmentList);
    assert_eq!(detect("a.pdf", CABLES), FileKind::CableSheet);
    assert_eq!(
        detect("a.csv", "Qty,Item\n2,Projector\n".as_bytes()),
        FileKind::EquipmentList
    );
    assert_eq!(
        detect("a.csv", "Câble,De,À\nA,B,C\n".as_bytes()),
        FileKind::CableSheet
    );
    assert_eq!(detect("notes.txt", b"bonjour"), FileKind::Document);
    assert_eq!(detect("photo.jpg", &[0xff, 0xd8]), FileKind::Document);
    assert_eq!(detect("broken.pdf", b"%PDF-1.4 nope"), FileKind::Document);
    assert_eq!(detect("show.avoffice", b"{}"), FileKind::AvOffice);
    assert_eq!(detect("wall.ledwall", b"{}"), FileKind::LedWall);
}

// --- lines

#[test]
fn pdf_list_gives_quantities_names_and_sections() {
    let l = read_list(PDF, &ListOptions::default()).unwrap();
    let p = l.lines.iter().find(|x| x.name.contains("HDX")).unwrap();
    assert_eq!(
        (p.quantity, p.quantity_raw.as_str(), p.page),
        (Some(2), "2", Some(1))
    );
    assert_eq!(p.section, "VIDEO");
    let s = l
        .lines
        .iter()
        .find(|x| x.name.contains("Spot 700"))
        .unwrap();
    assert_eq!(
        (s.quantity, s.section.as_str(), s.page),
        (Some(8), "ÉCLAIRAGE", Some(2))
    );
    // A heading we do not know as a department still ends the previous section.
    let t = l
        .lines
        .iter()
        .find(|x| x.name.starts_with("Machin"))
        .unwrap();
    assert_eq!(t.section, "DIVERS");
    // Nothing is dropped in silence.
    assert!(
        l.skipped
            .iter()
            .any(|s| s.text.contains("Accessoire sans quantité"))
    );
    assert!(l.lines.iter().all(|x| !x.name.contains("Page")));
    assert!(l.lines.iter().all(|x| !x.name.contains("Client")));
}

#[test]
fn list_without_a_table_reads_only_quantity_lines() {
    let l = read_list(LINES, &ListOptions::default()).unwrap();
    let got: Vec<_> = l
        .lines
        .iter()
        .map(|x| (x.quantity, x.name.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            (Some(2), "Projecteur vidéo HD / Barco HDX W20"),
            (Some(1), "Écran 9' x 16'"),
            (Some(4), "Microphone lavalier"),
        ]
    );
    assert!(l.skipped.iter().any(|s| s.text.starts_with("1001 rue")));
}

#[test]
fn columns_and_header_can_be_chosen_by_hand() {
    let csv = "Liste\nN;Quoi;Combien\n1;Console;3\n";
    assert_eq!(detect("a.csv", csv.as_bytes()), FileKind::Document);
    let l = read_list(
        csv.as_bytes(),
        &ListOptions {
            header_line: Some(2),
            quantity: Some(2),
            name: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(l.lines.len(), 1);
    assert_eq!(
        (l.lines[0].quantity, l.lines[0].name.as_str()),
        (Some(3), "Console")
    );
}

#[test]
fn odd_quantities_are_kept_and_reported_never_guessed() {
    let csv = "Qté;Description\n2,0;A1\nx3;B1\n1.5;C1\nenviron 4;D1\n0;E1\n-2;F1\n";
    let l = read_list(csv.as_bytes(), &ListOptions::default()).unwrap();
    let q = |n: &str| l.lines.iter().find(|x| x.name == n).map(|x| x.quantity);
    assert_eq!(q("A1"), Some(Some(2)));
    assert_eq!(q("B1"), Some(Some(3)));
    for n in ["C1", "D1", "E1", "F1"] {
        assert_eq!(q(n), None, "{n}");
        assert!(l.skipped.iter().any(|s| s.text.contains(n)), "{n}");
    }
}

// --- what a product is

#[test]
fn products_are_identified_in_french_and_english() {
    use Kind::*;
    for (name, want) in [
        ("Projecteur vidéo HD 20K lumens / Barco HDX W20", Projector),
        ("Video projector 10k", Projector),
        ("Lentille 1.3@1.8 pour projecteur Barco", ProjectorLens),
        ("Lentille 20x pour caméra / Exemple", Accessory),
        ("Écran 9' x 16' avec rideaux de contour", ProjectionScreen),
        ("Écran de projection 20'x 80'", ProjectionScreen),
        ("Fast fold screen 9x16", ProjectionScreen),
        ("Toile de projection arrière 11'x20'", Accessory),
        ("Jupe pour écran 11x20", Accessory),
        ("Plaque de dessus de pont pour projecteur vidéo", Accessory),
        ("Tuile LED", LedTile),
        ("Coffre de 6 tuiles LED", LedTile),
        ("Processeur mur LED", LedProcessor),
        ("Moniteur vidéo 55'' 4K avec pied", Display),
        ("Trépied de 6' pour moniteur vidéo", Accessory),
        ("Caméra motorisée / Birddog P200 (PTZ)", Camera),
        ("Ensemble de caméras motorisées Birddog", Camera),
        (
            "Mélangeur Vidéo (12 entrées - 4 sorties) / Analog Way",
            Switcher,
        ),
        ("Convertisseur vidéo SDI à NDI / Magewell", Converter),
        ("Matrice Vidéo / Blackmagic Smart VideoHub 12x12", Matrix),
        (
            "Enregistreur vidéo H264 / Blackmagic Hyperdeck Mini",
            Recorder,
        ),
        ("Ordinateur portable / Lenovo E14", Computer),
        ("Souris pour ordinateur", Accessory),
        (
            "Console audio numérique / Allen&Heath SQ7 - 48ch",
            AudioConsole,
        ),
        ("Boitier de scène multiprise numérique", StageBox),
        ("Haut-parleur amplifié / JBL EON 15G2", Speaker),
        ("Amplificateur de haut-parleur / QSC", Amplifier),
        (
            "Cadre de gréage pour haut-parleur de basse fréquence",
            Accessory,
        ),
        ("Micro casque brun pour système sans-fil", Microphone),
        ("Petit trépied de microphone avec perche", Accessory),
        ("Station d'intercommunication, 1 canal", Intercom),
        ("Console d'éclairage / ETC", LightingConsole),
        ("Lumière d'éclairage / ETC PAR", Fixture),
        ("Leko vari-focal ETC", Fixture),
        ("Gradateur d'éclairage 12 canaux", Dimmer),
        ("Distro électrique (12x TL4 + 8x UG)", PowerDistro),
        ("Commutateur de réseau Ethernet 24 ports", NetworkSwitch),
        ("Palan à chaine pour accrochage 1/2Ton 35'", Rigging),
        ("SDI 12g 25'", Cable),
        ("Socapex 1K 104'", Cable),
        ("PCM Convertisseur HD/SDI@fibre optique", Service),
        ("Livraison à Laval en camion 20'", Service),
        ("Chef vidéo Hr", Service),
        ("Nappe noire 10' X 4' tissu", Accessory),
        ("Câblage mur LED", Accessory),
        ("Ensemble mur LED", LedTile),
        ("Serveur d'aiguillage vidéo 4K", Switcher),
        ("Contrôleur caméra motorisée / Birddog", VideoDevice),
        ("Kit 4 moniteurs personnels in-ear", AudioDevice),
        ("Lecteur-enregistreur CD double", AudioDevice),
        ("Distro d'antenne (470 à 694MHZ)", AudioDevice),
        (
            "Kit Green-Go d'intercommunication sans-fil, 2 canaux",
            Intercom,
        ),
        ("Green screen", Accessory),
        ("Machin inconnu ZX-9", Unknown),
    ] {
        assert_eq!(kind(name), want, "{name}");
    }
}

#[test]
fn a_bare_projecteur_follows_its_section_and_says_so() {
    let light: Identity = identify("Projecteur 750W", Some(Department::Lighting));
    assert_eq!((light.kind, light.sure), (Kind::Fixture, false));
    let video = identify("Projecteur 750W", None);
    assert_eq!((video.kind, video.sure), (Kind::Projector, false));
    assert_eq!(identify("Projecteur LED PAR", None).kind, Kind::Fixture);
    assert!(identify("Projecteur vidéo HD", None).sure);
}

#[test]
fn every_kind_but_unknown_has_its_own_department() {
    assert_eq!(identify("Haut-parleur", None).department, Department::Audio);
    assert_eq!(identify("Tuile LED", None).department, Department::Video);
    assert_eq!(
        identify("Distro électrique", None).department,
        Department::Electrical
    );
    assert_eq!(
        identify("Machin ZX", Some(Department::Lighting)).department,
        Department::Lighting
    );
    assert_eq!(identify("Machin ZX", None).department, Department::Other);
}

// --- library model

fn model(name: &str) -> ModelMatch {
    match_model(name, kind(name))
}

fn exact(name: &str) -> String {
    match model(name) {
        ModelMatch::Exact(id) => id,
        m => panic!("{name}: {m:?}"),
    }
}

#[test]
fn model_needs_the_brand_or_an_unmistakable_name() {
    assert_eq!(
        exact("Projecteur vidéo HD 20K lumens / Barco HDX W20"),
        "barco-hdx-w20"
    );
    assert_eq!(
        exact("Mélangeur vidéo / Analog Way Eikos 4K"),
        exact("Analog Way EIKOS 4K")
    );
    assert_eq!(
        exact("Switch réseau / Netgear M4250-10G2F-PoE+"),
        exact("NETGEAR M4250-10G2F-PoE+")
    );
    assert_eq!(model("Caméra X400"), ModelMatch::Generic("cam-generique"));
    assert_eq!(model("Console audio / Exemple Q7"), ModelMatch::None);
}

#[test]
fn a_longer_variant_is_a_suggestion_not_a_match() {
    // Not in the library: must not be placed as the plain "Barco UDX 4K40".
    match model("Projecteur vidéo / Barco UDX 4K40 Pro") {
        ModelMatch::Close(ids) => assert!(!ids.is_empty()),
        m => panic!("{m:?}"),
    }
}

#[test]
fn the_longest_model_name_wins() {
    assert_ne!(
        exact("Blackmagic ATEM Mini Pro ISO"),
        exact("Blackmagic ATEM Mini Pro")
    );
}

#[test]
fn generic_models_only_for_projectors_cameras_and_known_tv_sizes() {
    assert_eq!(
        model("Projecteur vidéo 7K / Exemple Z"),
        ModelMatch::Generic("proj-generique")
    );
    assert_eq!(
        model("Caméra 4K / Exemple"),
        ModelMatch::Generic("cam-generique")
    );
    assert_eq!(
        model("Moniteur vidéo 55'' 4K avec pied"),
        ModelMatch::Generic("tv-55")
    );
    assert_eq!(model("Moniteur vidéo 98\""), ModelMatch::None);
}

// --- figures written in a name

#[test]
fn feet_sizes_need_a_mark() {
    let ft = 304_800;
    assert_eq!(
        feet_size("Écran 9' x 16' avec rideaux"),
        Some((16 * ft, 9 * ft))
    );
    assert_eq!(
        feet_size("Écran 10'x60' - projection avant"),
        Some((60 * ft, 10 * ft))
    );
    assert_eq!(
        feet_size("Écran panoramique 4.5 x 16'"),
        Some((16 * ft, 4 * ft + ft / 2))
    );
    assert_eq!(
        feet_size("Écran 6'9\" x 12'"),
        Some((12 * ft, 6 * ft + 9 * 25_400))
    );
    assert_eq!(feet_size("Écran 7 pi x 12 pi"), Some((12 * ft, 7 * ft)));
    assert_eq!(feet_size("Écran 16x9"), None, "a ratio is not a size");
    assert_eq!(
        feet_size("Écran trépied 60\""),
        None,
        "a diagonal is not a size"
    );
    assert_eq!(feet_size("Écran"), None);
}

#[test]
fn throw_range_in_thousandths() {
    assert_eq!(
        throw_range("Lentille 1.3@1.8 pour projecteur"),
        Some((1300, 1800))
    );
    assert_eq!(
        throw_range("Lentille TLD+ 1.16 - 1.49:1"),
        Some((1160, 1490))
    );
    assert_eq!(throw_range("Lens 0.67:1"), Some((670, 670)));
    assert_eq!(
        throw_range("Lentille 0.67 pour projecteur"),
        Some((670, 670))
    );
    assert_eq!(throw_range("Lentille Exemple 0.98\" pour projecteur"), None);
    assert_eq!(throw_range("Lentille 20x pour caméra"), None);
}

// --- products

#[test]
fn same_product_on_two_lines_is_added_up_with_its_rows() {
    let csv = "Qté;Description\n2;Console X9 audio\n1;console x9  audio\n1;Machin ZX\n";
    let l = read_list(csv.as_bytes(), &ListOptions::default()).unwrap();
    let p = products(&[("a.csv", &l)]);
    assert_eq!(p.len(), 2);
    assert_eq!((p[0].quantity, p[0].sources.len()), (3, 2));
    assert_eq!(p[0].sources[1].row, 3);
    assert!(
        p[0].preselected && !p[1].preselected,
        "unknown lines wait for the operator"
    );
}

#[test]
fn item_ids_are_stable_and_one_per_unit_up_to_the_limit() {
    let csv = "Qté;Description\n3;Projecteur vidéo / Barco HDX W20\n51;Haut-parleur Z\n";
    let l = read_list(csv.as_bytes(), &ListOptions::default()).unwrap();
    let p = products(&[("a.csv", &l)]);
    let u = p[0].units();
    assert_eq!(u.len(), 3);
    assert_eq!(
        u[0],
        (
            "ps-projecteur-video-barco-hdx-w20-1".into(),
            "Barco HDX W20 1".into()
        )
    );
    let g = p[1].units();
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].1, "Haut-parleur Z ×51");
    assert_eq!(products(&[("a.csv", &l)])[0].units(), u);
}

#[test]
fn a_product_in_two_files_is_flagged() {
    let l = read_list(
        "Qté;Description\n2;Console X9 audio\n".as_bytes(),
        &ListOptions::default(),
    )
    .unwrap();
    let p = products(&[("a.csv", &l), ("b.csv", &l)]);
    assert_eq!(p[0].quantity, 4);
    assert!(p[0].in_several_files);
}

#[test]
fn a_banner_line_is_a_section_even_with_a_quantity() {
    let csv = "Qté;Description\n1;#### ÉCLAIRAGE ####\n2;Projecteur 750W\n";
    let l = read_list(csv.as_bytes(), &ListOptions::default()).unwrap();
    assert_eq!(l.lines.len(), 1);
    assert_eq!(products(&[("a.csv", &l)])[0].identity.kind, Kind::Fixture);
}

#[test]
fn an_unknown_word_with_a_library_model_is_ticked() {
    let csv = "Qté;Description\n1;Machin 15 touches / Elgato Stream Deck\n";
    let l = read_list(csv.as_bytes(), &ListOptions::default()).unwrap();
    let p = &products(&[("a.csv", &l)])[0];
    assert_eq!(p.model, ModelMatch::Exact("streamdeck".into()));
    assert!(p.preselected);
}

// --- review findings, 2026-12-26

fn csv(text: &str) -> cablepath_intake::EquipmentList {
    read_list(text.as_bytes(), &ListOptions::default()).unwrap()
}

fn read(text: &str) -> Vec<(u32, String)> {
    csv(text)
        .lines
        .into_iter()
        .map(|l| (l.quantity.unwrap(), l.name))
        .collect()
}

#[test]
fn commas_inside_names_do_not_change_the_delimiter() {
    let t = "1 rue X, bureau 2, Montréal, QC\nQté;Description\n1;Console, 32 entrées, 16 sorties, Dante\n2;Écran\n";
    assert_eq!(read(t).len(), 2);
}

#[test]
fn an_inch_mark_does_not_swallow_the_next_lines() {
    let got = read("Qty,Item\n1,Monitor 55\"\n4,Speaker\n1,Monitor 24\"\n");
    assert_eq!(
        got,
        [
            (1, "Monitor 55\"".into()),
            (4, "Speaker".into()),
            (1, "Monitor 24\"".into())
        ]
    );
    // A properly quoted cell still works.
    assert_eq!(
        read("Qty,Item\n1,\"Monitor 55\"\", black\"\n")[0].1,
        "Monitor 55\", black"
    );
}

#[test]
fn every_line_after_the_header_is_accounted_for() {
    let t =
        "Qty,Item\n,HDX-W20\n2,Speaker\n,Sous-basse JBL\nVIDEO,\n,DIVERS\n3,\nTotal,12\n1,Mixer\n";
    let l = csv(t);
    let seen: std::collections::BTreeSet<usize> = l
        .lines
        .iter()
        .map(|x| x.row)
        .chain(l.skipped.iter().map(|s| s.row))
        .collect();
    assert_eq!(seen, (2..=9).collect());
    let one = csv("VIDEO\n1 x Barco HDX W20\n");
    assert!(one.lines.is_empty());
    assert!(one.skipped.iter().any(|s| s.text.contains("HDX")));
}

#[test]
fn english_and_mixed_names_are_what_their_last_noun_says() {
    use Kind::*;
    for (name, want) in [
        ("Projector screen 9' x 16'", ProjectionScreen),
        ("Projector lens 1.3-1.8:1", ProjectorLens),
        ("Mic stand", Accessory),
        ("Speaker stand", Accessory),
        ("Projector mount", Accessory),
        ("Microphone cable 25'", Cable),
        ("Table de mixage Exemple", AudioConsole),
        ("Écran DEL 3.9mm", LedTile),
        ("LED screen", LedTile),
        ("Écran 55\"", Display),
        ("Écran trépied 60\"", ProjectionScreen),
        ("Main speakers", Speaker),
        ("Main-d'oeuvre", Service),
        ("SDI 12G distribution amplifier", Converter),
        ("HDMI 4x4 matrix", Matrix),
    ] {
        assert_eq!(kind(name), want, "{name}");
    }
}

#[test]
fn a_model_named_after_pour_is_not_the_product() {
    let t = "Qté;Description\n1;Télécommande pour Blackmagic ATEM Mini\n";
    let p = &products(&[("a", &csv(t))])[0];
    assert_eq!((p.model.clone(), p.preselected), (ModelMatch::None, false));
    assert!(matches!(
        model("Blackmagic ATEM Mini SDI Pro ISO"),
        ModelMatch::Close(_)
    ));
}

#[test]
fn the_part_column_tells_two_products_apart() {
    let t = "Qty,Description,Part\n2,Video projector,HDX-W20\n1,Video projector,ZZ-4K40\n1,Speaker,1234\n1,Speaker,1235\n";
    let p = products(&[("a", &csv(t))]);
    assert_eq!(p.iter().map(|p| p.quantity).collect::<Vec<_>>(), [2, 1, 2]);
    assert_eq!(p[0].model, ModelMatch::Exact("barco-hdx-w20".into()));
    assert_eq!(p[0].short, "HDX-W20");
}

#[test]
fn names_that_differ_by_a_mark_keep_apart() {
    let t = "Qté;Description\n1;Pulse 4K\n1;Pulse+ 4K\n1;Écran 9' x 16'\n1;Écran 9\" x 16\"\n1;Zed 1.5\n1;Zed 15\n";
    assert_eq!(products(&[("a", &csv(t))]).len(), 6);
}

#[test]
fn an_unlisted_quantity_header_is_understood_and_two_are_reported() {
    assert_eq!(read("Qty Shipped,Item\n2,Machin ZX\n3,Speaker\n").len(), 2);
    let l = csv("Item,Qty Ordered,Qty Shipped\nSpeaker,4,3\n");
    assert_eq!(l.lines[0].quantity, Some(4));
    assert!(l.skipped.iter().any(|s| s.reason.contains("deux colonnes")));
}

#[test]
fn a_lone_line_ends_the_section() {
    let l = csv("Qté;Description\n;ÉCLAIRAGE\n1;Lampe\n;Régie\n1;Projecteur 750W\n");
    assert_eq!(l.lines[1].section, "");
}

#[test]
fn a_thousands_separator_is_not_a_decimal() {
    let l = csv("Qté;Description\n2.000;Haut-parleur\n1,000;Micro\n");
    assert!(l.lines.is_empty());
    assert_eq!(l.skipped.len(), 2);
}

#[test]
fn a_count_before_a_size_is_not_a_side() {
    let ft = 304_800;
    assert_eq!(feet_size("Écran 2 x 10' x 17'"), Some((17 * ft, 10 * ft)));
}

#[test]
fn two_files_with_one_name_are_two_files() {
    let l = csv("Qté;Description\n2;Console X9 audio\n");
    assert!(products(&[("liste.xlsx", &l), ("liste.xlsx", &l)])[0].in_several_files);
}

#[test]
fn an_uncertain_reading_is_not_ticked() {
    let p = products(&[("a", &csv("Qté;Description\n2;Projecteur 750W\n"))]);
    assert!(!p[0].identity.sure && !p[0].preselected);
}

#[test]
fn twenty_thousand_lines_read_in_reasonable_time() {
    let mut t = String::from("Qté;Description\n");
    for i in 0..19_999 {
        t.push_str(&format!("1;Machin {i} / Blackmagic Z{i} modèle\n"));
    }
    let start = std::time::Instant::now();
    assert_eq!(products(&[("a", &csv(&t))]).len(), 19_999);
    assert!(start.elapsed().as_secs() < 60, "{:?}", start.elapsed());
}

#[test]
fn pdf_with_centred_headers_keeps_each_value_in_its_column() {
    let l = read_list(
        include_bytes!("fixtures/synthetic-equipment-centred.pdf"),
        &ListOptions::default(),
    )
    .unwrap();
    let got: Vec<_> = l
        .lines
        .iter()
        .map(|x| {
            (
                x.quantity.unwrap(),
                x.name.as_str(),
                x.manufacturer.as_str(),
                x.notes.as_str(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            (2, "Écran", "Exemple", "neuf"),
            (12, "Projecteur vidéo Barco HDX W20", "", ""),
            (
                1,
                "Console audio numérique 48 voies avec boitier de transport noir",
                "Zed",
                ""
            ),
            (104, "Microphone lavalier", "Exemple", "piles"),
        ],
        "{:?}",
        l.skipped
    );
}

// --- a packing checklist made of blocks (cable prep form)

#[test]
fn a_checklist_of_blocks_reads_each_block_with_its_title() {
    // Two blocks side by side: quantity, OUT, item. Titles repeat down the sheet; a block
    // heading with no title ends the section above it.
    let csv = "\
QTÉ,OUT,CAT-6,,QTY,OUT,GAFFER\n\
,,Cat 6 - 10',,2,,GAFFER NOIR 2\"\n\
4,x,Cat 6 - 25',,,,GAFFER BLANC 2\"\n\
0,,Cat 6 - 50',,1,,GAFFER ROUGE 2\"\n\
QTÉ,OUT,,,,,\n\
3,,xlr 25',,,,\n";
    let l = read_list(csv.as_bytes(), &ListOptions::default()).unwrap();
    assert_eq!(l.header_line, Some(1));
    let got: Vec<_> = l
        .lines
        .iter()
        .map(|x| (x.section.as_str(), x.name.as_str(), x.quantity.unwrap()))
        .collect();
    assert_eq!(
        got,
        [
            ("CAT-6", "Cat 6 - 25'", 4),
            ("", "xlr 25'", 3),
            ("GAFFER", "GAFFER NOIR 2\"", 2),
            ("GAFFER", "GAFFER ROUGE 2\"", 1),
        ]
    );
    // Every item is read or named in the skipped lines with its reason.
    let why = |name: &str| l.skipped.iter().find(|s| s.text == name).map(|s| s.reason);
    assert_eq!(why("Cat 6 - 10'"), Some("quantité absente"));
    assert_eq!(why("Cat 6 - 50'"), Some("quantité 0"));
    assert_eq!(why("GAFFER BLANC 2\""), Some("quantité absente"));
    // One block heading alone is no checklist: the usual reading applies.
    let one = read_list(
        b"QT\xc9,OUT,CAT-6\n2,,Cat 6 - 25'\n",
        &ListOptions::default(),
    )
    .unwrap();
    assert!(one.lines.is_empty());
}
