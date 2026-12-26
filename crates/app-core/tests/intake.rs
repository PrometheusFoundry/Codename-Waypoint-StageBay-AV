//! Project intake (ADR-0016): staging, review state and apply. All data is synthetic.
//!
//! Hand-read from `synthetic-equipment.pdf`: 2 projectors (Barco HDX W20), 2 lenses
//! "1.3@1.8", 2 screens 9' x 16', 3 monitors 55'', 12 SDI cables, 1 audio console,
//! 4 handheld microphones, 8 lighting fixtures, 1 tripod, 1 delivery, 1 unknown machine.

use base64::Engine as _;
use cablepath_app_core::ProjectWorkspace;
use cablepath_app_dto::i18n_msg::ExportLang;
use cablepath_app_dto::intake::{
    IntakeChoicesDto, IntakeFileDto, IntakeProductDto, IntakeReportDto, IntakeScreenChoiceDto,
    IntakeStateDto, IntakeWallChoiceDto,
};
use cablepath_project_store::ProjectStore;
use std::path::{Path, PathBuf};

const PDF: &[u8] = include_bytes!("../../intake/tests/fixtures/synthetic-equipment.pdf");
const DXF: &[u8] = include_bytes!("../../../fixtures/synthetic/dxf/synthetic-venue-mm-r2018.dxf");
const CABLES: &str = "Câble,De,À\nA1,RACK-01,SPK-L\nA2,RACK-01,SPK-R\n";
const FOOT: i64 = 304_800;
const AT: &str = "2026-12-26T10:00:00Z";
const AVO: &str = r#"{"version":1,
 "nodes":[{"id":"a","data":{"libraryId":"x","label":"A","section":"VIDEO","ports":{}}},
          {"id":"b","data":{"libraryId":"y","label":"B","section":"VIDEO","ports":{}}}],
 "edges":[{"id":"e","source":"a","sourceHandle":"o1","target":"b","targetHandle":"i1"}]}"#;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-intake-t-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A new project and a source file in the same scratch folder.
fn project(name: &str) -> (PathBuf, ProjectWorkspace) {
    let dir = scratch(name);
    let ws = ProjectWorkspace::create(&dir.join("p.cablepath")).unwrap();
    (dir, ws)
}

/// The session of the open staging area, as the page sends it back.
fn sid(ws: &ProjectWorkspace) -> String {
    ws.intake_state().unwrap().session
}

fn tick(ws: &mut ProjectWorkspace, file: &str, on: bool) -> IntakeStateDto {
    let session = sid(ws);
    ws.intake_tick(&session, file, on).unwrap()
}

fn ticked(st: &IntakeStateDto) -> Vec<&str> {
    st.files
        .iter()
        .filter(|f| f.ticked)
        .map(|f| f.name.as_str())
        .collect()
}

fn put(dir: &Path, name: &str, bytes: &[u8]) -> String {
    let p = dir.join(name);
    std::fs::write(&p, bytes).unwrap();
    p.to_string_lossy().into_owned()
}

fn add(ws: &mut ProjectWorkspace, dir: &Path, name: &str, bytes: &[u8]) -> IntakeFileDto {
    let path = put(dir, name, bytes);
    let st = ws.intake_add(&sid(ws), &[path]).unwrap();
    st.files.last().unwrap().clone()
}

fn product<'a>(st: &'a IntakeStateDto, part: &str) -> &'a IntakeProductDto {
    st.products
        .iter()
        .find(|p| p.name.contains(part))
        .unwrap_or_else(|| panic!("{part}: {:?}", st.products))
}

fn gear(ws: &ProjectWorkspace) -> cablepath_gear::Gear {
    match ws.state().unwrap().gear {
        Some(j) => serde_json::from_str(&j).unwrap(),
        None => Default::default(),
    }
}

fn led(ws: &ProjectWorkspace) -> cablepath_ledwall::LedProject {
    match ws.state().unwrap().led_project {
        Some(j) => serde_json::from_str(&j).unwrap(),
        None => Default::default(),
    }
}

fn rigging(ws: &ProjectWorkspace) -> cablepath_rigging::project::RiggingProject {
    match ws.state().unwrap().rigging {
        Some(j) => serde_json::from_str(&j).unwrap(),
        None => Default::default(),
    }
}

/// Everything the review offers for these files.
fn all_of(st: &IntakeStateDto) -> IntakeChoicesDto {
    IntakeChoicesDto {
        session: st.session.clone(),
        revision: st.revision,
        products: st
            .products
            .iter()
            .filter(|p| p.preselected)
            .map(|p| p.key.clone())
            .collect(),
        screens: st
            .screens
            .iter()
            .filter_map(|s| {
                Some(IntakeScreenChoiceDto {
                    id: s.id.clone(),
                    width_um: s.width_um?,
                    height_um: s.height_um?,
                    px_w: s.px_w,
                    px_h: s.px_h,
                })
            })
            .collect(),
        projectors: st.projectors.iter().map(|p| p.id.clone()).collect(),
        microphones: st.microphones_free && !st.microphones.is_empty(),
        ..Default::default()
    }
}

fn ok(report: &IntakeReportDto) {
    assert!(report.results.iter().all(|r| r.ok), "{:?}", report.results);
}

fn added(report: &IntakeReportDto, subject: &str) -> u32 {
    report
        .results
        .iter()
        .find(|r| r.subject == subject)
        .unwrap_or_else(|| panic!("{subject}: {:?}", report.results))
        .added
}

#[test]
fn review_of_the_synthetic_sheet_says_what_would_be_added_and_writes_nothing() {
    let (dir, mut ws) = project("review");
    let f = add(&mut ws, &dir, "liste.pdf", PDF);
    assert_eq!(
        (f.kind.as_str(), f.detected.as_str()),
        ("equipment", "equipment")
    );
    assert_eq!((f.problem.as_str(), f.ticked), ("", true));
    assert_eq!(f.size, PDF.len() as u64);
    assert!(!f.already_known);
    assert!(f.line_count >= 11);
    assert!(
        f.skipped
            .iter()
            .any(|s| s.text.contains("Accessoire sans quantité"))
    );
    assert!(!Path::new(&f.path).starts_with(dir.join("p.cablepath")));
    assert_eq!(std::fs::read(&f.path).unwrap(), PDF);

    let st = ws.intake_state().unwrap();
    assert_eq!(st.rules_version, cablepath_intake::RULES_VERSION);
    let p = product(&st, "Projecteur");
    assert_eq!(
        (p.quantity, p.new_count, p.present_count, p.extra_count),
        (2, 2, 0, 0)
    );
    assert_eq!(
        (p.kind.as_str(), p.department.as_str()),
        ("projector", "video")
    );
    assert_eq!(p.matched, "exact");
    assert_eq!(p.model.as_ref().unwrap().id, "barco-hdx-w20");
    assert_eq!(p.sources.len(), 1);
    assert_eq!(
        (p.sources[0].file.as_str(), p.sources[0].page),
        ("liste.pdf", Some(1))
    );
    assert_eq!(product(&st, "Moniteur").model.as_ref().unwrap().id, "tv-55");
    assert_eq!(product(&st, "Moniteur").matched, "generic");
    assert_eq!(product(&st, "Machin").matched, "none");
    assert!(!product(&st, "Machin").preselected);

    assert_eq!(st.screens.len(), 2);
    let s = &st.screens[0];
    assert_eq!((s.width_um, s.height_um), (Some(16 * FOOT), Some(9 * FOOT)));
    // "HD" in the projector's name, and an assumption either way.
    assert_eq!(
        (s.px_w, s.px_h, s.pixels_assumed, s.present),
        (1920, 1080, true, false)
    );
    assert!(s.id.starts_with("psc-"));
    assert_ne!(st.screens[0].name, st.screens[1].name);

    assert_eq!(st.projectors.len(), 2);
    let j = &st.projectors[0];
    assert_eq!(j.label, "Barco HDX W20 1");
    assert_eq!((j.throw_min_milli, j.throw_max_milli), (1300, 1800));
    assert!(j.lens_name.contains("1.3@1.8"));
    assert_eq!(j.wanted_width_um, Some(16 * FOOT));

    assert_eq!(
        st.microphones,
        [
            "Exemple M58 1",
            "Exemple M58 2",
            "Exemple M58 3",
            "Exemple M58 4"
        ]
    );
    assert!(st.microphones_free);
    assert!(st.led.is_empty());
    assert!(st.led_tiles.iter().any(|t| t.id == "led-absen-pl19"));

    let w = ws.state().unwrap();
    assert_eq!(
        (w.gear, w.led_project, w.rigging, w.audio_strips),
        (None, None, None, None)
    );
}

#[test]
fn apply_fills_gear_video_projection_and_audio_and_records_the_evidence() {
    let (dir, mut ws) = project("apply");
    add(&mut ws, &dir, "liste.pdf", PDF);
    let st = ws.intake_state().unwrap();
    let mut choices = all_of(&st);
    let keys: Vec<String> = ["Projecteur", "Moniteur", "Console", "Microphone"]
        .iter()
        .map(|n| product(&st, n).key.clone())
        .collect();
    choices.products = keys.clone();
    let staged = st.files[0].path.clone();

    let report = ws.intake_apply(&choices, AT).unwrap();
    ok(&report);
    // 2 projectors + 3 monitors + 1 console + 4 microphones.
    assert_eq!(added(&report, "gear"), 10);
    assert_eq!(added(&report, "screens"), 2);
    assert_eq!(added(&report, "projectors"), 2);
    assert_eq!(added(&report, "microphones"), 4);
    assert!(report.left.files.is_empty());
    assert!(!Path::new(&staged).exists());

    let g = gear(&ws);
    assert_eq!(g.items.len(), 10);
    let id = format!("ps-{}-1", keys[0]);
    let it = g.item(&id).unwrap();
    assert_eq!(
        (it.name.as_str(), it.group.as_str()),
        ("Barco HDX W20 1", "Vidéo")
    );
    assert_eq!(it.library.as_ref().unwrap().model, "barco-hdx-w20");
    assert!(it.ports().count() > 0);
    assert!(it.notes.starts_with("liste.pdf, ligne "), "{}", it.notes);
    assert!(it.notes.ends_with(", page 1"), "{}", it.notes);

    let l = led(&ws);
    assert_eq!(l.screens.len(), 2);
    assert_eq!(l.screens[0].width.um(), 16 * FOOT);
    assert_eq!(l.screens[0].height.um(), 9 * FOOT);

    let r = rigging(&ws);
    assert_eq!(r.projectors.len(), 2);
    assert_eq!(
        r.projectors[0].distance.um(),
        0,
        "the distance is never guessed"
    );
    assert_eq!(r.projectors[0].wanted_width.um(), 16 * FOOT);
    assert_eq!(r.projectors[0].lens.throw_min_milli, 1300);
    assert_eq!(r.projectors[0].lens.shift_up_milli, None);

    let a = ws.state().unwrap().audio_strips.unwrap();
    let scene = cablepath_audio::scene::Scene::parse(&a).unwrap();
    assert_eq!(scene.strips.len(), 4);
    assert_eq!(
        (
            scene.strips[3].kind.as_str(),
            scene.strips[3].n,
            scene.strips[3].name.as_deref()
        ),
        ("ch", 4, Some("Exemple M58 4"))
    );

    let record = ProjectStore::open(&dir.join("p.cablepath"))
        .unwrap()
        .load_intake()
        .unwrap()
        .unwrap();
    let record: serde_json::Value = serde_json::from_str(&record).unwrap();
    assert_eq!(record["format"], 1);
    let a0 = &record["applies"][0];
    assert_eq!(a0["rules"], cablepath_intake::RULES_VERSION);
    assert_eq!(a0["files"][0]["name"], "liste.pdf");
    assert_eq!(a0["files"][0]["sha256"].as_str().unwrap().len(), 64);
    assert_eq!(a0["files"][0]["kind"], "equipment");
    assert_eq!(a0["created"]["gear"].as_array().unwrap().len(), 10);
    assert_eq!(a0["created"]["screens"].as_array().unwrap().len(), 2);
    assert_eq!(a0["created"]["projectors"].as_array().unwrap().len(), 2);
    assert_eq!(a0["created"]["microphones"].as_array().unwrap().len(), 4);
    let lines = a0["lines"].as_array().unwrap();
    assert!(
        lines
            .iter()
            .any(|l| l["quantity_raw"] == "8" && l["page"] == 2)
    );
    assert!(
        lines
            .iter()
            .all(|l| l["file"] == "liste.pdf" && l["raw"].is_array())
    );
}

#[test]
fn the_same_sheet_twice_adds_nothing_a_larger_one_only_the_missing_units() {
    let (dir, mut ws) = project("twice");
    add(&mut ws, &dir, "liste.pdf", PDF);
    let st = ws.intake_state().unwrap();
    ok(&ws.intake_apply(&all_of(&st), AT).unwrap());
    let first = gear(&ws);
    let (led1, rig1) = (led(&ws), rigging(&ws));

    // The operator renames an item and edits its notes.
    let key = slug_of(&first, "Barco HDX W20 1");
    let mut edited = first.clone();
    for i in &mut edited.items {
        if i.id == key {
            i.name = "Projecteur cour".into();
            i.notes = "à vérifier".into();
        }
    }
    ws.set_gear(Some(&serde_json::to_string(&edited).unwrap()))
        .unwrap();

    let f = add(&mut ws, &dir, "liste.pdf", PDF);
    assert!(f.already_known);
    let st = ws.intake_state().unwrap();
    let p = product(&st, "Projecteur");
    assert_eq!((p.new_count, p.present_count), (0, 2));
    assert!(st.screens.iter().all(|s| s.present));
    assert!(st.projectors.iter().all(|s| s.present));
    assert!(!st.microphones_free);
    let report = ws.intake_apply(&all_of(&st), AT).unwrap();
    ok(&report);
    assert_eq!(added(&report, "gear"), 0);
    assert_eq!(gear(&ws), edited);
    assert_eq!((led(&ws), rigging(&ws)), (led1, rig1));

    // A later sheet with one more projector.
    let csv = "Qté;Description\n3;Projecteur vidéo HD 20K lumens / Barco HDX W20\n";
    add(&mut ws, &dir, "liste-2.csv", csv.as_bytes());
    let st = ws.intake_state().unwrap();
    let p = product(&st, "Projecteur");
    assert_eq!((p.new_count, p.present_count, p.extra_count), (1, 2, 0));
    let report = ws.intake_apply(&all_of(&st), AT).unwrap();
    ok(&report);
    assert_eq!(added(&report, "gear"), 1);
    let g = gear(&ws);
    assert_eq!(g.items.len(), edited.items.len() + 1);
    assert_eq!(g.item(&key).unwrap().name, "Projecteur cour");

    // A smaller sheet is reported only.
    let csv = "Qté;Description\n1;Projecteur vidéo HD 20K lumens / Barco HDX W20\n";
    add(&mut ws, &dir, "liste-3.csv", csv.as_bytes());
    let st = ws.intake_state().unwrap();
    let p = product(&st, "Projecteur");
    assert_eq!((p.new_count, p.present_count, p.extra_count), (0, 1, 2));
    ok(&ws.intake_apply(&all_of(&st), AT).unwrap());
    assert_eq!(gear(&ws), g);

    let record = ProjectStore::open(&dir.join("p.cablepath"))
        .unwrap()
        .load_intake()
        .unwrap()
        .unwrap();
    let record: serde_json::Value = serde_json::from_str(&record).unwrap();
    assert_eq!(record["applies"].as_array().unwrap().len(), 4);
}

fn slug_of(g: &cablepath_gear::Gear, name: &str) -> String {
    g.items.iter().find(|i| i.name == name).unwrap().id.clone()
}

fn speakers(ws: &mut ProjectWorkspace, dir: &Path, n: u32) -> IntakeStateDto {
    ws.intake_discard(&sid(ws)).unwrap();
    let csv = format!("Qté;Description\n{n};Haut-parleur Z9\n");
    add(ws, dir, "hp.csv", csv.as_bytes());
    ws.intake_state().unwrap()
}

fn counts(st: &IntakeStateDto) -> (u32, u32, u32) {
    let p = &st.products[0];
    (p.new_count, p.present_count, p.extra_count)
}

#[test]
fn a_lot_stays_a_lot_and_a_different_quantity_is_only_reported() {
    let (dir, mut ws) = project("lot");
    let st = speakers(&mut ws, &dir, 60);
    assert_eq!(counts(&st), (1, 0, 0));
    ok(&ws.intake_apply(&all_of(&st), AT).unwrap());
    let lot = gear(&ws);
    assert_eq!(
        (lot.items.len(), lot.items[0].name.as_str()),
        (1, "Haut-parleur Z9 ×60")
    );
    assert!(lot.items[0].id.ends_with("-lot"));

    let st = speakers(&mut ws, &dir, 2);
    assert_eq!(counts(&st), (0, 1, 58));
    ok(&ws.intake_apply(&all_of(&st), AT).unwrap());
    assert_eq!(gear(&ws), lot);

    let st = speakers(&mut ws, &dir, 70);
    assert_eq!(counts(&st), (0, 1, 0));
    let report = ws.intake_apply(&all_of(&st), AT).unwrap();
    let note = report.results.iter().find(|r| !r.ok).unwrap();
    assert!(
        note.message.contains("70") && note.message.contains("60"),
        "{note:?}"
    );
    assert_ne!(
        cablepath_app_dto::i18n_msg::translate(&note.message),
        note.message
    );
    assert_eq!(gear(&ws), lot);
}

#[test]
fn units_already_there_grow_by_units_even_past_the_lot_size() {
    let (dir, mut ws) = project("units");
    let st = speakers(&mut ws, &dir, 2);
    ok(&ws.intake_apply(&all_of(&st), AT).unwrap());
    let st = speakers(&mut ws, &dir, 60);
    assert_eq!(counts(&st), (58, 2, 0));
    ok(&ws.intake_apply(&all_of(&st), AT).unwrap());
    let g = gear(&ws);
    assert_eq!(g.items.len(), 60);
    assert!(g.items.iter().all(|i| !i.id.ends_with("-lot")));
    assert_eq!(g.items[59].name, "Haut-parleur Z9 60");

    let st = speakers(&mut ws, &dir, 501);
    let e = ws.intake_apply(&all_of(&st), AT).unwrap_err().to_string();
    assert_ne!(cablepath_app_dto::i18n_msg::translate(&e), e, "{e}");
    assert_eq!(gear(&ws), g);
}

#[test]
fn two_files_with_one_name_stay_apart_in_the_review() {
    let (dir, mut ws) = project("same-name");
    let csv = "Qté;Description\n2;Console X9 audio\n".as_bytes();
    add(&mut ws, &dir, "liste.csv", csv);
    let second = add(&mut ws, &dir, "liste.csv", csv);
    assert_eq!(second.name, "liste.csv (2)");
    assert_eq!(second.kind, "equipment");
    let third = add(&mut ws, &dir, "liste.csv", csv);
    assert_eq!(third.name, "liste.csv (3)");
    let st = ws.intake_state().unwrap();
    let files: Vec<&str> = st.products[0]
        .sources
        .iter()
        .map(|s| s.file.as_str())
        .collect();
    assert_eq!(files, ["liste.csv", "liste.csv (2)", "liste.csv (3)"]);
    assert!(st.products[0].in_several_files);
    assert_eq!(st.products[0].quantity, 6);
}

#[test]
fn only_ticked_files_and_ticked_products_count_and_three_hundred_units_are_quick() {
    let (dir, mut ws) = project("ticked");
    let many: String = (0..6)
        .map(|i| format!("50;Projecteur vidéo {i} / Barco HDX W20\n"))
        .collect();
    let a = add(
        &mut ws,
        &dir,
        "a.csv",
        format!("Qté;Description\n{many}").as_bytes(),
    );
    let b = add(
        &mut ws,
        &dir,
        "b.csv",
        "Qté;Description\n2;Console X9 audio\n".as_bytes(),
    );
    let st = ws.intake_state().unwrap();
    let _ = (st, &a);
    let st = tick(&mut ws, &b.id, false);
    let mut c = all_of(&st);
    c.screens.clear();
    c.projectors.clear();
    let t = std::time::Instant::now();
    let report = ws.intake_apply(&c, AT).unwrap();
    eprintln!("300 units placed in {:?}", t.elapsed());
    ok(&report);
    assert_eq!(gear(&ws).items.len(), 300);
    assert_eq!(report.left.files.len(), 1);
    assert_eq!(report.left.files[0].id, b.id);
}

#[test]
fn bad_choices_are_refused_before_anything_is_written() {
    let (dir, mut ws) = project("refuse");
    add(&mut ws, &dir, "liste.pdf", PDF);
    put(&dir, "venue.dxf", DXF);
    add(&mut ws, &dir, "venue.dxf", DXF);
    let st = ws.intake_state().unwrap();
    let good = all_of(&st);
    let screen = good.screens[0].clone();
    let bad: Vec<IntakeChoicesDto> = vec![
        IntakeChoicesDto {
            products: vec!["nope".into()],
            ..good.clone()
        },
        IntakeChoicesDto {
            projectors: vec!["nope".into()],
            ..good.clone()
        },
        IntakeChoicesDto {
            models: vec![(good.products[0].clone(), "cam-generique".into())],
            ..good.clone()
        },
        IntakeChoicesDto {
            screens: vec![IntakeScreenChoiceDto {
                width_um: 0,
                ..screen.clone()
            }],
            ..good.clone()
        },
        IntakeChoicesDto {
            screens: vec![IntakeScreenChoiceDto {
                height_um: 1_000_000_001,
                ..screen.clone()
            }],
            ..good.clone()
        },
        IntakeChoicesDto {
            screens: vec![IntakeScreenChoiceDto {
                px_w: 0,
                ..screen.clone()
            }],
            ..good.clone()
        },
        IntakeChoicesDto {
            screens: vec![IntakeScreenChoiceDto {
                id: "psc-nope-1".into(),
                ..screen
            }],
            ..good.clone()
        },
        IntakeChoicesDto {
            walls: vec![IntakeWallChoiceDto {
                product_key: "nope".into(),
                tile_id: "led-absen-pl19".into(),
                cols: 4,
                rows: 2,
            }],
            ..good.clone()
        },
    ];
    for mut c in bad {
        c.session = st.session.clone();
        let e = ws.intake_apply(&c, AT).unwrap_err().to_string();
        assert!(!e.is_empty());
        assert_ne!(
            cablepath_app_dto::i18n_msg::translate(&e),
            e,
            "no English: {e}"
        );
    }
    let w = ws.state().unwrap();
    assert_eq!(
        (w.gear, w.led_project, w.rigging, w.drawing_name),
        (None, None, None, None)
    );
    assert_eq!(ws.intake_state().unwrap().files.len(), 2);
}

#[test]
fn an_unreadable_document_is_an_error_and_is_not_replaced() {
    let (dir, mut ws) = project("unreadable");
    add(&mut ws, &dir, "liste.pdf", PDF);
    let st = ws.intake_state().unwrap();
    ProjectStore::open(&dir.join("p.cablepath"))
        .unwrap()
        .save_gear(Some("{\"items\":5}"))
        .unwrap();
    assert!(ws.intake_apply(&all_of(&st), AT).is_err());
    let store = ProjectStore::open(&dir.join("p.cablepath")).unwrap();
    assert_eq!(store.load_gear().unwrap().unwrap(), "{\"items\":5}");
    assert_eq!(store.load_led_project().unwrap(), None);
    assert_eq!(store.load_intake().unwrap(), None);
}

#[test]
fn led_walls_need_columns_and_rows_and_use_the_library_tile() {
    let (dir, mut ws) = project("led");
    let csv = "Qté;Description\n24;Tuile LED / Absen PL 1.9mm\n";
    add(&mut ws, &dir, "led.csv", csv.as_bytes());
    let st = ws.intake_state().unwrap();
    assert_eq!(st.led.len(), 1);
    let w = &st.led[0];
    assert_eq!(
        (w.quantity, w.tile_id.as_deref(), w.present),
        (24, Some("led-absen-pl19"), false)
    );
    let mut c = all_of(&st);
    c.products.clear();
    c.walls = vec![IntakeWallChoiceDto {
        product_key: w.product_key.clone(),
        tile_id: "led-absen-pl19".into(),
        cols: 501,
        rows: 4,
    }];
    assert!(ws.intake_apply(&c, AT).is_err());
    assert_eq!(ws.state().unwrap().led_project, None);
    c.walls[0].cols = 6;
    let report = ws.intake_apply(&c, AT).unwrap();
    ok(&report);
    assert_eq!(added(&report, "walls"), 1);
    let l = led(&ws);
    assert_eq!((l.walls[0].cols, l.walls[0].rows), (6, 4));
    assert_eq!(l.panel_types[l.walls[0].panel_type].px_w, 256);
    add(&mut ws, &dir, "led.csv", csv.as_bytes());
    assert!(ws.intake_state().unwrap().led[0].present);
}

#[test]
fn drawing_cable_sheet_and_document_survive_the_staging_folder() {
    let (dir, mut ws) = project("files");
    let d = add(&mut ws, &dir, "venue.dxf", DXF);
    let c = add(&mut ws, &dir, "cables.csv", CABLES.as_bytes());
    let n = add(&mut ws, &dir, "notes.docx", b"synthetic notes");
    assert_eq!(
        (d.kind.as_str(), c.kind.as_str(), n.kind.as_str()),
        ("drawing", "cables", "document")
    );
    assert_eq!((c.line_count, c.review.as_str(), c.ticked), (2, "", true));
    assert!(d.ticked && n.ticked);
    let staging = Path::new(&d.path)
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let st = ws.intake_state().unwrap();
    let report = ws.intake_apply(&all_of(&st), AT).unwrap();
    ok(&report);
    assert_eq!(added(&report, "cables.csv"), 2);
    assert!(report.left.files.is_empty());
    let state = ws.state().unwrap();
    assert_eq!(
        (state.drawing_name.as_deref(), state.planned_count),
        (Some("venue.dxf"), 2)
    );
    // A second cable sheet is not ticked: the project has planned lines.
    let c = add(&mut ws, &dir, "cables.csv", CABLES.as_bytes());
    assert!(c.already_known && !c.ticked);
    drop(ws);
    assert!(!staging.exists(), "closing the project removes the copies");

    let ws = ProjectWorkspace::open(&dir.join("p.cablepath")).unwrap();
    let state = ws.state().unwrap();
    assert!(state.notices.is_empty(), "{:?}", state.notices);
    assert_eq!(
        (state.drawing_name.as_deref(), state.planned_count),
        (Some("venue.dxf"), 2)
    );
    let store = ProjectStore::open(&dir.join("p.cablepath")).unwrap();
    assert_eq!(store.sources().unwrap().len(), 3);
}

#[test]
fn a_failed_file_stays_staged_and_does_not_stop_the_others() {
    let (dir, mut ws) = project("fail");
    let x = add(&mut ws, &dir, "broken.dxf", b"not a drawing");
    add(&mut ws, &dir, "notes.txt", b"bonjour");
    let amb = add(&mut ws, &dir, "amb.csv", b"Foo,Bar,Baz\n1,2,3\n");
    let st = ws
        .intake_set(&sid(&ws), &amb.id, Some("cables"), None, None, None, None)
        .unwrap();
    let f = st.files.iter().find(|f| f.id == amb.id).unwrap();
    assert!(f.review == "columns" && !f.ticked);
    assert!(!f.head.is_empty());
    // It cannot be ticked: the columns are chosen in the sheet review.
    let session = sid(&ws);
    assert!(ws.intake_tick(&session, &amb.id, true).is_err());
    let st = ws.intake_state().unwrap();
    let report = ws.intake_apply(&all_of(&st), AT).unwrap();
    let by = |n: &str| report.results.iter().find(|r| r.subject == n).unwrap();
    assert!(by("notes.txt").ok);
    assert!(!by("broken.dxf").ok);
    assert_eq!(report.results.len(), 2);
    let left: Vec<_> = report.left.files.iter().map(|f| f.id.clone()).collect();
    assert_eq!(left, [x.id.clone(), amb.id.clone()]);
    assert!(Path::new(&x.path).exists());
    // What is left keeps its tick.
    assert_eq!(ticked(&report.left), ["broken.dxf"]);
}

#[test]
fn at_most_one_cable_sheet_is_ticked_and_only_it_is_applied() {
    let (dir, mut ws) = project("two-cables");
    let a = add(&mut ws, &dir, "a.csv", CABLES.as_bytes());
    let b = add(&mut ws, &dir, "b.csv", "Câble,De,À\nB1,X,Y\n".as_bytes());
    assert!(a.ticked && !b.ticked);
    assert_eq!(ticked(&tick(&mut ws, &b.id, true)), ["b.csv"]);
    assert_eq!(ticked(&tick(&mut ws, &a.id, true)), ["a.csv"]);
    let st = ws.intake_state().unwrap();
    let report = ws.intake_apply(&all_of(&st), AT).unwrap();
    ok(&report);
    assert_eq!(report.results.len(), 1);
    assert_eq!(ws.state().unwrap().planned_count, 2);
    assert_eq!(report.left.files.len(), 1);
    assert!(!report.left.files[0].ticked);
}

#[test]
fn the_review_and_the_apply_use_exactly_the_ticked_files() {
    let (dir, mut ws) = project("ticks");
    let pdf = add(&mut ws, &dir, "liste.pdf", PDF);
    // A second lens and a second screen size in another file make both ambiguous.
    let extra = "Qté;Description\n1;Lentille 0.8:1 pour projecteur\n1;Écran 10' x 20'\n";
    let other = add(&mut ws, &dir, "autre.csv", extra.as_bytes());
    let st = ws.intake_state().unwrap();
    assert_eq!(st.screens.len(), 3);
    assert_eq!(st.projectors[0].lens_name, "");
    assert_eq!(st.projectors[0].wanted_width_um, None);
    let stale = all_of(&st);

    let st = tick(&mut ws, &other.id, false);
    assert_eq!(st.screens.len(), 2);
    assert_eq!(st.projectors[0].wanted_width_um, Some(16 * FOOT));
    assert!(st.projectors[0].lens_name.contains("1.3@1.8"));
    // A choice made for something no longer in the review is refused, not dropped.
    let e = ws.intake_apply(&stale, AT).unwrap_err().to_string();
    assert_ne!(cablepath_app_dto::i18n_msg::translate(&e), e, "{e}");
    let st = tick(&mut ws, &pdf.id, false);
    assert!(st.products.is_empty() && st.screens.is_empty() && st.projectors.is_empty());
    assert!(st.microphones.is_empty());
    for c in [
        IntakeChoicesDto {
            screens: stale.screens.clone(),
            ..all_of(&st)
        },
        IntakeChoicesDto {
            projectors: stale.projectors.clone(),
            ..all_of(&st)
        },
        IntakeChoicesDto {
            microphones: true,
            ..all_of(&st)
        },
    ] {
        let e = ws.intake_apply(&c, AT).unwrap_err().to_string();
        assert_ne!(cablepath_app_dto::i18n_msg::translate(&e), e, "{e}");
    }
    assert_eq!(ws.state().unwrap().gear, None);
    // Nothing ticked: nothing happens, everything stays.
    let report = ws.intake_apply(&all_of(&st), AT).unwrap();
    assert!(report.results.is_empty());
    assert_eq!(report.left.files.len(), 2);
}

#[test]
fn a_tick_set_by_hand_survives_a_new_reading() {
    let (dir, mut ws) = project("by-hand");
    let f = add(
        &mut ws,
        &dir,
        "a.csv",
        "Qté;Description\n2;Console X9 audio\n".as_bytes(),
    );
    tick(&mut ws, &f.id, false);
    let session = sid(&ws);
    let st = ws
        .intake_set(&session, &f.id, None, None, Some(1), None, None)
        .unwrap();
    assert!(!st.files[0].ticked);
    assert!(ws.intake_tick(&session, "nope", true).is_err());
}

#[test]
fn a_command_meant_for_another_project_is_refused_before_anything() {
    let (dir_a, mut a) = project("session-a");
    let stale = add(&mut a, &dir_a, "a.txt", b"a");
    let old = sid(&a);
    let choices = all_of(&a.intake_state().unwrap());
    a.intake_discard(&old).unwrap();
    assert_eq!(sid(&a), old, "the same staging after a discard");

    let (dir, mut b) = project("session-b");
    let f = add(&mut b, &dir, "b.txt", b"b");
    let now = sid(&b);
    assert_ne!(now, old);
    b.intake_write(&now, "u", "c.txt", 0, &b64(b"ab"), false)
        .unwrap();
    let before = b.intake_state().unwrap();
    let path = put(&dir, "d.txt", b"d");
    let errors = [
        b.intake_write(&old, "u", "c.txt", 9, "!", true)
            .unwrap_err(),
        b.intake_add(&old, &[path]).unwrap_err(),
        b.intake_set(&old, &f.id, None, None, None, None, None)
            .unwrap_err(),
        b.intake_tick(&old, &f.id, false).unwrap_err(),
        b.intake_remove(&old, &f.id).unwrap_err(),
        b.intake_discard(&old).unwrap_err(),
        b.intake_apply(&choices, AT).unwrap_err(),
    ];
    for e in errors {
        let e = e.to_string();
        assert_ne!(cablepath_app_dto::i18n_msg::translate(&e), e, "{e}");
    }
    assert_eq!(b.intake_state().unwrap(), before);
    assert_eq!(stale.name, "a.txt");
    // The partial upload was not touched.
    b.intake_write(&now, "u", "c.txt", 2, &b64(b"cd"), true)
        .unwrap();
    assert_eq!(b.intake_state().unwrap().files.len(), 2);
}

#[test]
fn saving_the_scratch_project_keeps_the_staged_files() {
    use cablepath_app_core::scratch::{open_scratch, save_scratch_as};
    let dir = scratch("save-as");
    let mut ws = open_scratch(&dir.join("scratch")).unwrap();
    let f = add(&mut ws, &dir, "liste.pdf", PDF);
    let session = sid(&ws);
    ws.intake_write(&session, "u", "c.txt", 0, &b64(b"ab"), false)
        .unwrap();
    tick(&mut ws, &f.id, false);

    // A failed save leaves them on the scratch.
    let taken = dir.join("taken.cablepath");
    drop(ProjectWorkspace::create(&taken).unwrap());
    assert!(save_scratch_as(&mut ws, &taken, "2026-12-26T10:00:00Z").is_err());
    assert_eq!(ws.intake_state().unwrap().files.len(), 1);

    let mut named = save_scratch_as(
        &mut ws,
        &dir.join("salle.cablepath"),
        "2026-12-26T10:00:01Z",
    )
    .unwrap();
    drop(ws);
    let st = named.intake_state().unwrap();
    assert_eq!(st.session, session);
    assert_eq!((st.files.len(), st.files[0].ticked), (1, false));
    assert!(Path::new(&st.files[0].path).exists());
    named
        .intake_write(&session, "u", "c.txt", 2, &b64(b"cd"), true)
        .unwrap();
    let st = tick(&mut named, &f.id, true);
    ok(&named.intake_apply(&all_of(&st), AT).unwrap());
    assert!(!gear(&named).items.is_empty());
}

#[test]
fn a_drawing_already_in_the_project_is_not_added_again() {
    let (dir, mut ws) = project("drawing-twice");
    add(&mut ws, &dir, "venue.dxf", DXF);
    add(&mut ws, &dir, "venue.dxf", DXF);
    let ball = include_bytes!("../../../fixtures/synthetic/dxf/synthetic-ballroom-mm-r2018.dxf");
    let st = ws.intake_state().unwrap();
    let report = ws.intake_apply(&all_of(&st), AT).unwrap();
    ok(&report);
    assert_eq!(
        report.results.iter().map(|r| r.added).collect::<Vec<_>>(),
        [1, 0]
    );
    add(&mut ws, &dir, "ball.dxf", ball);
    let st = ws.intake_state().unwrap();
    ok(&ws.intake_apply(&all_of(&st), AT).unwrap());

    // The first plan again: known, nothing added, the open plan stays open.
    let f = add(&mut ws, &dir, "venue.dxf", DXF);
    assert!(f.already_known);
    let st = ws.intake_state().unwrap();
    let report = ws.intake_apply(&all_of(&st), AT).unwrap();
    ok(&report);
    assert_eq!(added(&report, "venue.dxf"), 0);
    let state = ws.state().unwrap();
    assert_eq!(state.drawings.len(), 2);
    assert_eq!(state.drawing_name.as_deref(), Some("ball.dxf"));
}

#[test]
fn a_document_already_in_the_project_counts_as_nothing_added() {
    let (dir, mut ws) = project("document-twice");
    for expected in [1, 0] {
        add(&mut ws, &dir, "notes.txt", b"synthetic notes");
        let st = ws.intake_state().unwrap();
        let report = ws.intake_apply(&all_of(&st), AT).unwrap();
        ok(&report);
        assert_eq!(added(&report, "notes.txt"), expected);
    }
}

#[test]
fn avoffice_and_ledwall_files_use_the_existing_imports() {
    let (dir, mut ws) = project("apps");
    let a = add(&mut ws, &dir, "show.avoffice", AVO.as_bytes());
    let l = add(&mut ws, &dir, "bad.ledwall", b"not json");
    assert_eq!(
        (a.kind.as_str(), a.line_count, a.ticked),
        ("avoffice", 2, true)
    );
    assert!(!l.problem.is_empty() && !l.ticked);
    // A file with a problem cannot be ticked.
    let session = sid(&ws);
    assert!(ws.intake_tick(&session, &l.id, true).is_err());
    let st = ws.intake_state().unwrap();
    let report = ws.intake_apply(&all_of(&st), AT).unwrap();
    assert_eq!(added(&report, "show.avoffice"), 3);
    assert_eq!(report.results.len(), 1);
    assert_eq!(gear(&ws).items.len(), 2);
    assert_eq!(report.left.files.len(), 1);
}

#[test]
fn a_wrong_choice_is_a_problem_on_the_file_never_a_lost_file() {
    let (dir, mut ws) = project("override");
    let session = sid(&ws);
    let csv = "Liste\nN;Quoi;Combien\n1;Console;3\n";
    let f = add(&mut ws, &dir, "a.csv", csv.as_bytes());
    assert_eq!(
        (f.kind.as_str(), f.detected.as_str()),
        ("document", "document")
    );
    let st = ws
        .intake_set(
            &session,
            &f.id,
            Some("equipment"),
            None,
            Some(2),
            Some(2),
            Some(1),
        )
        .unwrap();
    let g = &st.files[0];
    assert_eq!(
        (g.kind.as_str(), g.detected.as_str(), g.line_count),
        ("equipment", "document", 1)
    );
    assert_eq!(
        (g.header_line, g.quantity_column, g.name_column),
        (Some(2), Some(2), Some(1))
    );
    assert_eq!(st.products[0].quantity, 3);

    let st = ws
        .intake_set(&session, &f.id, Some("avoffice"), None, None, None, None)
        .unwrap();
    assert!(!st.files[0].problem.is_empty() && !st.files[0].ticked);
    assert!(st.products.is_empty());
    let st = ws
        .intake_set(&sid(&ws), &f.id, None, None, None, None, None)
        .unwrap();
    assert_eq!(
        (st.files[0].kind.as_str(), st.files[0].problem.as_str()),
        ("document", "")
    );
    assert!(
        ws.intake_set(&sid(&ws), &f.id, Some("nope"), None, None, None, None)
            .is_err()
    );
    assert!(
        ws.intake_set(&sid(&ws), "nope", None, None, None, None, None)
            .is_err()
    );
}

fn b64(b: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(b)
}

#[test]
fn chunked_upload_joins_the_list_only_when_complete() {
    let (_dir, mut ws) = project("upload");
    let (a, b) = PDF.split_at(PDF.len() / 2);
    ws.intake_write(&sid(&ws), "u-1", "../../evil\\liste.pdf", 0, &b64(a), false)
        .unwrap();
    assert!(ws.intake_state().unwrap().files.is_empty(), "partial");
    ws.intake_write(&sid(&ws), "u-1", "liste.pdf", a.len() as u64, &b64(b), true)
        .unwrap();
    let st = ws.intake_state().unwrap();
    assert_eq!(
        (st.files[0].name.as_str(), st.files[0].kind.as_str()),
        ("liste.pdf", "equipment")
    );
    assert_eq!(std::fs::read(&st.files[0].path).unwrap(), PDF);

    // The same name again is kept beside the first.
    ws.intake_write(&sid(&ws), "u-2", "liste.pdf", 0, &b64(PDF), true)
        .unwrap();
    let st = ws.intake_state().unwrap();
    assert_eq!(st.files.len(), 2);
    assert_ne!(
        (&st.files[0].id, &st.files[0].path),
        (&st.files[1].id, &st.files[1].path)
    );

    // Wrong offset or data: refused, and the partial upload is gone.
    for (offset, data) in [(3, b64(b"x")), (2, "!!not base64".to_string())] {
        ws.intake_write(&sid(&ws), "u-3", "c.txt", 0, &b64(b"ab"), false)
            .unwrap();
        assert!(
            ws.intake_write(&sid(&ws), "u-3", "c.txt", offset, &data, false)
                .is_err()
        );
        assert!(
            ws.intake_write(&sid(&ws), "u-3", "c.txt", 2, &b64(b"cd"), true)
                .is_err()
        );
    }
    assert!(
        ws.intake_write(&sid(&ws), "u-4", "empty.txt", 0, "", true)
            .is_err()
    );
    for name in ["", "..", "a/..", "x\0y", "dir/"] {
        assert!(
            ws.intake_write(&sid(&ws), "u-5", name, 0, &b64(b"a"), true)
                .is_err(),
            "{name:?}"
        );
    }
    for upload in ["", "a/b", "..", "é"] {
        assert!(
            ws.intake_write(&sid(&ws), upload, "a.txt", 0, &b64(b"a"), true)
                .is_err(),
            "{upload:?}"
        );
    }
    assert_eq!(ws.intake_state().unwrap().files.len(), 2);

    let staging = Path::new(&st.files[0].path)
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let st = ws.intake_remove(&sid(&ws), &st.files[0].id).unwrap();
    assert_eq!(st.files.len(), 1);
    assert_eq!(std::fs::read_dir(&staging).unwrap().count(), 1);
    assert!(ws.intake_remove(&sid(&ws), "nope").is_err());
    assert_eq!(ws.intake_discard(&sid(&ws)).unwrap(), {
        let empty = ws.intake_state().unwrap();
        assert!(empty.files.is_empty() && empty.products.is_empty());
        empty
    });
    assert!(!staging.exists());
}

#[test]
fn picked_files_are_checked_before_they_are_copied() {
    let (dir, mut ws) = project("add");
    let good = put(&dir, "a.txt", b"a");
    let empty = put(&dir, "e.txt", b"");
    for bad in [
        empty,
        dir.join("missing.txt").to_string_lossy().into_owned(),
        "a.txt".into(),
    ] {
        assert!(
            ws.intake_add(&sid(&ws), &[good.clone(), bad.clone()])
                .is_err(),
            "{bad}"
        );
    }
    assert!(ws.intake_state().unwrap().files.is_empty());
}

fn equipment(ws: &mut ProjectWorkspace, dir: &Path, name: &str, lines: &str) -> IntakeStateDto {
    add(
        ws,
        dir,
        name,
        format!("Qté;Description\n{lines}\n").as_bytes(),
    );
    ws.intake_state().unwrap()
}

/// Make every write of `event` (`INSERT ON gear_project`) fail from now on.
fn break_writes(dir: &Path, event: &str) {
    let db = dir.join("p.cablepath").join("data").join("project.sqlite");
    rusqlite::Connection::open(db)
        .unwrap()
        .execute_batch(&format!(
            "CREATE TRIGGER broken BEFORE {event} BEGIN SELECT RAISE(ABORT, 'disque plein'); END;"
        ))
        .unwrap();
}

fn sources(dir: &Path) -> Vec<String> {
    let store = ProjectStore::open(&dir.join("p.cablepath")).unwrap();
    let all = store.sources().unwrap();
    all.into_iter().map(|s| s.original_name).collect()
}

fn translated(e: &str) {
    assert_ne!(cablepath_app_dto::i18n_msg::translate(e), e, "{e}");
}

const WALL: &str = "Tuile LED / Absen PL 1.9mm";

#[test]
fn a_new_quantity_never_duplicates_screens_projectors_or_walls() {
    let lines =
        |n: u32| format!("{n};Écran 9' x 16'\n{n};Projecteur vidéo Barco HDX W20\n{n};{WALL}");
    let choices = |st: &IntakeStateDto| IntakeChoicesDto {
        walls: st
            .led
            .iter()
            .map(|w| IntakeWallChoiceDto {
                product_key: w.product_key.clone(),
                tile_id: w.tile_id.clone().unwrap(),
                cols: 4,
                rows: 2,
            })
            .collect(),
        ..all_of(st)
    };
    let counts = |ws: &ProjectWorkspace| {
        let l = led(ws);
        (l.screens.len(), rigging(ws).projectors.len(), l.walls.len())
    };
    for (first, second, total) in [(3, 1, 3), (1, 2, 2)] {
        let (dir, mut ws) = project(&format!("requantity-{first}"));
        let st = equipment(&mut ws, &dir, "a.csv", &lines(first));
        ok(&ws.intake_apply(&choices(&st), AT).unwrap());
        let n = first as usize;
        assert_eq!(counts(&ws), (n, n, 1));
        let st = equipment(&mut ws, &dir, "b.csv", &lines(second));
        assert_eq!(
            st.screens.iter().filter(|s| s.present).count(),
            first.min(second) as usize,
            "{:?}",
            st.screens
        );
        ok(&ws.intake_apply(&choices(&st), AT).unwrap());
        assert_eq!(counts(&ws), (total, total, 1), "{first} then {second}");

        // Renamed by hand, and one screen deleted on purpose: neither comes back.
        let mut l = led(&ws);
        for (i, s) in l.screens.iter_mut().enumerate() {
            s.name = format!("Salle {i}");
        }
        l.walls[0].name = "Fond de scène".into();
        l.screens.remove(0);
        ws.set_led_project(Some(&serde_json::to_string(&l).unwrap()))
            .unwrap();
        let mut r = rigging(&ws);
        for (i, p) in r.projectors.iter_mut().enumerate() {
            p.label = format!("PJ {i}");
        }
        ws.set_rigging(Some(&serde_json::to_string(&r).unwrap()))
            .unwrap();
        let st = equipment(&mut ws, &dir, "c.csv", &lines(second.max(first)));
        assert!(st.screens.iter().all(|s| s.present), "{:?}", st.screens);
        assert!(st.projectors.iter().all(|p| p.present));
        assert!(st.led.iter().all(|w| w.present));
        ok(&ws.intake_apply(&choices(&st), AT).unwrap());
        assert_eq!(counts(&ws), (total - 1, total, 1));
    }
}

#[test]
fn a_failed_save_keeps_the_staged_files_and_the_session() {
    let (dir, mut ws) = project("commit-fail");
    ws.set_export_lang(ExportLang::En);
    add(&mut ws, &dir, "cables.csv", CABLES.as_bytes());
    let n = add(&mut ws, &dir, "notes.txt", b"bonjour");
    tick(&mut ws, &n.id, false);
    let st = ws.intake_state().unwrap();
    break_writes(&dir, "UPDATE ON workspace");
    let report = ws.intake_apply(&all_of(&st), AT).unwrap();
    let r = &report.results[0];
    assert!(!r.ok && r.message.contains("NON enregistr"), "{r:?}");
    assert_eq!(report.left.session, st.session);
    assert_eq!(report.left.files.len(), 2);
    for f in &report.left.files {
        assert!(Path::new(&f.path).exists(), "{}", f.name);
    }
    assert_eq!(ws.export_lang(), ExportLang::En);
    assert_eq!(ws.state().unwrap().planned_count, 0);
}

#[test]
fn an_apply_decided_on_an_older_list_is_refused() {
    let (dir, mut ws) = project("revision");
    add(&mut ws, &dir, "notes.txt", b"bonjour");
    let old = ws.intake_state().unwrap();
    add(&mut ws, &dir, "autre.txt", b"salut");
    let new = ws.intake_state().unwrap();
    assert!(new.revision > old.revision);
    let e = ws.intake_apply(&all_of(&old), AT).unwrap_err().to_string();
    translated(&e);
    assert!(sources(&dir).is_empty());
    let f = new.files[0].id.clone();
    let mut last = new.revision;
    for st in [
        tick(&mut ws, &f, false),
        ws.intake_set(&new.session, &f, Some("document"), None, None, None, None)
            .unwrap(),
        ws.intake_remove(&new.session, &f).unwrap(),
        ws.intake_discard(&new.session).unwrap(),
    ] {
        assert!(st.revision > last, "{} {last}", st.revision);
        last = st.revision;
    }
}

#[test]
fn a_cable_sheet_that_would_replace_lines_is_never_applied_by_the_intake() {
    let (dir, mut ws) = project("replaces");
    let c = add(&mut ws, &dir, "cables.csv", CABLES.as_bytes());
    assert!(c.ticked && c.review.is_empty());
    let st = ws.intake_state().unwrap();
    // Someone imports a sheet meanwhile.
    let other = put(&dir, "other.csv", "Câble,De,À\nB1,X,Y\n".as_bytes());
    ws.preview_pullsheet(Path::new(&other), None).unwrap();
    ws.apply_pullsheet().unwrap();
    let report = ws.intake_apply(&all_of(&st), AT).unwrap();
    assert!(!report.results[0].ok, "{:?}", report.results);
    translated(&report.results[0].message);
    assert_eq!(ws.state().unwrap().planned_count, 1);
    let f = &report.left.files[0];
    assert_eq!((f.review.as_str(), f.ticked), ("replaces", false));
    let e = ws
        .intake_tick(&st.session, &f.id, true)
        .unwrap_err()
        .to_string();
    translated(&e);

    let a = add(&mut ws, &dir, "show.avoffice", AVO.as_bytes());
    assert_eq!(a.adds, [("gear".to_string(), 2), ("cables".to_string(), 1)]);
    ws.intake_apply(&all_of(&ws.intake_state().unwrap()), AT)
        .unwrap();
    let a = add(&mut ws, &dir, "show.avoffice", AVO.as_bytes());
    assert!(a.adds.is_empty(), "{:?}", a.adds);
}

#[test]
fn a_drawing_that_does_not_parse_is_not_kept_as_a_source() {
    let (dir, mut ws) = project("bad-drawing");
    add(&mut ws, &dir, "broken.dxf", b"not a drawing");
    let st = ws.intake_state().unwrap();
    let report = ws.intake_apply(&all_of(&st), AT).unwrap();
    assert!(!report.results[0].ok);
    assert_eq!(sources(&dir), Vec::<String>::new());
}

#[test]
fn a_failed_record_without_equipment_is_in_the_report() {
    let (dir, mut ws) = project("record-fail");
    add(&mut ws, &dir, "notes.txt", b"bonjour");
    let st = ws.intake_state().unwrap();
    break_writes(&dir, "INSERT ON intake_project");
    let report = ws.intake_apply(&all_of(&st), AT).unwrap();
    let r = report.results.iter().find(|r| r.subject == "intake");
    assert!(r.is_some_and(|r| !r.ok), "{:?}", report.results);
}

#[test]
fn files_written_before_the_equipment_fails_are_still_recorded() {
    let (dir, mut ws) = project("equipment-fail");
    add(&mut ws, &dir, "notes.txt", b"bonjour");
    let st = equipment(&mut ws, &dir, "a.csv", "1;Projecteur vidéo Barco HDX W20");
    break_writes(&dir, "INSERT ON gear_project");
    let report = ws.intake_apply(&all_of(&st), AT).unwrap();
    let by = |n: &str| report.results.iter().find(|r| r.subject == n).unwrap();
    assert!(by("notes.txt").ok && !by("a.csv").ok);
    let store = ProjectStore::open(&dir.join("p.cablepath")).unwrap();
    let record = store.load_intake().unwrap().unwrap_or_default();
    assert!(record.contains("notes.txt"), "{record}");
    assert!(!record.contains("a.csv"), "{record}");
}

#[test]
fn an_av_office_file_is_written_whole_or_not_at_all() {
    let (dir, mut ws) = project("avo-half");
    let avo = AVO.replace(
        r#""edges""#,
        r#""networks":[{"id":"w","name":"NET","prefix":"10.0.0"}],"edges""#,
    );
    let a = add(&mut ws, &dir, "show.avoffice", avo.as_bytes());
    assert_eq!(
        a.adds,
        [
            ("gear".to_string(), 2),
            ("cables".to_string(), 1),
            ("networks".to_string(), 1)
        ]
    );
    let st = ws.intake_state().unwrap();
    break_writes(&dir, "INSERT ON ip_plan_project");
    let report = ws.intake_apply(&all_of(&st), AT).unwrap();
    assert!(!report.results[0].ok, "{:?}", report.results);
    assert_eq!(gear(&ws).items.len(), 0);
}

#[test]
fn releasing_the_intake_removes_the_copies_and_stale_folders_are_swept() {
    let (dir, mut ws) = project("release");
    let f = add(&mut ws, &dir, "notes.txt", b"bonjour");
    ws.release_intake();
    assert!(!Path::new(&f.path).exists());
    assert!(ws.intake_state().unwrap().files.is_empty());

    let temp = scratch("sweep");
    let folder = |name: &str| {
        let d = temp.join(name);
        let mut b = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
        b.create(&d).unwrap();
        std::fs::create_dir(d.join("f1")).unwrap();
        std::fs::write(d.join("f1").join("a.txt"), b"x").unwrap();
        d
    };
    let dead = folder("stagebay-intake-111-1");
    let empty = temp.join("stagebay-intake-111-2");
    let mut b = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(&empty).unwrap();
    let kept = [
        folder("stagebay-intake-222-1"),
        folder("stagebay-intake-111"),
        folder("stagebay-intake-111-1x"),
        folder("stagebay-intake-+111-3"),
        folder("stagebay-intake-111-4"),
        folder("autre-111-1"),
    ];
    // Something we never put there: the folder is left.
    std::fs::write(kept[4].join("note.txt"), b"x").unwrap();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&kept[0], temp.join("stagebay-intake-111-9")).unwrap();
        let linked = folder("stagebay-intake-111-8");
        std::os::unix::fs::symlink(&kept[0], linked.join("f2")).unwrap();
        cablepath_app_core::sweep_intake_staging(&temp, &|pid| pid != 111);
        assert!(linked.exists());
    }
    #[cfg(not(unix))]
    cablepath_app_core::sweep_intake_staging(&temp, &|pid| pid != 111);
    assert!(!dead.exists() && !empty.exists());
    for k in &kept {
        assert!(k.join("f1").join("a.txt").exists(), "{}", k.display());
    }
}

/// A workbook with one worksheet and a text in each of `cells`.
fn xlsx(cells: &[&str]) -> Vec<u8> {
    use std::io::Write;
    let rows: String = cells
        .iter()
        .map(|c| {
            let row = c.trim_start_matches(|x: char| x.is_ascii_alphabetic());
            format!(r#"<row r="{row}"><c r="{c}" t="inlineStr"><is><t>x</t></is></c></row>"#)
        })
        .collect();
    let ns = "http://schemas.openxmlformats.org";
    let parts = [
        (
            "[Content_Types].xml",
            format!(r#"<Types xmlns="{ns}/package/2006/content-types"/>"#),
        ),
        (
            "_rels/.rels",
            format!(
                r#"<Relationships xmlns="{ns}/package/2006/relationships"><Relationship Id="rId1" Type="{ns}/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#
            ),
        ),
        (
            "xl/workbook.xml",
            format!(
                r#"<workbook xmlns="{ns}/spreadsheetml/2006/main" xmlns:r="{ns}/officeDocument/2006/relationships"><sheets><sheet name="S" sheetId="1" r:id="rId1"/></sheets></workbook>"#
            ),
        ),
        (
            "xl/_rels/workbook.xml.rels",
            format!(
                r#"<Relationships xmlns="{ns}/package/2006/relationships"><Relationship Id="rId1" Type="{ns}/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#
            ),
        ),
        (
            "xl/worksheets/sheet1.xml",
            format!(
                r#"<worksheet xmlns="{ns}/spreadsheetml/2006/main"><sheetData>{rows}</sheetData></worksheet>"#
            ),
        ),
    ];
    let mut out = Vec::new();
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut out));
    for (name, body) in parts {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    out
}

/// An OpenDocument sheet: a text in A1, and one `across` columns and `down` rows away.
fn ods(across: u32, down: u32) -> Vec<u8> {
    use std::io::Write;
    let cell =
        "<table:table-cell office:value-type=\"string\"><text:p>x</text:p></table:table-cell>";
    let ns = "urn:oasis:names:tc:opendocument:xmlns";
    let content = format!(
        "<office:document-content xmlns:office=\"{ns}:office:1.0\" xmlns:table=\"{ns}:table:1.0\" xmlns:text=\"{ns}:text:1.0\"><office:body><office:spreadsheet><table:table table:name=\"S\"><table:table-row>{cell}</table:table-row><table:table-row table:number-rows-repeated=\"{down}\"><table:table-cell/></table:table-row><table:table-row><table:table-cell table:number-columns-repeated=\"{across}\"/>{cell}</table:table-row></table:table></office:spreadsheet></office:body></office:document-content>"
    );
    let mut out = Vec::new();
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut out));
    let stored =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, body) in [
        ("mimetype", "application/vnd.oasis.opendocument.spreadsheet"),
        ("content.xml", content.as_str()),
    ] {
        zip.start_file(name, stored).unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    out
}

/// The peak virtual memory of this test process, in bytes (Linux only).
fn peak_memory() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find(|l| l.starts_with("VmPeak:"));
    line.and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok())
        .unwrap_or(0)
        * 1024
}

#[test]
fn a_tiny_workbook_with_far_cells_is_refused_without_the_memory_it_asks_for() {
    let (dir, mut ws) = project("far-cells");
    for (name, far) in [("a.xlsx", "XFD1048576"), ("b.xlsx", "XFD6000")] {
        let f = add(&mut ws, &dir, name, &xlsx(&["A1", far]));
        assert!(!f.problem.is_empty() && !f.ticked, "{name}: {f:?}");
        translated(&f.problem);
    }
    let f = add(&mut ws, &dir, "c.ods", &ods(16_000, 90_000));
    assert!(f.problem.contains("trop grande") && !f.ticked, "{f:?}");
    let f = add(&mut ws, &dir, "d.ods", &ods(2, 3));
    assert!(!f.problem.contains("trop grande"), "{f:?}");
    assert!(peak_memory() < 2 << 30, "{}", peak_memory());
}

#[test]
fn a_huge_equipment_list_is_refused_quickly() {
    let (dir, mut ws) = project("huge");
    let lines: String = (0..20_000)
        .map(|i| format!("40;Projecteur modèle Z{i}\n"))
        .collect();
    let start = std::time::Instant::now();
    let st = equipment(&mut ws, &dir, "huge.csv", &lines);
    let f = &st.files[0];
    assert!(!f.problem.is_empty() && !f.ticked, "{}", f.line_count);
    translated(&f.problem);
    // Under the line limit, but far too many units.
    let lines: String = (0..200)
        .map(|i| format!("50;Projecteur modèle Y{i}\n"))
        .collect();
    let st = equipment(&mut ws, &dir, "units.csv", &lines);
    assert!(!st.files[1].problem.is_empty(), "{:?}", st.products.len());
    translated(&st.files[1].problem);
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}

#[test]
fn a_cable_sheet_the_reader_will_refuse_says_so_when_it_arrives() {
    let (dir, mut ws) = project("refused-sheet");
    let t = add(
        &mut ws,
        &dir,
        "cables.tsv",
        CABLES.replace(',', "\t").as_bytes(),
    );
    let session = sid(&ws);
    let st = ws
        .intake_set(&session, &t.id, Some("cables"), None, None, None, None)
        .unwrap();
    assert!(!st.files[0].problem.is_empty() && !st.files[0].ticked);
    translated(&st.files[0].problem);
    let line = format!("A9,RACK-01,{}\n", "X".repeat(1_800));
    let big = format!("{CABLES}{}", line.repeat(10_000));
    let b = add(&mut ws, &dir, "big.csv", big.as_bytes());
    assert_eq!(b.kind, "cables");
    assert!(b.problem.contains("16 Mo"), "{}", b.problem);
    translated(&b.problem);
    std::fs::remove_file(dir.join("big.csv")).unwrap();
}

#[test]
fn a_failed_backup_stops_the_whole_apply() {
    let (dir, mut ws) = project("backup-fail");
    add(&mut ws, &dir, "notes.txt", b"bonjour");
    let st = equipment(&mut ws, &dir, "a.csv", "1;Projecteur vidéo Barco HDX W20");
    let backups = dir.join("p.cablepath").join("backups");
    let _ = std::fs::remove_dir_all(&backups);
    std::fs::write(&backups, b"in the way").unwrap();
    assert!(ws.intake_apply(&all_of(&st), AT).is_err());
    assert!(sources(&dir).is_empty());
    assert_eq!(ws.state().unwrap().gear, None);
    assert_eq!(ws.intake_state().unwrap().files.len(), 2);
    std::fs::remove_file(&backups).unwrap();
    ok(&ws.intake_apply(&all_of(&st), AT).unwrap());
    assert_eq!(ws.list_backups().unwrap().len(), 1);
}

#[test]
fn a_windows_device_name_is_never_a_file_name() {
    let (_dir, mut ws) = project("devices");
    let session = sid(&ws);
    for (i, name) in ["CON", "nul.txt", "Com1.csv", "LPT9 .pdf", "aux"]
        .iter()
        .enumerate()
    {
        ws.intake_write(&session, &format!("u{i}"), name, 0, &b64(b"x"), true)
            .unwrap();
        let st = ws.intake_state().unwrap();
        assert_eq!(st.files[i].name, format!("_{name}"));
    }
    ws.intake_write(&session, "u9", "console.txt", 0, &b64(b"x"), true)
        .unwrap();
    assert_eq!(ws.intake_state().unwrap().files[5].name, "console.txt");
}

/// Stored zip entries (name, body); `understate` writes 10 as the unpacked size of one.
fn zipped(parts: &[(&str, Vec<u8>)], understate: Option<&str>) -> Vec<u8> {
    use std::io::Write;
    let mut out = Vec::new();
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut out));
    for (name, body) in parts {
        let method = if body.len() > 1 << 20 {
            zip::CompressionMethod::Deflated
        } else {
            zip::CompressionMethod::Stored
        };
        zip.start_file(
            *name,
            zip::write::SimpleFileOptions::default().compression_method(method),
        )
        .unwrap();
        zip.write_all(body).unwrap();
    }
    zip.finish().unwrap();
    if let Some(lie) = understate {
        // The size sits 22 bytes into a local header and 24 into a central one.
        for (signature, size_at, name_at) in [(b"PK\x03\x04", 22, 30), (b"PK\x01\x02", 24, 46)] {
            for i in 0..out.len() - 50 {
                if &out[i..i + 4] == signature && out[i + name_at..].starts_with(lie.as_bytes()) {
                    out[i + size_at..i + size_at + 4].copy_from_slice(&10u32.to_le_bytes());
                }
            }
        }
    }
    out
}

/// An OpenDocument workbook of `sheets` sheets, each with a text in A1 and in one far cell.
fn ods_sheets(sheets: u32, across: u32, down: u32) -> Vec<u8> {
    let cell =
        "<table:table-cell office:value-type=\"string\"><text:p>x</text:p></table:table-cell>";
    let ns = "urn:oasis:names:tc:opendocument:xmlns";
    let tables: String = (0..sheets)
        .map(|i| {
            format!("<table:table table:name=\"S{i}\"><table:table-row>{cell}</table:table-row><table:table-row table:number-rows-repeated=\"{down}\"><table:table-cell/></table:table-row><table:table-row><table:table-cell table:number-columns-repeated=\"{across}\"/>{cell}</table:table-row></table:table>")
        })
        .collect();
    let content = format!(
        "<office:document-content xmlns:office=\"{ns}:office:1.0\" xmlns:table=\"{ns}:table:1.0\" xmlns:text=\"{ns}:text:1.0\"><office:body><office:spreadsheet>{tables}</office:spreadsheet></office:body></office:document-content>"
    );
    zipped(
        &[
            (
                "mimetype",
                b"application/vnd.oasis.opendocument.spreadsheet".to_vec(),
            ),
            ("content.xml", content.into_bytes()),
        ],
        None,
    )
}

/// An Excel 97 workbook of `sheets` sheets, each with a number in A1 and in row/column `far`.
fn xls(sheets: u16, far: (u16, u16)) -> Vec<u8> {
    use std::io::Write;
    fn record(out: &mut Vec<u8>, kind: u16, body: &[u8]) {
        out.extend(kind.to_le_bytes());
        out.extend((body.len() as u16).to_le_bytes());
        out.extend(body);
    }
    fn bof(out: &mut Vec<u8>, kind: u16) {
        let mut b = Vec::new();
        for v in [0x0600u16, kind, 0x0DBB, 0x07CC, 0, 0, 0x0600, 0] {
            b.extend(v.to_le_bytes());
        }
        record(out, 0x0809, &b);
    }
    let mut sheet = Vec::new();
    bof(&mut sheet, 0x0010);
    for (row, column) in [(0, 0), far] {
        let mut b = Vec::new();
        for v in [row, column, 0u16] {
            b.extend(v.to_le_bytes());
        }
        b.extend(1.0f64.to_le_bytes());
        record(&mut sheet, 0x0203, &b);
    }
    record(&mut sheet, 0x000A, &[]);
    // Each BOUNDSHEET record is 4 + 6 + 2 + 3 bytes; the globals are BOF (20), them and EOF (4).
    let first = 20 + u32::from(sheets) * 15 + 4;
    let mut book = Vec::new();
    bof(&mut book, 0x0005);
    for i in 0..sheets {
        let mut b = Vec::new();
        b.extend((first + u32::from(i) * sheet.len() as u32).to_le_bytes());
        b.extend([0, 0, 3, 0]);
        b.extend(format!("S{i:02}").bytes());
        record(&mut book, 0x0085, &b);
    }
    record(&mut book, 0x000A, &[]);
    for _ in 0..sheets {
        book.extend(&sheet);
    }
    let mut file = cfb::CompoundFile::create(std::io::Cursor::new(Vec::new())).unwrap();
    file.create_stream("/Workbook")
        .unwrap()
        .write_all(&book)
        .unwrap();
    file.flush().unwrap();
    file.into_inner().into_inner()
}

/// Run these under a memory limit: a reader that builds what they ask for aborts.
fn refused_workbook(name: &str, bytes: &[u8], why: &str) {
    let (dir, mut ws) = project(name.split('.').next().unwrap());
    let f = add(&mut ws, &dir, name, bytes);
    assert!(f.problem.contains(why) && !f.ticked, "{name}: {f:?}");
    translated(&f.problem);
    assert!(peak_memory() < 2 << 30, "{}", peak_memory());
}

#[test]
fn many_large_sheets_are_bounded_together() {
    refused_workbook("many.ods", &ods_sheets(100, 255, 23_000), "trop grande");
    refused_workbook("many.xls", &xls(100, (23_000, 255)), "trop grande");
    let (dir, mut ws) = project("small-xls");
    let f = add(&mut ws, &dir, "small.xls", &xls(3, (5, 5)));
    assert!(!f.problem.contains("trop grande"), "{f:?}");
}

#[test]
fn a_workbook_is_bounded_whatever_it_says_it_is() {
    // Both a `.xlsx` and an OpenDocument name list: the reader takes the xlsx one.
    let mut both = xlsx(&["A1", "XFD6000"]);
    let mut zip = zip::ZipWriter::new_append(std::io::Cursor::new(&mut both)).unwrap();
    for (name, body) in [
        ("mimetype", "application/vnd.oasis.opendocument.spreadsheet"),
        ("content.xml", "<x/>"),
    ] {
        use std::io::Write;
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    refused_workbook("both.xlsx", &both, "trop grande");
}

/// The unpacked sizes bound what is read only because the zip reader holds an entry to the
/// size it declares. This fails if that ever changes.
#[test]
fn a_workbook_that_understates_its_size_is_not_read() {
    let lying = zipped(
        &[
            ("xl/workbook.xml", b"<workbook/>".to_vec()),
            ("xl/sharedStrings.xml", vec![b' '; 257 << 20]),
        ],
        Some("xl/sharedStrings.xml"),
    );
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&lying)).unwrap();
    let mut entry = zip.by_name("xl/sharedStrings.xml").unwrap();
    let mut out = Vec::new();
    assert!(std::io::Read::read_to_end(&mut entry, &mut out).is_err());
    assert!(out.len() <= 1 << 20, "{}", out.len());
}

#[test]
fn av_office_cables_are_announced_and_counted() {
    let (dir, mut ws) = project("avo-cables");
    let a = add(&mut ws, &dir, "show.avoffice", AVO.as_bytes());
    assert_eq!(a.adds, [("gear".to_string(), 2), ("cables".to_string(), 1)]);
    let st = ws.intake_state().unwrap();
    let report = ws.intake_apply(&all_of(&st), AT).unwrap();
    assert_eq!(added(&report, "show.avoffice"), 3);
}

#[test]
fn a_lens_is_picked_only_when_one_lens_product_is_listed() {
    let (dir, mut ws) = project("two-lenses");
    let st = equipment(
        &mut ws,
        &dir,
        "a.csv",
        "1;Projecteur vidéo Barco HDX W20\n1;Lentille 1.3@1.8 pour projecteur\n1;Lentille courte focale pour projecteur",
    );
    let lenses = st.products.iter().filter(|p| p.kind == "projector_lens");
    assert_eq!(lenses.count(), 2, "{:?}", st.products);
    let p = &st.projectors[0];
    assert_eq!((p.lens_name.as_str(), p.throw_min_milli), ("", 0));
}

#[test]
fn a_file_that_cannot_be_applied_keeps_no_tick_and_unticks_nothing() {
    let (dir, mut ws) = project("no-tick");
    let good = add(&mut ws, &dir, "cables.csv", CABLES.as_bytes());
    let notes = add(&mut ws, &dir, "notes.txt", b"bonjour");
    tick(&mut ws, &notes.id, true);
    let session = sid(&ws);
    let st = ws
        .intake_set(&session, &notes.id, Some("cables"), None, None, None, None)
        .unwrap();
    let f = &st.files[1];
    assert!(!f.problem.is_empty() || !f.review.is_empty(), "{f:?}");
    assert_eq!(ticked(&st), ["cables.csv"]);
    let e = ws.intake_tick(&session, &notes.id, true).unwrap_err();
    translated(&e.to_string());
    assert_eq!(ticked(&ws.intake_state().unwrap()), [good.name.as_str()]);
    // Read as a document again, it is ticked as on arrival.
    let st = ws
        .intake_set(
            &session,
            &notes.id,
            Some("document"),
            None,
            None,
            None,
            None,
        )
        .unwrap();
    assert_eq!(ticked(&st), ["cables.csv", "notes.txt"]);
}

#[test]
fn a_product_listed_in_two_files_is_counted_once() {
    let (dir, mut ws) = project("per-file");
    let line = "Projecteur vidéo Barco HDX W20";
    equipment(&mut ws, &dir, "a.csv", &format!("2;{line}"));
    let st = equipment(&mut ws, &dir, "b.csv", &format!("1;{line}"));
    let choices = IntakeChoicesDto {
        projectors: Vec::new(),
        ..all_of(&st)
    };
    let report = ws.intake_apply(&choices, AT).unwrap();
    assert_eq!(
        (added(&report, "a.csv"), added(&report, "b.csv")),
        (2, 1),
        "{:?}",
        report.results
    );
}

/// A one-page PDF showing `text` (none: a blank page, as a scan reads).
fn pdf(text: &str) -> Vec<u8> {
    let content = if text.is_empty() {
        String::new()
    } else {
        format!("BT /F1 12 Tf 72 700 Td ({text}) Tj ET")
    };
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_string(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_string(),
    ];
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).bytes());
    }
    let xref = out.len();
    out.extend(b"xref\n0 6\n0000000000 65535 f \n");
    for o in offsets {
        out.extend(format!("{o:010} 00000 n \n").bytes());
    }
    out.extend(format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").bytes());
    out
}

#[test]
fn a_list_that_could_not_be_read_stays_a_document_that_says_why() {
    let (dir, mut ws) = project("notes");
    let rows = format!("Qté;Description\n{}", "1;Câble\n".repeat(20_001));
    for (name, bytes, why) in [
        ("scan.pdf", pdf(""), "PDF sans texte"),
        (
            "plan.pdf",
            pdf("Plan de la salle"),
            "aucune liste d’équipement",
        ),
        ("long.csv", rows.into_bytes(), "trop de lignes"),
        ("big.txt", vec![b'x'; (32 << 20) + 1], "32 Mo"),
    ] {
        let f = add(&mut ws, &dir, name, &bytes);
        assert_eq!(
            (f.kind.as_str(), f.problem.as_str()),
            ("document", ""),
            "{name}"
        );
        assert!(f.note.contains(why) && f.ticked, "{name}: {:?}", f.note);
        translated(&f.note);
        let _ = std::fs::remove_file(dir.join(name));
    }
    // Not a table: nothing to say.
    let f = add(&mut ws, &dir, "notes.docx", b"bonjour");
    assert_eq!(f.note, "");
}
